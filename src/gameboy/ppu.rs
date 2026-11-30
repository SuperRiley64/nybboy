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
}

impl PPU {
    pub fn new() -> Self {
        Self {
            lcdc: 0,
            stat: 0,
            scy: 0,
            scx: 0,
            ly: 0,
            lyc: 0,
            dma: 0,
            bgp: 0,
            obp0: 0,
            obp1: 0,
            wy: 0,
            wx: 0,
            vram: [0; 0x2000],
            oam: [0; 160],
            framebuffer: [0; 160 * 144],
        }
    }
    
    /// Renders the background layer to the framebuffer.
    /// This is a simplified implementation that handles the background layer only.
    pub fn render_background(&mut self) {
        for y in 0..144 {
            for x in 0..160 {
                // Calculate the position in the 32x32 tile map
                // The background wraps around the edges of the 256x256 map.
                let map_x = ((x + self.scx as u16) % 256) / 8;
                let map_y = ((y + self.scy as u16) % 256) / 8;

                // Determine which tilemap to use
                let map_base = if (self.lcdc & 0x40) != 0 {
                    0x9C00
                } else {
                    0x9800
                };

                // Get the tile index from the map
                let index = (map_base + (map_y * 32 + map_x) as usize) as u16;
                let tile_idx = self.vram[index as usize] as u8;

                // Determine the tile data base
                let tile_base = if (self.lcdc & 0x10) != 0 {
                    0x8000
                } else {
                    0x8800
                };

                // For the 8800 method (LCDC bit 4 = 0), the tile index is signed.
                let tile_offset = if (self.lcdc & 0x10) == 0 {
                    (tile_idx as i8) as i16
                } else {
                    tile_idx as i16
                };

                let tile_data_base = (tile_base + tile_offset as u16) as usize;
                
                // Each tile is 16 bytes (2 bytes per row of 8 pixels)
                let row = y / 8;
                let col = x % 8;
                let offset = (row * 16 + col * 2) as usize;

                // The color index is derived from the 2 bits at the current pixel's position.
                // Byte 0 holds the low bitplane, Byte 1 holds the high bitplane.
                let lo = self.vram[tile_data_base + offset] as u8;
                let hi = self.vram[tile_data_base + offset + 1] as u8;

                let color_index = ((hi >> (7 - col)) & 1) << 1 | ((lo >> (7 - col)) & 1);
                
                // Apply the BGP palette.
                // BGP (0xFF47) holds 4 shades: 00=white, 01=light_gray, 10=dark_gray, 11=black.
                let palette_shift = color_index * 2;
                let shade_bits = (self.bgp >> palette_shift) & 0x03;
                
                let color = match shade_bits {
                    0 => 0x7FFF, // White
                    1 => 0x3FFF, // Light Gray
                    2 => 0x1FFF, // Dark Gray
                    _ => 0x0000, // Black
                };

                self.framebuffer[(y * 160 + x) as usize] = color;
            }
        }
    }
}