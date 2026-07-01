#![no_std]
#![no_main]

use panic_halt as _;
use msp430_rt::entry;
use msp430fr5994::EUsciB0;

// Import necessary traits
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::prelude::Primitive;
use embedded_graphics::primitives::{Circle, PrimitiveStyle};
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::Drawable;

// --- 1. Bare-metal Custom Output Pin for CS, DISP, EXTCOMIN ---
pub struct RawOutputPin {
    port_out: *mut u8,
    pin_mask: u8,
}

impl embedded_hal::digital::ErrorType for RawOutputPin {
    type Error = core::convert::Infallible;
}

impl embedded_hal::digital::OutputPin for RawOutputPin {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        unsafe { 
            core::ptr::write_volatile(
                self.port_out, 
                core::ptr::read_volatile(self.port_out) & !self.pin_mask
            ); 
        }
        Ok(())
    }
    
    fn set_high(&mut self) -> Result<(), Self::Error> {
        unsafe { 
            core::ptr::write_volatile(
                self.port_out, 
                core::ptr::read_volatile(self.port_out) | self.pin_mask
            ); 
        }
        Ok(())
    }
}

// --- 2. Bare-metal Custom SPI Wrapper for eUSCI_B0 ---
pub struct RawSpiEusciB0 {
    eusci: EUsciB0,
}

impl embedded_hal::spi::ErrorType for RawSpiEusciB0 {
    type Error = core::convert::Infallible;
}

impl embedded_hal::spi::SpiBus for RawSpiEusciB0 {
    fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        for &word in words {
            // Wait for TX buffer to be ready (UCTXIFG flag in UCIFG register)
            while (self.eusci.ucb0ifg().read().bits() & 0x02) == 0 {}
            // Write data to transmit buffer
            self.eusci.ucb0txbuf().write(|w| unsafe { w.bits(word as u16) });
        }
        // Wait for the final transmission to complete (UCBUSY flag in UCSTATW register)
        while (self.eusci.ucb0statw().read().bits() & 0x01) != 0 {}
        Ok(())
    }
    
    fn read(&mut self, _words: &mut [u8]) -> Result<(), Self::Error> { 
        Ok(()) 
    }
    
    fn transfer(&mut self, _read: &mut [u8], _write: &[u8]) -> Result<(), Self::Error> { 
        Ok(()) 
    }
    
    fn transfer_in_place(&mut self, _words: &mut [u8]) -> Result<(), Self::Error> { 
        Ok(()) 
    }
    
    fn flush(&mut self) -> Result<(), Self::Error> { 
        Ok(()) 
    }
}

#[entry]
fn main() -> ! {
    let peripherals = msp430fr5994::Peripherals::take().unwrap();

    // Disable Watchdog Timer
    peripherals.wdt_a.wdtctl().write(|w| unsafe { w.bits(0x5A80) });
    
    // Configure control pins
    // P2.0 = CS, P4.7 = DISP, P2.4 = EXTCOMIN
    let p2out_ptr = 0x0202 as *mut u8;  // P2OUT address
    let p2dir_ptr = 0x0204 as *mut u8;  // P2DIR address
    let p4out_ptr = 0x0222 as *mut u8;  // P4OUT address
    let p4dir_ptr = 0x0224 as *mut u8;  // P4DIR address

    unsafe {
        // Set P2.0 and P2.4 as outputs
        core::ptr::write_volatile(p2dir_ptr, core::ptr::read_volatile(p2dir_ptr) | 0x11);  // 0x01 | 0x10
        // Set P4.7 as output
        core::ptr::write_volatile(p4dir_ptr, core::ptr::read_volatile(p4dir_ptr) | 0x80);
        
        // Initialize DISP high and CS high (inactive)
        core::ptr::write_volatile(p4out_ptr, core::ptr::read_volatile(p4out_ptr) | 0x80);
        core::ptr::write_volatile(p2out_ptr, core::ptr::read_volatile(p2out_ptr) | 0x01);
    }
    
    // Create pin instances
    let cs_pin = RawOutputPin { 
        port_out: p2out_ptr, 
        pin_mask: 0x01  // P2.0
    };
    
    let extcomin_pin = RawOutputPin { 
        port_out: p2out_ptr, 
        pin_mask: 0x10  // P2.4
    };

    let eusci_b0 = peripherals.e_usci_b0;
    
    // Put eUSCI_B0 into software reset to configure it
    eusci_b0.ucb0ctlw0().write(|w| unsafe { w.bits(0x0001) });
    
    // Configure: MSB first, 8-bit master, synchronous SPI Mode 0, SMCLK source
    eusci_b0.ucb0ctlw0().write(|w| unsafe { w.bits(0x2B81) }); 
    
    // Bit clock prescaler 
    eusci_b0.ucb0brw().write(|w| unsafe { w.bits(2) });
    
    // Release from software reset
    eusci_b0.ucb0ctlw0().modify(|r, w| unsafe { w.bits(r.bits() & !0x0001) });

    let spi_bus = RawSpiEusciB0 { eusci: eusci_b0 };

    // --- Instantiate Driver ---
    // 128x128 monochrome display buffer = 2304 bytes
    static mut FRAMEBUFFER: [u8; 2304] = [0u8; 2304];
    
    // Create a raw pointer to the framebuffer
    let framebuffer_ptr = core::ptr::addr_of_mut!(FRAMEBUFFER);
    
    // Pass the raw pointer to the display driver
    let framebuffer_ref = unsafe { &mut *framebuffer_ptr };
    let mut display = ls013b7dh03::Ls013b7dh03::new(spi_bus, cs_pin, extcomin_pin, framebuffer_ref);

    // Clear the display with Off color
    display.clear(BinaryColor::Off).unwrap();
    
    // Draw a simple shape
    let circle = Circle::new(Point::new(10, 10), 20)
        .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1));
    
    circle.draw(&mut display).unwrap();
    
    display.flush();

    let mut delay: u16 = 0;
    loop {
        delay = delay.wrapping_add(1);
        if delay % 4000 == 0 {
            // Manually toggle EXTCOMIN pin (P4.3)
            unsafe {
                let current = core::ptr::read_volatile(p4out_ptr);
                core::ptr::write_volatile(p4out_ptr, current ^ 0x08);
            }
        }
    }
}
