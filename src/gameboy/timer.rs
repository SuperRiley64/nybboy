
pub struct Timer {
    pub div_reg: u8, // DIV: Divider Register
    pub counter_reg: u8, // TIMA: Timer Counter
    pub modulo_reg: u8, // TMA: Timer Modulo
    pub control_reg: u8, // TAC: Timer Control
    pub irq: bool,
    pub div_counter: u16,
    pub t_cycle: u64,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            div_reg: 0,       // DIV  (FF04) - Divider register
            counter_reg: 0,   // TIMA (FF05) - Timer counter
            modulo_reg: 0,    // TMA  (FF06) - Timer modulo
            control_reg: 0,   // TAC  (FF07) - Timer control
            irq: false,       // Timer interrupt request
            div_counter: 0,   // Internal 16-bit divider counter
            t_cycle: 0, // Store current T-Cycle for debug
        }
    }

    pub fn reset_div(&mut self) {
        self.div_counter = 0;
        self.div_reg = 0;
    }

    //TODO: Implement DMG timer-tick behavior on timer disable https://gbdev.io/pandocs/Timer_Obscure_Behaviour.html#relation-between-timer-and-divider-register
    pub fn cycle(&mut self, _t_cycles: u64) {
        self.t_cycle = _t_cycles;
        let old_signal = self.timer_signal();

        self.div_counter = self.div_counter.wrapping_add(1);
        self.div_reg = (self.div_counter >> 8) as u8;

        let new_signal = self.timer_signal();

        // TIMA increments on a falling edge of the selected divider bit.
        if old_signal && !new_signal {
            let (result, overflow) = self.counter_reg.overflowing_add(1);

            if overflow {
                self.counter_reg = self.modulo_reg;
                self.irq = true;
            } else {
                self.counter_reg = result;
            }
        }
    }

    fn timer_signal(&self) -> bool {
        if self.control_reg & 0x04 == 0 {
            return false;
        }

        let bit = match self.control_reg & 0x03 {
            0x00 => 9, // 4096 Hz
            0x01 => 3, // 262144 Hz
            0x02 => 5, // 65536 Hz
            0x03 => 7, // 16384 Hz
            _ => unreachable!(),
        };

        self.div_counter & (1 << bit) != 0
    }
}