
use std::fs;
use std::io::{Error, ErrorKind, Result, Write};

const ROM_BANK_SIZE: usize = 0x4000;
const RAM_BANK_SIZE: usize = 0x2000;

// ============================================================
// Mapper Trait
// ============================================================

pub trait Mapper {
    fn read_rom(&self, rom: &[u8], address: u16) -> u8;

    fn write_control(&mut self, address: u16, value: u8);

    fn read_ram(&self, ram: &[u8], address: u16) -> u8;

    fn write_ram(&mut self, ram: &mut [u8], address: u16, value: u8);

    fn save_ram(&self, ram: &[u8], path: &str);

    fn try_load_ram(&mut self, ram: &mut [u8], path: &str);
}

// ============================================================
// Cartridge
// ============================================================

pub struct Cartridge {
    pub buffer: Vec<u8>,
    pub ram: Vec<u8>,

    pub title: [u8; 16],
    pub cart_type: u8,
    pub rom_size: u8,
    pub ram_size: u8,
    pub ram_path: String,

    pub mapper: Box<dyn Mapper>,
}

impl Cartridge {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            ram: Vec::new(),
            title: [0; 16],
            cart_type: 0x00,
            rom_size: 0x00,
            ram_size: 0x00,
            ram_path: "".to_string(),
            mapper: Box::new(NoMapper),
        }
    }

    // --------------------------------------------------------
    // ROM Loading
    // --------------------------------------------------------

    pub fn load_rom(&mut self, path: &str) -> Result<()> {
        let rom = fs::read(path)?;

        // A valid Game Boy ROM must contain the complete header.
        if rom.len() < 0x150 {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "ROM is too small to contain a complete Game Boy header",
            ));
        }

        let mut title = [0u8; 16];
        title.copy_from_slice(&rom[0x134..0x144]);

        let cart_type = rom[0x147];
        let rom_size = rom[0x148];
        let ram_size = rom[0x149];

        let expected_banks = Self::decode_rom_size(rom_size);

        if expected_banks == 0 {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!("Unsupported ROM size code: 0x{:02X}", rom_size),
            ));
        }

        let actual_banks = (rom.len() + ROM_BANK_SIZE - 1) / ROM_BANK_SIZE;

        if actual_banks != expected_banks {
            eprintln!(
                "Warning: ROM header declares {} banks, but file contains {} banks",
                expected_banks,
                actual_banks
            );
        }

        // Allocate external RAM according to cartridge type.
        let has_ram = matches!(
            cart_type,
            0x02 | 0x03 | 0x08 | 0x09
        );

        let ram = if has_ram {
            vec![0; Self::decode_ram_size(ram_size)]
        } else {
            Vec::new()
        };

        // Select mapper.
        let mapper: Box<dyn Mapper> = match cart_type {
            // ROM ONLY
            0x00 => Box::new(NoMapper),

            // 2-Bank ROM or ROM with RAM
            0x08 | 0x09 => Box::new(NoMapper),

            // MBC1 with or without RAM
            0x01 | 0x02 => Box::new(MBC1::new(false)),

            // MBC1 with battery-backed RAM
            0x03 => Box::new(MBC1::new(true)),

            _ => {
                return Err(Error::new(
                    ErrorKind::Unsupported,
                    format!(
                        "Unsupported cartridge type: 0x{:02X}",
                        cart_type
                    ),
                ));
            }
        };

        self.buffer = rom;
        self.ram = ram;
        self.title = title;
        self.cart_type = cart_type;
        self.rom_size = rom_size;
        self.ram_size = ram_size;
        self.mapper = mapper;

        // Try to load the RAM from the ROM file with the extension .sav instead of .gb
        if cart_type == 0x03 { // MBC1 with battery-backed RAM
            // This finds the LAST dot to avoid breaking on folder names
            let path_str = path.to_string();
            let last_dot_index = path_str.rfind('.').unwrap_or(0);
            let stem = &path_str[..last_dot_index];

            self.ram_path = format!("{}.sav", stem);

            self.mapper.try_load_ram(&mut self.ram, &self.ram_path);
        }

        let title_string = String::from_utf8_lossy(&self.title);
        let title_string = title_string.trim_matches('\0');

        println!(
            "    Loaded ROM: {}\n    Cartridge Type: {}\n    ROM Size: {} banks\n    RAM Size: {} bytes",
            title_string,
            Self::get_cart_type_string(cart_type),
            actual_banks,
            self.ram.len()
        );

        println!(
    "ROM length: {:#X} bytes ({} banks)",
    self.buffer.len(),
    self.buffer.len() / ROM_BANK_SIZE
);

