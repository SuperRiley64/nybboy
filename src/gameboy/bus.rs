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
        if address == 0xFF10 { return self.apu.aud1sweep; }
        if address == 0xFF11 { return self.apu.aud1len; }
        if address == 0xFF12 { return self.apu.aud1env; }
        if address == 0xFF13 { return self.apu.aud1low; }
        if address == 0xFF14 { return self.apu.aud1high; }
        if address == 0xFF16 { return self.apu.aud2len; }
        if address == 0xFF17 { return self.apu.aud2env; }
        if address == 0xFF18 { return self.apu.aud2low; }
        if address == 0xFF19 { return self.apu.aud2high; }
        if address == 0xFF1A { return self.apu.aud3ena; }
        if address == 0xFF1B { return self.apu.aud3len; }
        if address == 0xFF1C { return self.apu.aud3level; }
        if address == 0xFF1D { return self.apu.aud3low; }
        if address == 0xFF1E { return self.apu.aud3high; }
        if address == 0xFF20 { return self.apu.aud4len; }
        if address == 0xFF21 { return self.apu.aud4env; }
        if address == 0xFF22 { return self.apu.aud4poly; }
        if address == 0xFF23 { return self.apu.aud4go; }
        if address == 0xFF24 { return self.apu.audvol; }
        if address == 0xFF25 { return self.apu.audterm; }
        if address == 0xFF26 { return self.apu.audena; }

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
        if address >= 0xFF30 && address <= 0xFF3F {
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
        // TODO: Move APU state handling to apu.rs
        if address == 0xFF10 {
            let old_negate = self.apu.aud1sweep & 0x08 != 0;
            let new_negate = value & 0x08 != 0;

            // Switching from negate to addition after a negate
            // calculation has occurred disables channel 1.
            if old_negate
                && !new_negate
                && self.apu.channel1_state.sweep_negate_used
            {
                self.apu.channel1_state.is_active = false;
            }

            self.apu.aud1sweep = value & 0x7F;
            return;
        } // NR10
        if address == 0xFF11 { self.apu.aud1len = value; return; }
        if address == 0xFF12 {
            self.apu.aud1env = value;

            // DAC disabled when upper five bits are zero.
            if value & 0xF8 == 0 {
                self.apu.channel1_state.is_active = false;
            }

            return;
        } // NR12: Channel 1 DAC
        if address == 0xFF13 { self.apu.aud1low = value; return; }
        // Channel 1: NR14
        if address == 0xFF14 {
            self.apu.aud1high = value;

            if value & 0x80 != 0 && self.apu.audena & 0x80 != 0 && self.apu.aud1env & 0xF8 != 0 {
                let frequency =
                    (((value & 0x07) as u16) << 8)
                    | self.apu.aud1low as u16;

                self.apu.channel1_state.is_active = true;
                self.apu.channel1_state.duty_position = 0;
                self.apu.channel1_state.period_counter =
                    (2048 - frequency) * 4;
                self.apu.channel1_state.current_volume =
                    self.apu.aud1env >> 4;
                self.apu.channel1_state.length_timer =
                    64 - (self.apu.aud1len & 0x3F) as u16;

                // Initialize sweep
                let frequency =
                    (((self.apu.aud1high & 0x07) as u16) << 8)
                    | self.apu.aud1low as u16;

                let pace = (self.apu.aud1sweep >> 4) & 0x07;
                let shift = self.apu.aud1sweep & 0x07;

                self.apu.channel1_state.sweep_shadow_frequency = frequency;

                self.apu.channel1_state.sweep_timer = if pace == 0 {
                    8
                } else {
                    pace
                };

                self.apu.channel1_state.sweep_enabled = pace != 0 || shift != 0;
                self.apu.channel1_state.sweep_negate_used = false;

                // Initial overflow check when shift is nonzero.
                if shift != 0 {
                    let _ = self.apu.calculate_sweep();
                }
            }
            
            self.apu.channel1_state.current_volume =
                self.apu.aud1env >> 4;

            self.apu.channel1_state.envelope_timer =
                (self.apu.aud1env & 0x07) as u16;

            return;
        }
        if address == 0xFF16 { self.apu.aud2len = value; return; }
        if address == 0xFF17 {
            self.apu.aud2env = value;

            if value & 0xF8 == 0 {
                self.apu.channel2_state.is_active = false;
            }

            return;
        } // NR22: Channel 2 DAC
        if address == 0xFF18 { self.apu.aud2low = value; return; }
        // Channel 2: NR24
        if address == 0xFF19 {
            self.apu.aud2high = value;

            if value & 0x80 != 0 && self.apu.audena & 0x80 != 0 && self.apu.aud2env & 0xF8 != 0 {
                let frequency =
                    (((value & 0x07) as u16) << 8)
                    | self.apu.aud2low as u16;

                self.apu.channel2_state.is_active = true;
                self.apu.channel2_state.duty_position = 0;
                self.apu.channel2_state.period_counter =
                    (2048 - frequency) * 4;
                self.apu.channel2_state.current_volume =
                    self.apu.aud2env >> 4;
                self.apu.channel2_state.length_timer =
                    64 - (self.apu.aud2len & 0x3F) as u16;
            }

            self.apu.channel2_state.current_volume =
                self.apu.aud2env >> 4;

            self.apu.channel2_state.envelope_timer =
                (self.apu.aud2env & 0x07) as u16;

            return;
        }
        if address == 0xFF1A {
            self.apu.aud3ena = value & 0x80;

            if value & 0x80 == 0 {
                self.apu.channel3_state.is_active = false;
            }

            return;
        } // NR30: Channel 3 DAC
        if address == 0xFF1B { self.apu.aud3len = value; return; }
        if address == 0xFF1C { self.apu.aud3level = value; return; }
        if address == 0xFF1D { self.apu.aud3low = value; return; }
        // NR34: Channel 3 Frequency High / Trigger
        if address == 0xFF1E {
            self.apu.aud3high = value & 0x47;

            if value & 0x80 != 0
                && self.apu.audena & 0x80 != 0
                && self.apu.aud3ena & 0x80 != 0
            {
                let frequency =
                    (((value & 0x07) as u16) << 8)
                    | self.apu.aud3low as u16;

                self.apu.channel3_state.is_active = true;
                self.apu.channel3_state.wave_index = 0;
                self.apu.channel3_state.period =
                    (2048 - frequency) * 2;
                self.apu.channel3_state.period_counter =
                    self.apu.channel3_state.period;

                self.apu.channel3_state.length_timer =
                    256 - self.apu.aud3len as u16;
            }

            return;
        }
        // NR41: Channel 4 length
        if address == 0xFF20 {
            self.apu.aud4len = value;
            return;
        }
        // NR42: Channel 4 envelope/DAC
        if address == 0xFF21 {
            self.apu.aud4env = value;

            // DAC disabled when upper five bits are zero.
            if value & 0xF8 == 0 {
                self.apu.channel4_state.is_active = false;
            }

            return;
        }
        // NR43: Channel 4 polynomial counter
        if address == 0xFF22 {
            self.apu.aud4poly = value;
            return;
        }
        // NR44: Channel 4 trigger
        if address == 0xFF23 {
            self.apu.aud4go = value & 0x40;

            if value & 0x80 != 0
                && self.apu.audena & 0x80 != 0
                && self.apu.aud4env & 0xF8 != 0
            {
                self.apu.channel4_state.is_active = true;
                self.apu.channel4_state.lfsr_state = 0x7FFF;
                self.apu.channel4_state.current_volume =
                    self.apu.aud4env >> 4;

                self.apu.channel4_state.length_timer =
                    64 - (self.apu.aud4len & 0x3F) as u16;

                let divisor_code = (self.apu.aud4poly & 0x07) as u32;
                let clock_shift = ((self.apu.aud4poly >> 4) & 0x0F) as u32;

                let divisor = match divisor_code {
                    0 => 8,
                    n => n * 16,
                };

                self.apu.channel4_state.period_counter =
                    divisor << clock_shift;
            }

            self.apu.channel4_state.current_volume =
                self.apu.aud4env >> 4;

            self.apu.channel4_state.envelope_timer =
                (self.apu.aud4env & 0x07) as u16;

            return;
        }
        if address == 0xFF24 { self.apu.audvol = value; return; }
        if address == 0xFF25 { self.apu.audterm = value; return; }
        // NR52: Audio Master Control
        if address == 0xFF26 {
            self.apu.audena = value & 0x80;

            if self.apu.audena == 0 {
                self.apu.channel1_state.is_active = false;
                self.apu.channel2_state.is_active = false;
                self.apu.channel3_state.is_active = false;
                self.apu.channel4_state.is_active = false;
            }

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
        if address >= 0xFF30 && address <= 0xFF3F {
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
