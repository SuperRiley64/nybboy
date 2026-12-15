pub struct Channel1State {
    pub period_counter: u16,
    pub length_timer: u16,
    pub envelope_timer: u16,
    pub current_volume: u8,
    pub duty_position: u8,
    pub is_active: bool,
    pub sweep_timer: u8,
    pub sweep_shadow_frequency: u16,
    pub sweep_enabled: bool,
    pub sweep_negate_used: bool,
}

pub struct Channel2State {
    pub period_counter: u16,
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
    pub period_counter: u32,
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

    pub frame_sequencer_counter: u16,
    pub frame_sequencer_step: u8,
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

            frame_sequencer_counter: 0,
            frame_sequencer_step: 0,

            channel1_state: Channel1State {
                period_counter: 0,
                length_timer: 0,
                envelope_timer: 0,
                current_volume: 0,
                duty_position: 0,
                is_active: false,
                sweep_timer: 0,
                sweep_shadow_frequency: 0,
                sweep_enabled: false,
                sweep_negate_used: false,
            },
            channel2_state: Channel2State {
                period_counter: 0,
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
                is_active: false,
                period_counter: 0,
                lfsr_state: 0x7FFF,
            },

            mix_buffer: Vec::new(),
            wave_clock_counter: 0,
        }
    }

    pub fn cycle(&mut self) {
        if self.audena & 0x80 == 0 {
            return;
        }

        // Channel 1: Pulse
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

        // Channel 3: Wave
        if self.channel3_state.is_active {
            let frequency =
                (((self.aud3high as u16) & 0x07) << 8)
                | self.aud3low as u16;

            let period = (2048 - frequency) * 2;
            self.channel3_state.period = period;

            if self.channel3_state.period_counter == 0 {
                self.channel3_state.period_counter = period;
                self.channel3_state.wave_index =
                    (self.channel3_state.wave_index + 1) & 0x1F;
            } else {
                self.channel3_state.period_counter -= 1;
            }
        }

        // Channel 4: Noise
        if self.channel4_state.is_active {
            let divisor_code = (self.aud4poly & 0x07) as u32;
            let clock_shift = ((self.aud4poly >> 4) & 0x0F) as u32;

            let divisor = match divisor_code {
                0 => 8,
                n => n * 16,
            };

            let period = divisor << clock_shift;

            if self.channel4_state.period_counter == 0 {
                self.channel4_state.period_counter = period;

                // LFSR feedback: XOR bits 0 and 1.
                let feedback =
                    (self.channel4_state.lfsr_state
                        ^ (self.channel4_state.lfsr_state >> 1))
                        & 1;

                self.channel4_state.lfsr_state >>= 1;
                self.channel4_state.lfsr_state |= feedback << 14;

                // NR43 bit 3: 7-bit LFSR mode.
                if self.aud4poly & 0x08 != 0 {
                    self.channel4_state.lfsr_state &= !(1 << 6);
                    self.channel4_state.lfsr_state |= feedback << 6;
                }
            } else {
                self.channel4_state.period_counter -= 1;
            }
        }

        // Frame sequencer: advances at 512 Hz.
        // One step every 8192 Game Boy T-cycles.
        self.frame_sequencer_counter += 1;

        if self.frame_sequencer_counter >= 8192 {
            self.frame_sequencer_counter = 0;
            self.frame_sequencer_step =
                (self.frame_sequencer_step + 1) & 7;

            // Envelope clocks on frame sequencer step 7.
            if self.frame_sequencer_step == 7 {
                Self::clock_envelope(
                    self.aud1env,
                    &mut self.channel1_state.current_volume,
                    &mut self.channel1_state.envelope_timer,
                );

                Self::clock_envelope(
                    self.aud2env,
                    &mut self.channel2_state.current_volume,
                    &mut self.channel2_state.envelope_timer,
                );

                Self::clock_envelope(
                    self.aud4env,
                    &mut self.channel4_state.current_volume,
                    &mut self.channel4_state.envelope_timer,
                );
            }

            // Sweep clocks in frame sequencer steps 2 and 6.
            if self.frame_sequencer_step == 2 ||
                self.frame_sequencer_step == 6 {
                self.clock_sweep();
            }

            // Length counters clock on steps 0, 2, 4, and 6.
            if self.frame_sequencer_step % 2 == 0 {

                // Channel 1: Pulse 1 (NR14 bit 6)
                if self.aud1high & 0x40 != 0
                    && self.channel1_state.length_timer > 0
                {
                    self.channel1_state.length_timer -= 1;

                    if self.channel1_state.length_timer == 0 {
                        self.channel1_state.is_active = false;
                    }
                }

                // Channel 2: Pulse 2 (NR24 bit 6)
                if self.aud2high & 0x40 != 0
                    && self.channel2_state.length_timer > 0
                {
                    self.channel2_state.length_timer -= 1;

                    if self.channel2_state.length_timer == 0 {
                        self.channel2_state.is_active = false;
                    }
                }

                // Channel 3: Wave (NR34 bit 6)
                if self.aud3high & 0x40 != 0
                    && self.channel3_state.length_timer > 0
                {
                    self.channel3_state.length_timer -= 1;

                    if self.channel3_state.length_timer == 0 {
                        self.channel3_state.is_active = false;
                    }
                }

                // Channel 4: Noise (NR44 bit 6)
                if self.aud4go & 0x40 != 0
                    && self.channel4_state.length_timer > 0
                {
                    self.channel4_state.length_timer -= 1;

                    if self.channel4_state.length_timer == 0 {
                        self.channel4_state.is_active = false;
                    }
                }

            }
        }
    }

    pub fn render_samples(&mut self, count: usize) -> Vec<i16> {
        self.mix_buffer.clear();
        self.mix_buffer.reserve(count * 2);

        if self.audena & 0x80 == 0 {
            return vec![0; count * 2];
        }

        let left_volume = ((self.audvol >> 4) & 0x07) as f32;
        let right_volume = (self.audvol & 0x07) as f32;

        let left_gain = (left_volume + 1.0) / 8.0;
        let right_gain = (right_volume + 1.0) / 8.0;

        for _ in 0..count {
            let samples = [
                if self.channel1_state.is_active { self.get_channel1_sample() as i32 } else { 0 },
                if self.channel2_state.is_active { self.get_channel2_sample() as i32 } else { 0 },
                if self.channel3_state.is_active { self.get_channel3_sample() as i32 } else { 0 },
                if self.channel4_state.is_active { self.get_channel4_sample() as i32 } else { 0 },
            ];

            let mut left = 0;
            let mut right = 0;

            for (i, sample) in samples.iter().enumerate() {
                // NR51 bits 4-7: left channel routing.
                if self.audterm & (1 << (i + 4)) != 0 {
                    left += sample;
                }

                // NR51 bits 0-3: right channel routing.
                if self.audterm & (1 << i) != 0 {
                    right += sample;
                }
            }

            // Keep some headroom.
            let left_output = (left as f32 * left_gain * 0.2) as i16;
            let right_output = (right as f32 * right_gain * 0.2) as i16;

            self.mix_buffer.push(left_output);
            self.mix_buffer.push(right_output);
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

    fn get_channel3_sample(&self) -> i16 {
        if self.aud3ena & 0x80 == 0 || !self.channel3_state.is_active {
            return 0;
        }

        // NR32 bits 6-5: output level.
        // 00 = mute, 01 = 100%, 10 = 50%, 11 = 25%.
        let volume = (self.aud3level >> 5) & 0x03;

        if volume == 0 {
            return 0;
        }

        // 32 samples, two 4-bit samples per byte.
        let index = self.channel3_state.wave_index & 0x1F;
        let sample_byte = self.wave_ram[index / 2];

        let sample = if index & 1 == 0 {
            sample_byte >> 4
        } else {
            sample_byte & 0x0F
        };

        // Convert unsigned 4-bit PCM (0–15) to centered audio.
        let sample = sample as i16 - 8;

        // NR32: 100%, 50%, or 25%.
        let sample = sample >> (volume - 1);

        sample * 1000
    }

    fn get_channel4_sample(&self) -> i16 {
        if !self.channel4_state.is_active
            || self.aud4env & 0xF8 == 0
        {
            return 0;
        }

        let volume = self.channel4_state.current_volume as i16;

        if self.channel4_state.lfsr_state & 1 == 0 {
            volume * 1000
        } else {
            -volume * 1000
        }
    }

    fn clock_envelope(
        register: u8,
        current_volume: &mut u8,
        envelope_timer: &mut u16,
    ) {
        let period = (register & 0x07) as u16;

        // Period zero means automatic envelope changes are disabled.
        if period == 0 || *envelope_timer == 0 {
            return;
        }

        if *envelope_timer > 1 {
            *envelope_timer -= 1;
            return;
        }

        // Reload the envelope timer.
        *envelope_timer = period;

        let increase = register & 0x08 != 0;

        if increase {
            if *current_volume < 15 {
                *current_volume += 1;
            } else {
                *envelope_timer = 0;
            }
        } else if *current_volume > 0 {
            *current_volume -= 1;
        } else {
            *envelope_timer = 0;
        }
    }

    pub fn calculate_sweep(&mut self) -> Option<u16> {
        let sweep_reg = self.aud1sweep;

        let shift = (sweep_reg & 0x07) as u32;
        let negate = sweep_reg & 0x08 != 0;

        let frequency = self.channel1_state.sweep_shadow_frequency;

        let delta = frequency >> shift;

        let new_frequency = if negate {
            self.channel1_state.sweep_negate_used = true;
            frequency as i32 - delta as i32
        } else {
            frequency as i32 + delta as i32
        };

        if !(0..=2047).contains(&new_frequency) {
            self.channel1_state.is_active = false;
            return None;
        }

        Some(new_frequency as u16)
    }

    fn clock_sweep(&mut self) {
        let sweep_reg = self.aud1sweep;

        let pace = (sweep_reg >> 4) & 0x07;
        let shift = sweep_reg & 0x07;

        if self.channel1_state.sweep_timer > 0 {
            self.channel1_state.sweep_timer -= 1;
        }

        if self.channel1_state.sweep_timer == 0 {
            self.channel1_state.sweep_timer = if pace == 0 {
                8
            } else {
                pace
            };

            if self.channel1_state.sweep_enabled && pace != 0 {
                if shift != 0 {
                    if let Some(new_frequency) = self.calculate_sweep() {
                        self.channel1_state.sweep_shadow_frequency = new_frequency;

                        self.aud1low = new_frequency as u8;
                        self.aud1high =
                            (self.aud1high & 0xF8) |
                            ((new_frequency >> 8) as u8);

                        // Check for a second overflow after applying the result.
                        let _ = self.calculate_sweep();
                    }
                }
            }
        }
    }

    pub fn clear_registers(&mut self) {
        self.audena = 0;
        self.audterm = 0;
        self.audvol = 0;
        self.aud1sweep = 0;
        self.aud1len = 0;
        self.aud1env = 0;
        self.aud1low = 0;
        self.aud1high = 0;
        self.aud2len = 0;
        self.aud2env = 0;
        self.aud2low = 0;
        self.aud2high = 0;
        self.aud3ena = 0;
        self.aud3len = 0;
        self.aud3level = 0;
        self.aud3low = 0;
        self.aud3high = 0;
        self.aud4len = 0;
        self.aud4env = 0;
        self.aud4poly = 0;
        self.aud4go = 0;
        self.wave_clock_counter = 0;
        self.frame_sequencer_counter = 0;
        self.frame_sequencer_step = 0;

        self.channel1_state = Channel1State {
            period_counter: 0,
            length_timer: 0,
            envelope_timer: 0,
            current_volume: 0,
            duty_position: 0,
            is_active: false,
            sweep_timer: 0,
            sweep_shadow_frequency: 0,
            sweep_enabled: false,
            sweep_negate_used: false,
        };
        self.channel2_state = Channel2State {
            period_counter: 0,
            length_timer: 0,
            envelope_timer: 0,
            current_volume: 0,
            duty_position: 0,
            is_active: false,
        };
        self.channel3_state = Channel3State {
            period_counter: 0,
            period: 0,
            length_timer: 0,
            wave_index: 0,
            is_active: false,
        };
        self.channel4_state = Channel4State {
            length_timer: 0,
            envelope_timer: 0,
            current_volume: 0,
            is_active: false,
            period_counter: 0,
            lfsr_state: 0x7FFF,
        };
    }

    
    
    pub fn read(&self, address: u16) -> u8 {
        match address {
            // Channel 1: NR10-NR14
            0xFF10 => 0x80 | self.aud1sweep,
            0xFF11 => 0x3F | (self.aud1len & 0xC0),
            0xFF12 => self.aud1env,
            0xFF13 => 0xFF,
            0xFF14 => 0xBF | (self.aud1high & 0x40),

            // Channel 2: NR21-NR24
            0xFF16 => 0x3F | (self.aud2len & 0xC0),
            0xFF17 => self.aud2env,
            0xFF18 => 0xFF,
            0xFF19 => 0xBF | (self.aud2high & 0x40),

            // Channel 3: NR30-NR34
            0xFF1A => 0x7F | (self.aud3ena & 0x80),
            0xFF1B => 0xFF,
            0xFF1C => 0x9F | (self.aud3level & 0x60),
            0xFF1D => 0xFF,
            0xFF1E => 0xBF | (self.aud3high & 0x40),

            // Channel 4: NR41-NR44
            0xFF20 => 0xFF,
            0xFF21 => self.aud4env,
            0xFF22 => self.aud4poly,
            0xFF23 => 0xBF | (self.aud4go & 0x40),

            // Master volume / panning
            0xFF24 => self.audvol,
            0xFF25 => self.audterm,

            // Master control
            0xFF26 => {
                let mut val = 0x70 | (self.audena & 0x80);

                if self.channel1_state.is_active { val |= 0x01; }
                if self.channel2_state.is_active { val |= 0x02; }
                if self.channel3_state.is_active { val |= 0x04; }
                if self.channel4_state.is_active { val |= 0x08; }

                val
            }

            // Unused / unmapped
            _ => 0xFF,
        }
    }




    pub fn write(&mut self, address: u16, value: u8) {

        // Length registers are writable even when the APU is powered off.
        // Writing these registers immediately loads the length counter.

        // Wave RAM is handled separately by Bus.

        // NR52: Audio Master Control is always writable.
        if address == 0xFF26 {
            let was_enabled = self.audena & 0x80 != 0;
            let enabled = value & 0x80 != 0;

            self.audena = value & 0x80;

            if was_enabled && !enabled {
                self.clear_registers();
            }

            return;
        }

        // All other APU register writes are ignored while powered off.
        if self.audena & 0x80 == 0 {
            return;
        }

        match address { // Powered-on match

            // ================================================
            // Channel 1: Pulse + Sweep
            // ================================================
            0xFF10 => {
                let old_negate = self.aud1sweep & 0x08 != 0;
                let new_negate = value & 0x08 != 0;

                if old_negate && !new_negate && self.channel1_state.sweep_negate_used {
                    self.channel1_state.is_active = false;
                }

                self.aud1sweep = value & 0x7F;
            }

            0xFF11 => {
                self.aud1len = value;
                self.channel1_state.length_timer =
                    64 - (value & 0x3F) as u16;
            }
            
            0xFF12 => {
                self.aud1env = value;

                // DAC disabled when upper five bits are zero.
                if value & 0xF8 == 0 {
                    self.channel1_state.is_active = false;
                }
            }

            0xFF13 => {
                self.aud1low = value;
            }

            0xFF14 => {
                // Trigger bit is not stored.
                self.aud1high = value & 0x47;

                if value & 0x80 != 0 {
                    let frequency =
                        (((value & 0x07) as u16) << 8)
                        | self.aud1low as u16;

                    let state = &mut self.channel1_state;

                    state.duty_position = 0;
                    state.period_counter = (2048 - frequency) * 4;

                    // Reload length only if the counter is zero.
                    if state.length_timer == 0 {
                        state.length_timer = 64;
                    }

                    // Envelope initialization.
                    state.current_volume = self.aud1env >> 4;

                    state.envelope_timer = match self.aud1env & 0x07 {
                        0 => 8,
                        n => n as u16,
                    };

                    // DAC determines whether the channel actually activates.
                    state.is_active = self.aud1env & 0xF8 != 0;

                    // Initialize sweep.
                    let pace = (self.aud1sweep >> 4) & 0x07;
                    let shift = self.aud1sweep & 0x07;

                    state.sweep_shadow_frequency = frequency;

                    state.sweep_timer = if pace == 0 {
                        8
                    } else {
                        pace
                    };

                    state.sweep_enabled = pace != 0 || shift != 0;
                    state.sweep_negate_used = false;

                    // Initial overflow check.
                    if shift != 0 {
                        let _ = self.calculate_sweep();
                    }
                }
            }

            // ================================================
            // Channel 2: Pulse
            // ================================================

            0xFF16 => {
                self.aud2len = value;
                self.channel2_state.length_timer =
                    64 - (value & 0x3F) as u16;
            }

            0xFF17 => {
                self.aud2env = value;

                if value & 0xF8 == 0 {
                    self.channel2_state.is_active = false;
                }
            }

            0xFF18 => {
                self.aud2low = value;
            }

            0xFF19 => {
                self.aud2high = value & 0x47;

                if value & 0x80 != 0 {
                    let frequency =
                        (((value & 0x07) as u16) << 8)
                        | self.aud2low as u16;

                    let state = &mut self.channel2_state;

                    state.duty_position = 0;
                    state.period_counter = (2048 - frequency) * 4;

                    if state.length_timer == 0 {
                        state.length_timer = 64;
                    }

                    state.current_volume = self.aud2env >> 4;

                    state.envelope_timer = match self.aud2env & 0x07 {
                        0 => 8,
                        n => n as u16,
                    };

                    state.is_active = self.aud2env & 0xF8 != 0;
                }
            }

            // ================================================
            // Channel 3: Wave
            // ================================================

            0xFF1B => {
                self.aud3len = value;
                self.channel3_state.length_timer =
                    256 - value as u16;
                return;
            }

            0xFF1A => {
                self.aud3ena = value & 0x80;

                if value & 0x80 == 0 {
                    self.channel3_state.is_active = false;
                }
            }

            0xFF1C => {
                self.aud3level = value & 0x60;
            }

            0xFF1D => {
                self.aud3low = value;
            }

            0xFF1E => {
                self.aud3high = value & 0x47;

                if value & 0x80 != 0 {
                    let frequency =
                        (((value & 0x07) as u16) << 8)
                        | self.aud3low as u16;

                    let state = &mut self.channel3_state;

                    state.wave_index = 0;
                    state.period = (2048 - frequency) * 2;
                    state.period_counter = state.period;

                    if state.length_timer == 0 {
                        state.length_timer = 256;
                    }

                    state.is_active = self.aud3ena & 0x80 != 0;
                }
            }

            // ================================================
            // Channel 4: Noise
            // ================================================

            0xFF20 => {
                self.aud4len = value & 0x3F;
                self.channel4_state.length_timer =
                    64 - (value & 0x3F) as u16;
            }

            0xFF21 => {
                self.aud4env = value;

                if value & 0xF8 == 0 {
                    self.channel4_state.is_active = false;
                }
            }

            0xFF22 => {
                self.aud4poly = value;
            }

            0xFF23 => {
                // Trigger bit is not stored.
                self.aud4go = value & 0x40;

                if value & 0x80 != 0 {
                    let state = &mut self.channel4_state;

                    state.lfsr_state = 0x7FFF;

                    if state.length_timer == 0 {
                        state.length_timer = 64;
                    }

                    state.current_volume = self.aud4env >> 4;

                    state.envelope_timer = match self.aud4env & 0x07 {
                        0 => 8,
                        n => n as u16,
                    };

                    state.is_active = self.aud4env & 0xF8 != 0;

                    let divisor_code = (self.aud4poly & 0x07) as u32;
                    let clock_shift = ((self.aud4poly >> 4) & 0x0F) as u32;

                    let divisor = match divisor_code {
                        0 => 8,
                        n => n * 16,
                    };

                    state.period_counter = divisor << clock_shift;
                }
            }

            // ================================================
            // Global APU registers
            // ================================================

            0xFF24 => {
                self.audvol = value;
            }

            0xFF25 => {
                self.audterm = value;
            }

            _ => {}
        }
    }

}
