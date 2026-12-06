pub enum Button {
    A,
    B,
    START,
    SELECT,
    UP,
    DOWN,
    LEFT,
    RIGHT,
}

pub struct Input {
    a: bool,
    b: bool,
    start: bool,
    select: bool,
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    pub register: u8,
    pub irq: bool,
}

impl Input {
    pub fn new() -> Self {
        Self {
            a: false,
            b: false,
            start: false,
            select: false,
            up: false,
            down: false,
            left: false,
            right: false,
            register: 0xFF, // All buttons released
            irq: false,
        }
    }

    pub fn cycle(&mut self) {
        let old_lines = self.register & 0x0F;

        let dpad_mode = self.register & 0x10 == 0;
        let buttons_mode = self.register & 0x20 == 0;

        // Start with all buttons released.
        let mut lines = 0x0F;

        // D-pad selection.
        if dpad_mode {
            if self.right { lines &= !0x01; }
            if self.left  { lines &= !0x02; }
            if self.up    { lines &= !0x04; }
            if self.down  { lines &= !0x08; }
        }

        // Button selection.
        if buttons_mode {
            if self.a      { lines &= !0x01; }
            if self.b      { lines &= !0x02; }
            if self.select { lines &= !0x04; }
            if self.start  { lines &= !0x08; }
        }

        // Preserve selection bits, update input lines.
        self.register = 0xC0 | (self.register & 0x30) | lines;

        // Request IRQ on HIGH -> LOW transition.
        if (old_lines & !lines) != 0 {
            self.irq = true;
        }
    }

    pub fn press_button(&mut self, button :Button) {
        match button {
            Button::A => { self.a = true; } 
            Button::B => { self.b = true; } 
            Button::START => { self.start = true; } 
            Button::SELECT => { self.select = true; } 
            Button::UP => { self.up = true; } 
            Button::DOWN => { self.down = true; } 
            Button::LEFT => { self.left = true; } 
            Button::RIGHT => { self.right = true; } 
        }
    }

    pub fn release_button(&mut self, button :Button) {
        match button {
            Button::A => { self.a = false; } 
            Button::B => { self.b = false; } 
            Button::START => { self.start = false; } 
            Button::SELECT => { self.select = false; } 
            Button::UP => { self.up = false; } 
            Button::DOWN => { self.down = false; } 
            Button::LEFT => { self.left = false; } 
            Button::RIGHT => { self.right = false; } 
        }
    }

    pub fn write_register(&mut self, value: u8) {
        self.register = 0xC0 | (self.register & 0x0F) | (value & 0x30);
        self.cycle();
    }
}