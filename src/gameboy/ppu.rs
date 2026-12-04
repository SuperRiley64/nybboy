#[derive(Copy, Clone, Debug)]
pub struct Object {
    /// Screen coordinates (OAM X - 8, OAM Y - 16).
    pub x: i16,
    pub y: i16,
    pub tile: u8,
    pub attrs: u8,
    /// Original position in OAM; used to break equal-X priority ties.
    pub oam_index: usize,
}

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
    pub objects: [Option<Object>; 10],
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
            objects: [None; 10],
        }
    }

    /// Advances the PPU state machine by one PPU T-cycle.
    /// This is intentionally a simple scanline renderer, not a dot-accurate PPU.
    pub fn cycle(&mut self) {
        self.request_irq = false;
        self.request_stat_irq = false;

        if self.lcdc & 0x80 == 0 {
            self.mode = 0;
            self.ly = 0;
            self.pix_pos = 0;
            self.objects = [None; 10];
            self.stat_irq_line = false;
            self.stat &= 0b1111_1000;
            if self.ly == self.lyc {
                self.stat |= 0x04;
            }
            return;
        }

        self.pix_pos += 1;

        match self.mode {
            // OAM scan: collect at most the first ten objects intersecting this line.
            2 => {
                // In this scanline approximation, perform the scan once at the
                // beginning of Mode 2 rather than rescanning all OAM every cycle.
                if self.pix_pos == 1 {
                    self.scan_oam();
                }

                if self.pix_pos >= 80 {
                    self.mode = 3;
                    self.pix_pos = 0;
                }
            }

            // Pixel transfer. Rendering happens at the end of our fixed 172-T-cycle
            // transfer period. Variable fetch penalties can be added later.
            3 => {
                if self.pix_pos >= 172 {
                    self.render_scanline();
                    self.mode = 0;
                    self.pix_pos = 0;
                }
            }

            // HBlank: 204 T-cycles in this simplified timing model.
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

        // Update STAT coincidence and mode bits.
        let lyc_eq_ly = self.ly == self.lyc;
        self.stat &= 0b1111_1000;
        if lyc_eq_ly {
            self.stat |= 0x04;
        }
        self.stat |= self.mode & 0x03;

        // STAT interrupt is generated only on a LOW -> HIGH transition of the
        // combined STAT signal.
        let stat_signal =
            (lyc_eq_ly && self.stat & 0x40 != 0) ||
            (self.mode == 2 && self.stat & 0x20 != 0) ||
            (self.mode == 1 && self.stat & 0x10 != 0) ||
            (self.mode == 0 && self.stat & 0x08 != 0);

        self.request_stat_irq = stat_signal && !self.stat_irq_line;
        self.stat_irq_line = stat_signal;
    }

    /// Selects the first ten OAM entries whose vertical range intersects LY.
    fn scan_oam(&mut self) {
        self.objects = [None; 10];
        let height = if self.lcdc & 0x04 != 0 { 16i16 } else { 8i16 };
        let line = self.ly as i16;
        let mut found = 0;

        for index in 0..40 {
            let base = index * 4;
            let oam_y = self.oam[base] as i16;
            let oam_x = self.oam[base + 1] as i16;

            // OAM Y=0 is hidden. Other Y values are compared using the
            // hardware's 16-pixel screen-coordinate offset.
            if oam_y == 0 {
                continue;
            }

            let screen_y = oam_y - 16;
            if screen_y <= line && line < screen_y + height {
                if found == 10 {
                    break;
                }

                self.objects[found] = Some(Object {
                    x: oam_x - 8,
                    y: screen_y,
                    tile: self.oam[base + 2],
                    attrs: self.oam[base + 3],
                    oam_index: index,
                });
                found += 1;
            }
        }
    }

    pub fn render_scanline(&mut self) {
        let y = self.ly as usize;
        if y >= 144 {
            return;
        }

        // Keep the unpaletted BG/window color indices for sprite priority.
        // The framebuffer itself stores converted RGB555 shades.
        let mut bg_color_indices = [0u8; 160];
        let bg_enabled = self.lcdc & 0x01 != 0;
        let bg_map_base = if self.lcdc & 0x08 != 0 { 0x1C00 } else { 0x1800 };

        // Background.
        for x in 0..160usize {
            let color_index = if bg_enabled {
                let pixel_x = (x + self.scx as usize) & 0xFF;
                let pixel_y = (y + self.scy as usize) & 0xFF;
                let map_index = bg_map_base + (pixel_y / 8) * 32 + (pixel_x / 8);
                let tile = self.vram[map_index];
                self.get_tile_pixel(tile, pixel_x, pixel_y)
            } else {
                0
            };

            bg_color_indices[x] = color_index;
            self.framebuffer[y * 160 + x] = self.get_palette_shade(self.bgp, color_index);
        }

        // Window. Its pixels replace the background before objects are drawn.
        if self.lcdc & 0x21 == 0x21 && y >= self.wy as usize {
            let window_left = self.wx as i16 - 7;
            let window_y = y - self.wy as usize;
            let window_map_base = if self.lcdc & 0x40 != 0 { 0x1C00 } else { 0x1800 };

            for x in 0..160usize {
                let window_x = x as i16 - window_left;
                if !(0..256).contains(&window_x) {
                    continue;
                }

                let wx = window_x as usize;
                let map_index = window_map_base + (window_y / 8) * 32 + (wx / 8);
                let tile = self.vram[map_index];
                let color_index = self.get_tile_pixel(tile, wx, window_y);

                bg_color_indices[x] = color_index;
                self.framebuffer[y * 160 + x] = self.get_palette_shade(self.bgp, color_index);
            }
        }

        // Objects are drawn last, using the BG/window color indices for priority.
        if self.lcdc & 0x02 != 0 {
            self.render_sprites(y, &bg_color_indices);
        }
    }

    fn render_sprites(&mut self, line: usize, bg_color_indices: &[u8; 160]) {
        let sprite_height = if self.lcdc & 0x04 != 0 { 16i16 } else { 8i16 };

        // DMG priority: smaller screen X wins; equal X is resolved by lower OAM index.
        // Sorting a local copy keeps the OAM scan order/state intact.
        let mut sprites: Vec<Object> = self.objects.iter().filter_map(|obj| *obj).collect();
        sprites.sort_by_key(|obj| (obj.x, obj.oam_index));

        let mut claimed = [false; 160];

        for obj in sprites {
            let row = line as i16 - obj.y;
            if row < 0 || row >= sprite_height {
                continue;
            }

            let y_flip = obj.attrs & 0x40 != 0;
            let x_flip = obj.attrs & 0x20 != 0;
            let behind_bg = obj.attrs & 0x80 != 0;
            let palette = if obj.attrs & 0x10 != 0 { self.obp1 } else { self.obp0 };

            let source_row = if y_flip { sprite_height - 1 - row } else { row } as usize;
            let tile = if sprite_height == 16 { obj.tile & 0xFE } else { obj.tile };
            let tile_number = tile as usize + source_row / 8;
            let row_in_tile = source_row & 7;
            let tile_address = tile_number * 16 + row_in_tile * 2;
            let low = self.vram[tile_address];
            let high = self.vram[tile_address + 1];

            for pixel in 0..8usize {
                let screen_x = obj.x + pixel as i16;
                if !(0..160).contains(&screen_x) {
                    continue;
                }

                let source_bit = if x_flip { pixel } else { 7 - pixel };
                let color_index = (((high >> source_bit) & 1) << 1)
                    | ((low >> source_bit) & 1);

                // Object color 0 is transparent and never claims the pixel.
                if color_index == 0 {
                    continue;
                }

                let x = screen_x as usize;
                if claimed[x] {
                    continue;
                }

                // A higher-priority nontransparent object claims the pixel even
                // when its behind-BG flag makes the BG/window show through.
                claimed[x] = true;
                if behind_bg && bg_color_indices[x] != 0 {
                    continue;
                }

                let framebuffer_index = line * 160 + x;
                self.framebuffer[framebuffer_index] = self.get_palette_shade(palette, color_index);
            }
        }
    }

    fn get_tile_pixel(&self, tile: u8, x: usize, y: usize) -> u8 {
        // LCDC bit 4 selects BG/window tile addressing mode.
        let tile_address = if self.lcdc & 0x10 != 0 {
            tile as usize * 16
        } else {
            (0x1000i32 + (tile as i8 as i32 * 16)) as usize
        };

        let row_address = tile_address + (y & 7) * 2;
        let low = self.vram[row_address];
        let high = self.vram[row_address + 1];
        let bit = 7 - (x & 7);
        let low_bit = (low >> bit) & 1;
        let high_bit = (high >> bit) & 1;
        (high_bit << 1) | low_bit
    }

    fn get_palette_shade(&self, palette: u8, color_index: u8) -> u16 {
        let shade = (palette >> (color_index * 2)) & 0x03;
        match shade {
            0 => 0x7FFF,
            1 => 0x56B5,
            2 => 0x294A,
            3 => 0x0000,
            _ => unreachable!(),
        }
    }
}
