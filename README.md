# msp430-sharp128

This repository contains a test program in Rust for the MSP430FR5994 Texas Instrument microcontroller using the BOOSTXL-SHARP128 BoosterPack. It simply draws a circle onto the screen. This code should just compile if your `rustup` default is set to nightly.

Also, be sure to run `rustup component add rust-src`

### Please note: Since Rust does not currently support the 20-bit MSP430X instruction set, this code defaults to the legacy 16-bit MSP430 instruction set which does limit the memory address range.

I built the `MSPDLLv3` source on my Ubuntu ARM64 machine to allow `mspdebug` to use `tilib`. That being said, running `mspdebug tilib` was only able to successfully update the firmware of the machine. Running `mspdebug ezfet`, despite not relying on `MSPDLLv3`, also experienced a stack overflow. This was after using the latest upstream commit from `dlbeer`'s GitHub repository for `mspdebug`. I filed a bug report for this issue, and submitted a patch. However, `dlbeer` appears to be MIA with 0 contributions over the last month and issues and pull requests have been stacking up on that repository for quite some time now. That being said, my patched version of `mspdebug` works well enough as it is to upload and debug a program.