println!(
    "Header: type={:02X}, ROM={:02X}, RAM={:02X}",
    self.buffer[0x147],
    self.buffer[0x148],
    self.buffer[0x149]
);

        Ok(())
    }

    // --------------------------------------------------------
    // Header Decoding
    // --------------------------------------------------------

    fn decode_rom_size(code: u8) -> usize {
        match code {
            0x00..=0x08 => 2usize << code,
            0x52 => 72,
            0x53 => 80,
            0x54 => 96,
            _ => 0,
        }
    }

    fn decode_ram_size(code: u8) -> usize {
        match code {
            0x00 => 0,
            0x01 => 2 * 1024,
            0x02 => 8 * 1024,
            0x03 => 32 * 1024,
            0x04 => 128 * 1024,
            0x05 => 64 * 1024,
            _ => 0,
        }
    }

    fn get_cart_type_string(cart_type: u8) -> &'static str {
        match cart_type {
            0x00 => "ROM ONLY",
            0x01 => "MBC1",
            0x02 => "MBC1+RAM",
            0x03 => "MBC1+RAM+BATTERY",
            0x08 => "ROM+RAM",
            0x09 => "ROM+RAM+BATTERY",
            _ => "UNKNOWN",
        }
    }

    // --------------------------------------------------------
    // Memory Interface
    // --------------------------------------------------------

    pub fn read(&self, address: u16) -> u8 {
        match address {
            0x0000..=0x7FFF => {
                self.mapper.read_rom(&self.buffer, address)
            }

            0xA000..=0xBFFF => {
                self.mapper.read_ram(&self.ram, address)
            }

            _ => 0xFF,
        }
    }

    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0x0000..=0x7FFF => {
                self.mapper.write_control(address, value);
            }

            0xA000..=0xBFFF => {
                self.mapper.write_ram(
                    &mut self.ram,
                    address,
                    value,
                );
            }

            _ => {}
        }
    }

    pub fn save_game(&mut self) {
        self.mapper.save_ram(&self.ram, &self.ram_path);
    }
}

// ============================================================
// ROM Only Mapper
// ============================================================

pub struct NoMapper;

impl Mapper for NoMapper {
    fn read_rom(&self, rom: &[u8], address: u16) -> u8 {
        rom.get(address as usize)
            .copied()
            .unwrap_or(0xFF)
    }

    fn write_control(&mut self, _address: u16, _value: u8) {
        // ROM-only cartridges have no banking registers.
    }

    fn read_ram(&self, ram: &[u8], address: u16) -> u8 {
        if ram.is_empty() {
            return 0xFF;
        }

        let offset = (address - 0xA000) as usize;
        let index = offset % ram.len();

        ram[index]
    }

    fn write_ram(
        &mut self,
        ram: &mut [u8],
        address: u16,
        value: u8,
    ) {
        if ram.is_empty() {
            return;
        }

        let offset = (address - 0xA000) as usize;
        let index = offset % ram.len();

        ram[index] = value;
    }

    fn save_ram(&self, ram: &[u8], path: &str) {
        /*if let Ok(mut file) = fs::File::create(path) {
            let mut writer = std::io::BufWriter::new(file);
            writer.write_all(ram).unwrap();
            writer.flush().unwrap();
        }*/ // No commercial game uses a battey-backed RAM with no mapper
    }

    fn try_load_ram(&mut self, ram: &mut [u8], path: &str) {
        if let Ok(data) = fs::read(path) {
            let len = data.len().min(ram.len());
            ram[..len].copy_from_slice(&data[..len]);
        }
    }
}

// ============================================================
// MBC1 Mapper
// ============================================================

pub struct MBC1 {
    // Lower five bits of the ROM bank register.
    pub rom_bank: u8,

    // Upper two bits of the ROM/RAM bank register.
    pub bank_upper: u8,

    // Banking mode:
    // 0 = ROM banking mode
    // 1 = RAM banking mode
    pub mode: u8,

    // External RAM access control.
    pub ram_enabled: bool,

    // Whether to save the Cartridge RAM to a file
    pub has_battery: bool,
}

