pub struct PPU {
    pub lcdc: u8,
    pub stat: u8,
    pub scy: u8,
    pub scx: u8,
    pub ly: u8,
    pub lyc: u8,
    pub dma: u8,
    pub bgp: u8,
    pub obp0: u8,
    pub obp1: u8,
    pub wy: u8,
    pub wx: u8,
    pub vram: [u8; 0x2000],
    pub oam: [u8; 160],
    pub framebuffer: [u16; 160 * 144],
    pub mode: u8,
    pub pix_pos: u16,
    pub request_irq: bool,
    pub request_stat_irq: bool,
}

impl PPU {
    pub fn new() -> Self {
        Self {
            lcdc: 0x91,
            stat: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            dma: 0,
            bgp: 0xE4,
            obp0: 0,
            obp1: 0,
            wy: 0,
            wx: 0,
            vram: [0; 0x2000],
            oam: [0; 160],
            framebuffer: [0; 160 * 144],
            mode: 2,
            pix_pos: 0,
            request_irq: false,
            request_stat_irq: false,
        }
    }
    
    /// Advances the PPU state machine by one master clock cycle.
    pub fn cycle(&mut self) {
        // LCD disabled
        if self.lcdc & 0x80 == 0 {
            self.mode = 0;
            self.ly = 0;
            self.pix_pos = 0;
            self.request_irq = false;
            self.request_stat_irq = false;
            self.stat &= 0b1111_1000;
            return;
        }

        self.pix_pos += 1;

        match self.mode {
            // OAM scan: 80 T-cycles
            2 => {
                if self.pix_pos >= 80 {
                    self.mode = 3;
                    self.pix_pos = 0;
                }
            }

            // Drawing pixels: 172 T-cycles
            3 => {
                if self.pix_pos >= 172 {
                    self.render_scanline();
                    self.mode = 0;
                    self.pix_pos = 0;
                }
            }

            // HBlank: 204 T-cycles
            0 => {
                if self.pix_pos >= 204 {
                    self.ly += 1;
                    self.pix_pos = 0;

                    if self.ly == 144 {
                        self.mode = 1;
                        self.request_irq = true;
                    } else {
                        self.mode = 2;
                    }
                }
            }

            // VBlank: 456 T-cycles per scanline
            1 => {
                if self.pix_pos >= 456 {
                    self.ly += 1;
                    self.pix_pos = 0;

                    if self.ly > 153 {
                        self.ly = 0;
                        self.mode = 2;
                        self.request_irq = false;
                    }
                }
            }

            _ => unreachable!(),
        }

        // Update STAT coincidence flag and mode bits.
        let lyc_eq_ly = self.ly == self.lyc;

        self.stat &= 0b1111_1000;

        if lyc_eq_ly {
            self.stat |= 0b0000_0100;
        }

        self.stat |= self.mode & 0b0000_0011;

        // STAT interrupt request (simplified; edge detection comes later).
        self.request_stat_irq =
            (lyc_eq_ly && self.stat & 0b0100_0000 != 0)
            || (self.mode == 2 && self.stat & 0b0010_0000 != 0)
            || (self.mode == 1 && self.stat & 0b0001_0000 != 0)
            || (self.mode == 0 && self.stat & 0b0000_1000 != 0);
    }

    
    
pub fn render_scanline(&mut self) {
    let y = self.ly as usize;

    if y >= 144 {
        return;
    }

    let unsigned_tiles = self.lcdc & 0x10 != 0;

    // Helper: convert a tile index into a VRAM offset.
    let tile_address = |index: u8| -> usize {
        if unsigned_tiles {
            index as usize * 16
        } else {
            (0x1000i32 + (index as i8 as i32) * 16) as usize
        }
    };

    // Render background.
    for x in 0..160usize {
        let color_index = if self.lcdc & 0x01 != 0 {
            let pixel_x = (x + self.scx as usize) & 0xFF;
            let pixel_y = (y + self.scy as usize) & 0xFF;

            let map_base = if self.lcdc & 0x08 != 0 {
                0x1C00
            } else {
                0x1800
            };

            let map_index =
                map_base + (pixel_y / 8) * 32 + (pixel_x / 8);

            let tile = self.vram[map_index];
            let base = tile_address(tile);
            let row = pixel_y & 7;
            let bit = 7 - (pixel_x & 7);

            let low = self.vram[base + row * 2];
            let high = self.vram[base + row * 2 + 1];

            ((high >> bit) & 1) << 1 | ((low >> bit) & 1)
        } else {
            0
        };

        let shade = (self.bgp >> (color_index * 2)) & 3;

        self.framebuffer[y * 160 + x] = match shade {
            0 => 0x7FFF,
            1 => 0x56B5,
            2 => 0x294A,
            3 => 0x0000,
            _ => unreachable!(),
        };
    }

    // Render window over background.
    // LCDC bit 5 enables the window.
    if self.lcdc & 0x21 != 0x21 || y < self.wy as usize {
    return;
}

    // WX is offset by 7 pixels on actual Game Boy hardware.
    let window_x = self.wx as i16 - 7;

    let window_y = y - self.wy as usize;

    // LCDC bit 6 selects the window tile map.
    let window_map_base = if self.lcdc & 0x40 != 0 {
        0x1C00
    } else {
        0x1800
    };

    for x in 0..160usize {
        let wx = x as i16 - window_x;

        // Skip pixels outside the window.
        if wx < 0 || wx >= 256 {
            continue;
        }

        let pixel_x = wx as usize;
        let pixel_y = window_y;

        let map_index = window_map_base
            + (pixel_y / 8) * 32
            + (pixel_x / 8);

        let tile = self.vram[map_index];
        let base = tile_address(tile);

        let row = pixel_y & 7;
        let bit = 7 - (pixel_x & 7);

        let low = self.vram[base + row * 2];
        let high = self.vram[base + row * 2 + 1];

        let color_index =
            ((high >> bit) & 1) << 1 |
            ((low >> bit) & 1);

        let shade = (self.bgp >> (color_index * 2)) & 3;

        self.framebuffer[y * 160 + x] = match shade {
            0 => 0x7FFF,
            1 => 0x56B5,
            2 => 0x294A,
            3 => 0x0000,
            _ => unreachable!(),
        };
    }
}


}
