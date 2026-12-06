pub struct Channel1State {
    pub period_counter: u16,
    pub current_period: u16,
    pub length_timer: u16,
    pub envelope_timer: u16,
    pub current_volume: u8,
    pub period_reg: u16,
    pub sample_clock: u32,
    pub duty_position: u8,
    pub is_active: bool,
}

pub struct Channel2State {
    pub period_counter: u16,
    pub period: u16,
    pub length_timer: u16,
    pub envelope_timer: u16,
    pub current_volume: u8,
    pub duty_position: u8,
    pub is_active: bool,
}

pub struct Channel3State {
    pub period_counter: u16,
    pub period: u16,
    pub length_timer: u16,
    pub wave_index: usize,
    pub is_active: bool,
}

pub struct Channel4State {
    pub length_timer: u16,
    pub envelope_timer: u16,
    pub current_volume: u8,
    pub lfsr_state: u16,
    pub is_active: bool,
}

pub struct Apu {
    pub audena: u8,
    pub audterm: u8,
    pub audvol: u8,
    pub aud1sweep: u8,
    pub aud1len: u8,
    pub aud1env: u8,
    pub aud1low: u8,
    pub aud1high: u8,
    pub aud2len: u8,
    pub aud2env: u8,
    pub aud2low: u8,
    pub aud2high: u8,
    pub aud3ena: u8,
    pub aud3len: u8,
    pub aud3level: u8,
    pub aud3low: u8,
    pub aud3high: u8,
    pub aud4len: u8,
    pub aud4env: u8,
    pub aud4poly: u8,
    pub aud4go: u8,
    pub wave_ram: [u8; 16],

    pub channel1_state: Channel1State,
    pub channel2_state: Channel2State,
    pub channel3_state: Channel3State,
    pub channel4_state: Channel4State,

    pub mix_buffer: Vec<i16>,
    pub wave_clock_counter: u8,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            audena: 0,
            audterm: 0,
            audvol: 0,
            aud1sweep: 0,
            aud1len: 0,
            aud1env: 0,
            aud1low: 0,
            aud1high: 0,
            aud2len: 0,
            aud2env: 0,
            aud2low: 0,
            aud2high: 0,
            aud3ena: 0,
            aud3len: 0,
            aud3level: 0,
            aud3low: 0,
            aud3high: 0,
            aud4len: 0,
            aud4env: 0,
            aud4poly: 0,
            aud4go: 0,
            wave_ram: [0; 16],

            channel1_state: Channel1State {
                period_counter: 0,
                current_period: 0,
                length_timer: 0,
                envelope_timer: 0,
                current_volume: 0,
                period_reg: 0,
                sample_clock: 0,
                duty_position: 0,
                is_active: false,
            },
            channel2_state: Channel2State {
                period_counter: 0,
                period: 0,
                length_timer: 0,
                envelope_timer: 0,
                current_volume: 0,
                duty_position: 0,
                is_active: false,
            },
            channel3_state: Channel3State {
                period_counter: 0,
                period: 0,
                length_timer: 0,
                wave_index: 0,
                is_active: false,
            },
            channel4_state: Channel4State {
                length_timer: 0,
                envelope_timer: 0,
                current_volume: 0,
                lfsr_state: 0,
                is_active: false,
            },

            mix_buffer: Vec::new(),
            wave_clock_counter: 0,
        }
    }

    pub fn tick(&mut self) {
        if self.audena & 0x80 == 0 {
            return;
        }

        // Channel 1: Pulse with sweep
        if self.channel1_state.is_active {
            let frequency =
                (((self.aud1high & 0x07) as u16) << 8)
                | self.aud1low as u16;

            let period = (2048 - frequency) * 4;

            if self.channel1_state.period_counter == 0 {
                self.channel1_state.period_counter = period;
                self.channel1_state.duty_position =
                    (self.channel1_state.duty_position + 1) & 7;
            } else {
                self.channel1_state.period_counter -= 1;
            }
        }

        // Channel 2: Pulse
        if self.channel2_state.is_active {
            let frequency =
                (((self.aud2high & 0x07) as u16) << 8)
                | self.aud2low as u16;

            let period = (2048 - frequency) * 4;

            if self.channel2_state.period_counter == 0 {
                self.channel2_state.period_counter = period;
                self.channel2_state.duty_position =
                    (self.channel2_state.duty_position + 1) & 7;
            } else {
                self.channel2_state.period_counter -= 1;
            }
        }

        // --- Channel 3 ---
        self.wave_clock_counter += 1;
        if self.wave_clock_counter == 2 {
            if self.aud3ena & 0x80 != 0 {
                self.channel3_state.period_counter += 1;
                if self.channel3_state.period_counter >= self.channel3_state.period {
                    self.channel3_state.period_counter = 0;
                    if self.channel3_state.length_timer > 0 {
                        self.channel3_state.length_timer -= 1;
                    }
                }
            }
            self.wave_clock_counter = 0;
        }
    }

    pub fn render_samples(&mut self, count: usize) -> Vec<i16> {
        self.mix_buffer.clear();
        self.mix_buffer.reserve(count);

        for _ in 0..count {
            let mut sample_sum: i32 = 0;

            sample_sum += self.get_channel1_sample() as i32;
            sample_sum += self.get_channel2_sample() as i32;
            sample_sum += self.get_channel3_sample() as i32;
            sample_sum += self.get_channel4_sample() as i32;

            let volume_scale = if self.audvol == 0 {
                1.0
            } else {
                (self.audvol + 1) as f32 / 8.0
            };

            let final_sample = (sample_sum as f32 * volume_scale) as i16;
            self.mix_buffer.push(final_sample);
        }

        self.mix_buffer.clone()
    }

    fn get_channel1_sample(&self) -> i16 {
        if !self.channel1_state.is_active {
            return 0;
        }

        let duty = (self.aud1len >> 6) & 0x03;

        let high_steps = match duty {
            0 => 1,
            1 => 2,
            2 => 4,
            3 => 6,
            _ => unreachable!(),
        };

        let high = self.channel1_state.duty_position < high_steps;

        let volume = self.channel1_state.current_volume as i16 * 1000;

        if high { volume } else { -volume }
    }

    fn get_channel2_sample(&self) -> i16 {
        if !self.channel2_state.is_active {
            return 0;
        }

        let duty = (self.aud2len >> 6) & 0x03;

        let high_steps = match duty {
            0 => 1,
            1 => 2,
            2 => 4,
            3 => 6,
            _ => unreachable!(),
        };

        let high = self.channel2_state.duty_position < high_steps;

        let volume = self.channel2_state.current_volume as i16 * 1000;

        if high { volume } else { -volume }
    }

    fn get_channel3_sample(&mut self) -> i16 {
        /*if self.aud3ena & 0x80 == 0 {
            return 0;
        }

        let sample_byte = self.wave_ram[self.channel3_state.wave_index % 16];
        let sample = (sample_byte >> 4) as i16;

        self.channel3_state.wave_index += 1;
        
        self.channel3_state.period_counter += 1;
        if self.channel3_state.period_counter >= self.channel3_state.period {
            self.channel3_state.period_counter = 0;
            if self.channel3_state.length_timer > 0 {
                self.channel3_state.length_timer -= 1;
            }
        }

        sample*/
        0
    }

    fn get_channel4_sample(&mut self) -> i16 {
        /*
        // Simple LFSR noise
        let bit = (self.channel4_state.lfsr_state & 0x8000) != 0;
        
        if bit {
            self.channel4_state.current_volume as i16
        } else {
            0
        }*/
        0
    }
}
