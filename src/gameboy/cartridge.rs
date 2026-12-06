use std::fs::File;
use std::io::Read;

pub struct Cartridge {
    buffer: Vec<u8>,
    pub bank00: [u8; 0x4000], // 16KiB
    pub banknn: [u8; 0x4000], // 16KiB
    pub title: [u8; 16],
    pub cart_type: u8,
    pub rom_size: u8,
}

impl Cartridge {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            bank00: [0; 0x4000],
            banknn: [0; 0x4000],
            title: [0; 16],
            cart_type: 0x00,
            rom_size: 0x00,
        }
    }

    pub fn load_rom(&mut self, path: &str) -> std::io::Result<()> {

        // Load the ROM file
        let mut file = File::open(path)?;
        file.read_to_end(&mut self.buffer)?;

        // Zero out the banks
        self.bank00.fill(0);
        self.banknn.fill(0);

        // Read the ROM's header data
        // TODO: Error checking
        self.title.copy_from_slice(&self.buffer[0x134..0x144]);
        self.cart_type = self.buffer[0x147];
        self.rom_size = self.buffer[0x148];

        let string_title = String::from_utf8_lossy(&self.title);

        println!("    Loaded ROM: {}\n    Cartridge Type: {}\n    ROM Size: {}", 
            string_title, 
            self.get_cart_type_string(self.cart_type), 
            self.rom_size
        );

        self.load_rom_only();

        Ok(())
    }

    fn load_rom_only(&mut self) {
        let first_len = self.buffer.len().min(0x4000);
        self.bank00[..first_len].copy_from_slice(&self.buffer[..first_len]);

        if self.buffer.len() > 0x4000 {
            let second_len = (self.buffer.len() - 0x4000).min(0x4000);
            self.banknn[..second_len]
                .copy_from_slice(&self.buffer[0x4000..0x4000 + second_len]);
        }
    }

    fn get_cart_type_string(&self, cart_type :u8) -> String {
        match cart_type {
            0x00 => "ROM ONLY".to_string(),
            0x01 => "MBC1".to_string(),
            0x02 => "MBC1+RAM".to_string(),
            0x03 => "MBC1+RAM+BATTERY".to_string(),
            0x05 => "MBC2".to_string(),
            0x06 => "MBC2+BATTERY".to_string(),
            0x08 => "ROM+RAM 11".to_string(),
            0x09 => "ROM+RAM+BATTERY 11".to_string(),
            0x0B => "MMM01".to_string(),
            0x0C => "MMM01+RAM".to_string(),
            0x0D => "MMM01+RAM+BATTERY".to_string(),
            0x0F => "MBC3+TIMER+BATTERY".to_string(),
            0x10 => "MBC3+TIMER+RAM+BATTERY 12".to_string(),
            0x11 => "MBC3".to_string(),
            0x12 => "MBC3+RAM 12".to_string(),
            0x13 => "MBC3+RAM+BATTERY 12".to_string(),
            0x19 => "MBC5".to_string(),
            0x1A => "MBC5+RAM".to_string(),
            0x1B => "MBC5+RAM+BATTERY".to_string(),
            0x1C => "MBC5+RUMBLE".to_string(),
            0x1D => "MBC5+RUMBLE+RAM".to_string(),
            0x1E => "MBC5+RUMBLE+RAM+BATTERY".to_string(),
            0x20 => "MBC6".to_string(),
            0x22 => "MBC7+SENSOR+RUMBLE+RAM+BATTERY".to_string(),
            0xFC => "POCKET CAMERA".to_string(),
            0xFD => "BANDAI TAMA5".to_string(),
            0xFE => "HuC3".to_string(),
            0xFF => "HuC1+RAM+BATTERY".to_string(),
            _ => format!("Unknown (0x{:02X})", cart_type),
        }
    }
}