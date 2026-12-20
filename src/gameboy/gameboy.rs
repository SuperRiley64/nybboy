use crate::gameboy::cpu::CPU;
use crate::gameboy::input::Button;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::hint;
use tokio;

pub struct GameBoy {
    pub cpu: CPU,
    pub t_cycle: u64,
    pub m_cycle: u64
}

impl GameBoy {

    fn new(rom_path :&str) -> Self {

        // Initialize the CPU
        println!("Initializing CPU");
        let mut cpu = CPU::new();

        cpu.a = 0x01;
        cpu.f = 0xB0;
        cpu.b = 0x00;
        cpu.c = 0x13;
        cpu.d = 0x00;
        cpu.e = 0xD8;
        cpu.h = 0x01;
        cpu.l = 0x4D;
        cpu.sp = 0xFFFE;
        cpu.pc = 0x0100;

            // Emulation clocks
        let mut t_cycle: u64 = 0;
        let mut m_cycle: u64 = 0;

        // Load ROM
        println!("Loading ROM");
        cpu.bus.cartridge.load_rom(&rom_path).expect("Failed to load ROM");
        println!("ROM Loaded");

        Self {
            cpu,
            t_cycle,
            m_cycle,
        }
    }

    async fn cycle(&mut self) {
            self.t_cycle += 1;

            // Input: every T-cycle
            self.cpu.bus.input.cycle();
            
            // PPU: every T-cycle
            self.cpu.bus.ppu.cycle();
            
            // Timer: every T-cycle unless stopped
            if !self.cpu.stop {
                self.cpu.bus.timer.cycle(self.t_cycle);
            }
            
            // Serial: approximately 8192 Hz
            if self.t_cycle % 512 == 0 && !self.cpu.stop {
                self.cpu.bus.serial.cycle();
            }
            
            // Interrupt handling
            self.cpu.bus.irq_cycle();
            
            // APU: every T-cycle
            self.cpu.bus.apu.cycle();
            
            // CPU: one machine cycle every 4 T-cycles
            if self.t_cycle % 4 == 0 {
                self.cpu.cycle();
                self.m_cycle += 1;
            }
    }

    pub fn init(&mut self) {
        // Post-bootrom CPU state
        self.cpu = CPU::new();

        self.cpu.a = 0x01;
        self.cpu.f = 0xB0;
        self.cpu.b = 0x00;
        self.cpu.c = 0x13;
        self.cpu.d = 0x00;
        self.cpu.e = 0xD8;
        self.cpu.h = 0x01;
        self.cpu.l = 0x4D;
        self.cpu.sp = 0xFFFE;
        self.cpu.pc = 0x0100;
    }

    pub fn load_rom(&mut self, rom_path :String) {
        // Post-bootrom CPU state
        self.init();
        self.cpu.bus.cartridge.load_rom(&rom_path).expect("Failed to load ROM");
    }

    pub fn press_button(&mut self, button :Button) {
        self.cpu.bus.input.press_button(button);
    }

    pub fn release_button(&mut self, button :Button) {
        self.cpu.bus.input.release_button(button);
    }

    pub fn render_audio_samples(&mut self, count :usize) -> Vec<i16> {
        self.cpu.bus.apu.render_samples(1)
    }
}