use crate::gameboy::cartridge::Cartridge;
use crate::gameboy::serial::Serial;
use crate::gameboy::timer::Timer;
use crate::gameboy::ppu::PPU;
use crate::gameboy::input::Input;
use crate::gameboy::apu::Apu;

pub struct Bus {
    pub memory: [u8; 0x10000],
    pub cartridge: Cartridge,
    pub serial: Serial,
    pub timer: Timer,
    pub ppu: PPU,
    pub input: Input,
    pub apu: Apu,
}

impl Bus {
    pub fn new() -> Self {
        Self {
            memory: [0; 0x10000],
            cartridge: Cartridge::new(),
            serial: Serial::new(),
            timer: Timer::new(),
            ppu: PPU::new(),
            input: Input::new(),
            apu: Apu::new(),
        }
    }

    // Reads the correct data from the memory map
    pub fn read(&self, address: u16) -> u8 {
        // Unused APU registers
        if (0xFF27..=0xFF2F).contains(&address) {
            return 0xFF;
        }

        // Cartridge Memory
        if address <= 0x3FFF { return self.cartridge.read(address); } // ROM bank 00 space
        if address > 0x3FFF && address <= 0x7FFF { return self.cartridge.read(address); } // ROM bank 00 space

        // External Cartridge RAM
        if address >= 0xA000 && address <= 0xBFFF {
            return self.cartridge.read(address);
        }

        // Joypad Input Register
        if address == 0xFF00 { return self.input.register; }

        // Serial Registers
        if address == 0xFF01 { return self.serial.SB } // Serial transfer data byte
        if address == 0xFF02 { return self.serial.SC } // Serial transfer control byte

        // Timer Registers
        if address == 0xFF04 { return self.timer.div_reg; } // Timer Divider Register - Any write resets the timer
        if address == 0xFF05 { 
            println!("Timer Read - TIMA: {} T-Cycle: {}", self.timer.counter_reg, self.timer.t_cycle);
            return self.timer.counter_reg; 
        } // Timer Counter Register
        if address == 0xFF06 { return self.timer.modulo_reg; } // Timer Modulo Register
        if address == 0xFF07 { return self.timer.control_reg; } // Timer Control Register

        // APU Registers
        
        // APU Registers
        if (0xFF10..=0xFF26).contains(&address) {
            return self.apu.read(address);
        }

        // Input Register
        if address == 0xFF0F { 
            return self.memory[0xFF0F] | 0xE0;
        }
        
        // PPU Registers
        if address == 0xFF40 { return self.ppu.lcdc; }
        if address == 0xFF41 { return self.ppu.stat; }
        if address == 0xFF42 { return self.ppu.scy; }
        if address == 0xFF43 { return self.ppu.scx; }
        if address == 0xFF44 { return self.ppu.ly; }
        if address == 0xFF45 { return self.ppu.lyc; }
        if address == 0xFF46 { return self.ppu.dma; }
        if address == 0xFF47 { return self.ppu.bgp; }
        if address == 0xFF48 { return self.ppu.obp0; }
        if address == 0xFF49 { return self.ppu.obp1; }
        if address == 0xFF4A { return self.ppu.wy; }
        if address == 0xFF4B { return self.ppu.wx; }
        
        // Wave RAM
        if (0xFF30..=0xFF3F).contains(&address) {
            return self.apu.wave_ram[(address - 0xFF30) as usize];
        }

        // VRAM
        if address >= 0x8000 && address <= 0x9FFF { return self.ppu.vram[(address - 0x8000) as usize]; }

        // Echo RAM
        if address >= 0xE000 && address <= 0xFDFF { return self.memory[(address - 0x2000) as usize] }
        
        // OAM
        if address >= 0xFE00 && address <= 0xFE9F { return self.ppu.oam[(address - 0xFE00) as usize]; }
        
        // Normal memory space
        else { return self.memory[address as usize]; }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        // Unused APU registers
        if (0xFF27..=0xFF2F).contains(&address) {
            return;
        }

        // Cartridge ROM area: mapper control writes
        if address <= 0x7FFF {
            self.cartridge.write(address, value);
            return;
        }

        // External cartridge RAM
        if address >= 0xA000 && address <= 0xBFFF {
            self.cartridge.write(address, value);
            return;
        }

        // Joypad Input Register
        if address == 0xFF00 { self.input.write_register(value); return; }// Preserve the lower nibble
        
        // Serial Registers
        if address == 0xFF01 { self.serial.SB = value; return; } // Serial transfer data byte
        if address == 0xFF02 { self.serial.SC = value; return; } // Serial transfer control byte

        // Timer Registers
        if address == 0xFF04 { self.timer.reset_div(); } // Timer Divider Register - Any write resets the timer
        if address == 0xFF05 { 
            self.timer.counter_reg = value; 
            } // Timer Counter Register
        if address == 0xFF06 { self.timer.modulo_reg = value; } // Timer Modulo Register
        if address == 0xFF07 { self.timer.control_reg = value; } // Timer Control Register

        // APU Registers
        if (0xFF10..=0xFF26).contains(&address) {
            self.apu.write(address, value);
            return;
        }

        // Interrupt Request Register
        if address == 0xFF0F {
            self.memory[0xFF0F] = value & 0x1F;
            return;
        }
        
        // PPU Registers
        if address == 0xFF40 {
            let was_enabled = self.ppu.lcdc & 0x80 != 0;
            self.ppu.lcdc = value;
            
            if !was_enabled && value & 0x80 != 0 { // Enable the PPU if needed
                self.ppu.ly = 0;
                self.ppu.mode = 2;
                self.ppu.pix_pos = 0;
                self.ppu.stat_irq_line = false;
            }
            
            return;
        }
        if address == 0xFF41 {
            self.ppu.stat = (self.ppu.stat & 0x07) | (value & 0x78) | 0x80;
            return;
        } // Bits 0-2 are controlled by the PPU
        if address == 0xFF42 { self.ppu.scy = value; return; }
        if address == 0xFF43 { self.ppu.scx = value; return; }
        if address == 0xFF44 {
            return;
        } // Unwriteable
        if address == 0xFF45 { self.ppu.lyc = value; return; }
        if address == 0xFF46 {
            self.ppu.dma = value;
            
            let source = (value as u16) << 8;
            
            for i in 0..160u16 {
                let byte = self.read(source + i);
                self.ppu.oam[i as usize] = byte;
            }
            
            return;
        } //DMA transfer
        if address == 0xFF47 { self.ppu.bgp = value; return; }
        if address == 0xFF48 { self.ppu.obp0 = value; return; }
        if address == 0xFF49 { self.ppu.obp1 = value; return; }
        if address == 0xFF4A { self.ppu.wy = value; return; }
        if address == 0xFF4B { self.ppu.wx = value; return; }
        
        // Wave RAM
        if (0xFF30..=0xFF3F).contains(&address) {
            self.apu.wave_ram[(address - 0xFF30) as usize] = value;
            return;
        }

        // VRAM
        if address >= 0x8000 && address <= 0x9FFF { self.ppu.vram[(address - 0x8000) as usize] = value; return; }

        // Echo RAM
        if address >= 0xE000 && address <= 0xFDFF { self.memory[(address - 0x2000) as usize] = value; return; }
        
        // OAM
        if address >= 0xFE00 && address <= 0xFE9F { self.ppu.oam[(address - 0xFE00) as usize] = value; return; }
        
        self.memory[address as usize] = value;
    }

    pub fn irq_cycle(&mut self){
        if self.timer.irq {
            self.memory[0xFF0F] |= 0x04; // Set the IRQ flag for timer
            self.timer.irq = false;
        }
        if self.ppu.request_irq {
            self.memory[0xFF0F] |= 0x01; // Set the IRQ flag for PPU (Vblank)
        }
        if self.ppu.request_stat_irq {
            self.memory[0xFF0F] |= 0x02; // Set the IRQ flag for STAT
        }
        if self.input.irq {
            self.memory[0xFF0F] |= 0x10; // Set the IRQ flag for JOYPAD
            self.input.irq = false;
        }
    }
}
