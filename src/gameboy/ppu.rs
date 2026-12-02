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
    pub stat_irq_line: bool,
}

impl PPU {
    pub fn new() -> Self {
        Self {
            lcdc: 0x91,
            stat: 0x80,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            dma: 0,
            bgp: 0xFC,
            obp0: 0xFF,
            obp1: 0xFF,
            wy: 0,
            wx: 0,
            vram: [0; 0x2000],
            oam: [0; 160],
            framebuffer: [0; 160 * 144],
            mode: 2,
            pix_pos: 0,
            request_irq: false,
            request_stat_irq: false,
            stat_irq_line: false,
        }
    }
    
    /// Advances the PPU state machine by one master clock cycle.
    pub fn cycle(&mut self) {
        // Clear one-shot interrupt requests at the start of each cycle.
        self.request_irq = false;
        self.request_stat_irq = false;

        // LCD disabled.
        if self.lcdc & 0x80 == 0 {
            self.mode = 0;
            self.ly = 0;
            self.pix_pos = 0;
            self.stat_irq_line = false;

            self.stat &= 0b1111_1000;

            if self.ly == self.lyc {
                self.stat |= 0x04;
            }

            return;
        }

        self.pix_pos += 1;

        match self.mode {
            // OAM scan: 80 T-cycles.
            2 => {
                if self.pix_pos >= 80 {
                    self.mode = 3;
                    self.pix_pos = 0;
                }
            }

            // Drawing: 172 T-cycles.
            3 => {
                if self.pix_pos >= 172 {
                    self.render_scanline();
                    self.mode = 0;
                    self.pix_pos = 0;
                }
            }

            // HBlank: 204 T-cycles.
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

            // VBlank: 456 T-cycles per line.
            1 => {
                if self.pix_pos >= 456 {
                    self.ly += 1;
                    self.pix_pos = 0;

                    if self.ly > 153 {
                        self.ly = 0;
                        self.mode = 2;
                    }
                }
            }

            _ => unreachable!(),
        }

        // Update STAT coincidence flag.
        let lyc_eq_ly = self.ly == self.lyc;

        self.stat &= 0b1111_1000;

        if lyc_eq_ly {
            self.stat |= 0x04;
        }

        // Update STAT mode bits.
        self.stat |= self.mode & 0x03;

        // Calculate the combined STAT interrupt signal.
        let stat_signal =
            (lyc_eq_ly && self.stat & 0x40 != 0) ||
            (self.mode == 2 && self.stat & 0x20 != 0) ||
            (self.mode == 1 && self.stat & 0x10 != 0) ||
            (self.mode == 0 && self.stat & 0x08 != 0);

        // Request interrupt only on LOW -> HIGH transition.
        self.request_stat_irq = stat_signal && !self.stat_irq_line;

        // Remember the signal state for next cycle.
        self.stat_irq_line = stat_signal;
    }

    
    
    pub fn render_scanline(&mut self) {
        let y = self.ly as usize;

        if y >= 144 {
            return;
        }

        // ==========================================
        // BACKGROUND
        // ==========================================

        let bg_enabled = self.lcdc & 0x01 != 0;

        let bg_map_base = if self.lcdc & 0x08 != 0 {
            0x1C00
        } else {
            0x1800
        };

        for x in 0..160usize {
            let color_index = if bg_enabled {
                // Apply scrolling, wrapping around the 256x256 background.
                let pixel_x = (x + self.scx as usize) & 0xFF;
                let pixel_y = (y + self.scy as usize) & 0xFF;

                // Find the tile in the background map.
                let map_index = bg_map_base
                    + (pixel_y / 8) * 32
                    + (pixel_x / 8);

                let tile = self.vram[map_index];

                // Read the pixel from that tile.
                self.get_tile_pixel(tile, pixel_x, pixel_y)
            } else {
                0
            };

            self.framebuffer[y * 160 + x] = self.get_shade(color_index);
        }

        // ==========================================
        // WINDOW
        // ==========================================

        // Window requires both BG enable (bit 0) and Window enable (bit 5).
        if self.lcdc & 0x21 != 0x21 {
            return;
        }

        // Window doesn't appear until LY reaches WY.
        if y < self.wy as usize {
            return;
        }

        // WX is offset by 7 pixels.
        let window_x = self.wx as i16 - 7;

        // Window coordinates start at (0, 0) when it appears.
        let window_y = y - self.wy as usize;

        // LCDC bit 6 selects the window tile map.
        let window_map_base = if self.lcdc & 0x40 != 0 {
            0x1C00
        } else {
            0x1800
        };

        for x in 0..160usize {
            let window_pixel_x = x as i16 - window_x;

            // Skip pixels outside the window.
            if !(0..256).contains(&window_pixel_x) {
                continue;
            }

            let pixel_x = window_pixel_x as usize;

            // Find the tile in the window map.
            let map_index = window_map_base
                + (window_y / 8) * 32
                + (pixel_x / 8);

            let tile = self.vram[map_index];

            // Read the pixel and apply the background palette.
            let color_index = self.get_tile_pixel(tile, pixel_x, window_y);

            self.framebuffer[y * 160 + x] = self.get_shade(color_index);
        }
    }

    fn get_tile_pixel(&self, tile: u8, x: usize, y: usize) -> u8 {
        // LCDC bit 4 selects the tile addressing mode.
        let tile_address = if self.lcdc & 0x10 != 0 {
            // Unsigned addressing: 0x8000–0x8FFF.
            tile as usize * 16
        } else {
            // Signed addressing: 0x8800–0x97FF.
            (0x1000i32 + (tile as i8 as i32 * 16)) as usize
        };

        // Each tile is 8x8 pixels, with two bytes per row.
        let row_address = tile_address + (y & 7) * 2;

        let low = self.vram[row_address];
        let high = self.vram[row_address + 1];

        // Extract the two color bits for this pixel.
        let bit = 7 - (x & 7);

        let low_bit = (low >> bit) & 1;
        let high_bit = (high >> bit) & 1;

        (high_bit << 1) | low_bit
    }

    fn get_shade(&self, color_index: u8) -> u16 {
        let shade = (self.bgp >> (color_index * 2)) & 3;

        match shade {
            0 => 0x7FFF,
            1 => 0x56B5,
            2 => 0x294A,
            3 => 0x0000,
            _ => unreachable!(),
        }
    }

}
