# rust-gameboy
Game Boy emulator project in Rust, using gemma4:12b and opencode as a tool.

## usage
run `cargo test` to test the emulated CPU. Tests will fail because they were written before the memory map was established.

## current state of development
All opcodes have been implemented in cpu.rs and pass the [Blargg CPU test rom suite](https://github.com/retrio/gb-test-roms). 

## next step:
Implement the PPU and HALT bug.

## main.rs 
Currently loads a test rom and runs the interrupt requests, timer, CPU, and serial output to console.

## gameboy module
- cpu.rs: Contains the CPU registers, IRQ handling, fetch/decode/execute cycle, and helper functions. Currently the root file.
    - bus.rs: Contains the system memory and handles reads and writes to the correct hardware registers.
        - serial.rs: Handles serial writes to the console. Very basic and not timed correctly. Used to print from test ROMs.
        - timer.rs: Handles the Game Boy's timer. 
        - cartridge.rs: Currently loads a ROM from a file into its own memory. Mapper logic will go here.
        - ppu.rs: Not started yet; will handle display registers, VRAM, and creating a framebuffer for the frontend.

