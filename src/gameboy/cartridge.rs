use std::fs::File;
use std::io::Read;

pub struct Cartridge {
    pub bank00: [u8; 0x4000], // 16KiB
    pub banknn: [u8; 0x4000], // 16KiB
}

impl Cartridge {
    pub fn new() -> Self {
        Self {
            bank00: [0; 0x4000],
            banknn: [0; 0x4000],
        }
    }

    pub fn load_rom(&mut self, path: &str) -> std::io::Result<()> {
        let mut file = File::open(path)?;
        let mut buffer = Vec::new();
        file.read_to_end(&mut buffer)?;

        self.bank00.fill(0);
        self.banknn.fill(0);

        let first_len = buffer.len().min(0x4000);
        self.bank00[..first_len].copy_from_slice(&buffer[..first_len]);

        if buffer.len() > 0x4000 {
            let second_len = (buffer.len() - 0x4000).min(0x4000);
            self.banknn[..second_len]
                .copy_from_slice(&buffer[0x4000..0x4000 + second_len]);
        }

        Ok(())
    }
}