
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{
    traits::{Consumer, Split},
    HeapProd,
    HeapRb,
};

pub struct AudioSystem {
    pub producer: HeapProd<i16>,
    pub _stream: cpal::Stream,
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

        // Create and split the ring buffer.
        // Producer sends samples; consumer feeds the audio device.
        let (producer, mut consumer) =
            HeapRb::<i16>::new(16384).split();

        let error_callback = |err| {
            eprintln!("Audio stream error: {}", err);
        };

        let stream = match sample_format {
            cpal::SampleFormat::I16 => {
                device.build_output_stream(
                    config.clone(),
                    move |data: &mut [i16], _| {
                        for sample in data.iter_mut() {
                            *sample = consumer.try_pop().unwrap_or(0);
                        }
                    },
                    error_callback,
                    None,
                )
            }

            cpal::SampleFormat::F32 => {
                device.build_output_stream(
                    config.clone(),
                    move |data: &mut [f32], _| {
                        for sample in data.iter_mut() {
                            let value = consumer.try_pop().unwrap_or(0);
                            *sample = value as f32 / i16::MAX as f32;
                        }
                    },
                    error_callback,
                    None,
                )
            }

            cpal::SampleFormat::U16 => {
                device.build_output_stream(
                    config.clone(),
                    move |data: &mut [u16], _| {
                        for sample in data.iter_mut() {
                            let value = consumer.try_pop().unwrap_or(0);
                            *sample = (value as i32 + 32768) as u16;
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
        }
    }
}
