# Nybboy
Game Boy emulator project in Rust and SDL3, using gemma4:12b and opencode as a tool.

<img width="643" height="602" alt="image" src="https://github.com/user-attachments/assets/ba8d2061-eed3-48b7-af95-8276c9caaaf9" />

Nybboy playing [2048 Forever](https://atulvi.itch.io/2048-forever) by atulvi

## Usage
run `cargo test` to test the emulated CPU. Tests will fail because they were written before the memory map was established.
run `cargo run` to load a ROM and view emulation in an SDL3 window. A dialog window will open to select a rom.
    **Note:** Only 2-bank, 32KB ROMs are supported at this time.

## Current state of development
All opcodes have been implemented in cpu.rs and pass the [Blargg CPU test rom suite](https://github.com/retrio/gb-test-roms). 

PPU Background, Object, and Window layers have been implemented, though correct timing needs work.

Joypad works, though falling-edge interrupts still need testing.

So far, it's good enough to play Tetris (minus sound).

## Next steps:
- HALT bug
- Correct STOP behavior
- Timing for PPU
- Mapper chip support in cartridge.rs

## main.rs 
Runs the Game Boy T-Cycles and handles SDL3 display, input, and ROM selection.

## gameboy module
- cpu.rs: Contains the CPU registers, IRQ handling, fetch/decode/execute cycle, and helper functions. Currently the root file.
    - bus.rs: Contains the system memory and handles reads and writes to the correct hardware registers.
        - serial.rs: Handles serial writes to the console. Very basic and not timed correctly. Used to print from test ROMs.
        - timer.rs: Handles the Game Boy's timer. 
        - cartridge.rs: Currently loads a ROM from a file into its own memory. Mapper chip logic will go here.
        - ppu.rs: Handles rendering of tiles to a framebuffer, LCD STAT and VBLANK interrupts, and PPU timing. Needs work.
        - input.rs: Handles the input register and interrupts, and provides the press_button and release_button functions.