impl MBC1 {
    pub fn new(battery :bool) -> Self {
        Self {
            rom_bank: 0x01,
            bank_upper: 0x00,
            mode: 0x00,
            ram_enabled: false,
            has_battery: battery,
        }
    }

    // --------------------------------------------------------
    // Bank Selection
    // --------------------------------------------------------

    fn get_fixed_rom_bank(&self) -> usize {
        if self.mode == 1 {
            (self.bank_upper as usize) << 5
        } else {
            0
        }
    }

    fn get_switchable_rom_bank(&self) -> usize {
        let mut lower = (self.rom_bank & 0x1F) as usize;

        // Banks 00, 20, 40 and 60 are inaccessible
        // through the switchable ROM window.
        if lower == 0 {
            lower = 1;
        }

        ((self.bank_upper as usize) << 5) | lower
    }

    fn get_ram_bank(&self) -> usize {
        if self.mode == 1 {
            self.bank_upper as usize
        } else {
            0
        }
    }

    fn read_bank(rom: &[u8], bank: usize, offset: usize) -> u8 {
        let bank_count = (rom.len() + ROM_BANK_SIZE - 1) / ROM_BANK_SIZE;

        if bank_count == 0 {
            return 0xFF;
        }

        // MBC1 ROM banking wraps according to the available
        // ROM address lines, rather than using modulo.
        let bank_mask = bank_count.next_power_of_two() - 1;
        let bank = bank & bank_mask;

        let index = bank * ROM_BANK_SIZE + offset;

        rom.get(index).copied().unwrap_or(0xFF)
    }
}

impl Mapper for MBC1 {
    fn read_rom(&self, rom: &[u8], address: u16) -> u8 {
        match address {
            // Fixed ROM window: 0000-3FFF
            0x0000..=0x3FFF => {
                let bank = self.get_fixed_rom_bank();
                let offset = address as usize;
                let value = Self::read_bank(rom, bank, offset);
                value
            }

            // Switchable ROM window: 4000-7FFF
            0x4000..=0x7FFF => {
                let bank = self.get_switchable_rom_bank();
                let offset = (address - 0x4000) as usize;
                let value = Self::read_bank(rom, bank, offset);
                value
            }

            _ => 0xFF,
        }
    }

    fn write_control(&mut self, address: u16, value: u8) {

        match address {
            // RAM Enable Register: 0000-1FFF
            0x0000..=0x1FFF => {
                self.ram_enabled = (value & 0x0F) == 0x0A;
            }

            // ROM Bank Number Register: 2000-3FFF
            0x2000..=0x3FFF => {
                self.rom_bank = value & 0x1F;

                // Bank zero is remapped to bank one.
                if self.rom_bank == 0 {
                    self.rom_bank = 1;
                }
            }

            // Upper Bank Register: 4000-5FFF
            0x4000..=0x5FFF => {
                self.bank_upper = value & 0x03;
            }

            // Banking Mode Select: 6000-7FFF
            0x6000..=0x7FFF => {
                self.mode = value & 0x01;
            }

            _ => {}
        }
    }

    fn read_ram(&self, ram: &[u8], address: u16) -> u8 {
        if !self.ram_enabled || ram.is_empty() {
            return 0xFF;
        }

        let bank = self.get_ram_bank();
        let offset = (address - 0xA000) as usize;

        let index = (bank * RAM_BANK_SIZE + offset) % ram.len();

        ram[index]
    }

    fn write_ram(
        &mut self,
        ram: &mut [u8],
        address: u16,
        value: u8,
    ) {
        if !self.ram_enabled || ram.is_empty() {
            return;
        }

        let bank = self.get_ram_bank();
        let offset = (address - 0xA000) as usize;

        let index = (bank * RAM_BANK_SIZE + offset) % ram.len();

        ram[index] = value;
    }

    fn save_ram(&self, ram: &[u8], path: &str) {
        if self.has_battery { // Only save if the cartridge *can* save.
            if let Ok(mut file) = fs::File::create(path) {
                let mut writer = std::io::BufWriter::new(file);
                writer.write_all(ram).unwrap();
                writer.flush().unwrap();
            }
        }
    }

    fn try_load_ram(&mut self, ram: &mut [u8], path: &str) {
        if let Ok(data) = fs::read(path) {
            let len = data.len().min(ram.len());
            ram[..len].copy_from_slice(&data[..len]);
        }
    }
}
