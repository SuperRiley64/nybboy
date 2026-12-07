
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{
    traits::{Consumer, Split},
    HeapProd,
    HeapRb,
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub struct AudioSystem {
    pub producer: HeapProd<i16>,
    pub _stream: cpal::Stream,
    pub sample_rate: u32,
    pub underruns: Arc<AtomicU64>,
}

impl AudioSystem {
    pub fn new() -> Self {
        let host = cpal::default_host();

        let device = host
            .default_output_device()
            .expect("No output device found");

        let supported_config = device
            .default_output_config()
            .expect("Failed to get default output config");

        let sample_format = supported_config.sample_format();
        let config: cpal::StreamConfig = supported_config.into();
        let sample_rate = config.sample_rate;
        let channels = config.channels as usize;

        // Create and split the ring buffer.
        // Producer sends samples; consumer feeds the audio device.
        let (producer, mut consumer) =
            HeapRb::<i16>::new(16384).split();

        let error_callback = |err| {
            eprintln!("Audio stream error: {}", err);
        };

        let underruns = Arc::new(AtomicU64::new(0));
        let callback_underruns = underruns.clone();

        let stream = match sample_format {
            cpal::SampleFormat::I16 => {
                let callback_underruns = underruns.clone();

                device.build_output_stream(
                    config.clone(),
                    move |data: &mut [i16], _| {
                        for frame in data.chunks_mut(channels) {
                            let value = match consumer.try_pop() {
                                Some(value) => value,
                                None => {
                                    callback_underruns.fetch_add(1, Ordering::Relaxed);
                                    0
                                }
                            };

                            frame.fill(value);
                        }
                    },
                    error_callback,
                    None,
                )
            }

            cpal::SampleFormat::F32 => {
                let callback_underruns = underruns.clone();

                device.build_output_stream(
                    config.clone(),
                    move |data: &mut [f32], _| {
                        for frame in data.chunks_mut(channels) {
                            let value = match consumer.try_pop() {
                                Some(value) => value,
                                None => {
                                    callback_underruns.fetch_add(1, Ordering::Relaxed);
                                    0
                                }
                            };

                            frame.fill(value as f32 / i16::MAX as f32);
                        }
                    },
                    error_callback,
                    None,
                )
            }

            cpal::SampleFormat::U16 => {
                let callback_underruns = underruns.clone();

                device.build_output_stream(
                    config.clone(),
                    move |data: &mut [u16], _| {
                        for frame in data.chunks_mut(channels) {
                            let value = match consumer.try_pop() {
                                Some(value) => value,
                                None => {
                                    callback_underruns.fetch_add(1, Ordering::Relaxed);
                                    0
                                }
                            };

                            let output = (value as i32 + 32768) as u16;
                            frame.fill(output);
                        }
                    },
                    error_callback,
                    None,
                )
            }

            format => panic!("Unsupported audio sample format: {:?}", format),
        }
        .expect("Failed to build audio stream");

        stream.play().expect("Failed to play audio stream");

        Self {
            producer,
            _stream: stream,
            sample_rate,
            underruns,
        }
    }
}
