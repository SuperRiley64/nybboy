mod gameboy;
mod audio;
mod tests;

use gameboy::cpu::CPU;
use audio::AudioSystem;
use std::time::{Duration, Instant};
use std::thread;

use sdl3::event::Event;
use sdl3::pixels::PixelFormat;
use sdl3::render::{Canvas, Texture, TextureAccess};
use sdl3::video::Window;
use sdl3_sys::pixels::SDL_PixelFormat;
use sdl3::render::ScaleMode;
use sdl3::keyboard::Keycode;
use rfd::FileDialog;
use ringbuf::traits::Producer;
use std::sync::atomic::Ordering;


const GB_WIDTH: u32 = 160;
const GB_HEIGHT: u32 = 144;
const SCALE: u32 = 4;

const FRAME_T_CYCLES: u64 = 70_224;
const FRAME_DURATION: Duration = Duration::from_nanos(16_742_706);
const GB_CLOCK_HZ: u64 = 4_194_304;

fn rgb555_to_rgb888(color: u16) -> (u8, u8, u8) {
    let r5 = ((color >> 10) & 0x1F) as u8;
    let g5 = ((color >> 5) & 0x1F) as u8;
    let b5 = (color & 0x1F) as u8;

    // Expand 5-bit channels to 8-bit channels
    let r = (r5 << 3) | (r5 >> 2);
    let g = (g5 << 3) | (g5 >> 2);
    let b = (b5 << 3) | (b5 >> 2);

    (r, g, b)
}

fn update_screen(
    canvas: &mut Canvas<Window>,
    texture: &mut Texture,
    framebuffer: &[u16],
) {
    texture
        .with_lock(None, |buffer: &mut [u8], pitch: usize| {
            for y in 0..GB_HEIGHT as usize {
                for x in 0..GB_WIDTH as usize {
                    let color = framebuffer[y * GB_WIDTH as usize + x];
                    let (r, g, b) = rgb555_to_rgb888(color);

                    let offset = y * pitch + x * 3;

                    buffer[offset] = r;
                    buffer[offset + 1] = g;
                    buffer[offset + 2] = b;
                }
            }
        })
        .expect("Failed to lock/update framebuffer texture");

    canvas.clear();

    canvas
        .copy(texture, None, None)
        .expect("Failed to copy framebuffer texture");

    canvas.present();
}

fn main() {
    // Initialize SDL3
    let sdl = sdl3::init().expect("Failed to initialize SDL3");
    let video = sdl.video().expect("Failed to initialize video");

    // Create window
    let window = video
        .window(
            "Game Boy Emulator",
            GB_WIDTH * SCALE,
            GB_HEIGHT * SCALE,
        )
        .position_centered()
        .build()
        .expect("Failed to create window");

    let mut canvas = window.into_canvas();

    // Create framebuffer texture
    let texture_creator = canvas.texture_creator();

    let rgb24 = unsafe {
        PixelFormat::from_ll(SDL_PixelFormat::RGB24)
    };

    let mut texture = texture_creator
        .create_texture(
            rgb24,
            TextureAccess::Streaming,
            GB_WIDTH,
            GB_HEIGHT,
        )
        .expect("Failed to create framebuffer texture");

    texture.set_scale_mode(ScaleMode::Nearest);

    // Event pump
    let mut event_pump = sdl.event_pump().expect("Failed to create event pump");

    println!("Initializing CPU");
    let mut cpu = CPU::new();

    // Post-boot CPU state
    cpu.a = 0x01;
    cpu.f = 0xB0;
    cpu.b = 0x00;
    cpu.c = 0x13;
    cpu.d = 0x00;
    cpu.e = 0xD8;
    cpu.h = 0x01;
    cpu.l = 0x4D;
    cpu.sp = 0xFFFE;
    cpu.pc = 0x0100;

    // Load ROM
    println!("Loading test ROM");
    
    // Open the file browser
    if let Some(path) = FileDialog::new()
        .add_filter("Game Boy ROM", &["gb", "gbc", "gbx"])
        .set_title("Select a Game Boy ROM")
        .pick_file() 
    {
        cpu.bus.cartridge.load_rom(path.to_str().unwrap()).expect("Failed to load ROM");
    } else {
        println!("No ROM selected, exiting.");
        return;
    }

    println!("Test ROM loaded");

    // Emulation clocks
    let mut t_cycles: u64 = 0;
    let mut m_cycles: u64 = 0;

    let mut next_frame_time = Instant::now() + FRAME_DURATION;
    let mut next_event_poll = Instant::now();

    println!("Running CPU");

    // Audio Setup
    let audio_system = AudioSystem::new();
    let mut producer = audio_system.producer;
    let audio_sample_rate = audio_system.sample_rate as u64;
    let mut audio_sample_accumulator = 0u64;
    let mut audio_batch = Vec::with_capacity(512);

    'emulation: loop {
        t_cycles += 1;

        // Poll events regularly without doing it on every emulated T-cycle
        if Instant::now() >= next_event_poll {
            for event in event_pump.poll_iter() {
                match event {
                    Event::Quit { .. } => break 'emulation,
                    
                    // Handle Key Down events
                    Event::KeyDown { keycode, .. } => {
                        if let Some(keycode) = keycode {
                            match keycode {
                                Keycode::W => {
                                    cpu.bus.input.press_button(gameboy::input::Button::UP);
                                }
                                Keycode::A => {
                                    cpu.bus.input.press_button(gameboy::input::Button::LEFT);
                                }
                                Keycode::S => {
                                    cpu.bus.input.press_button(gameboy::input::Button::DOWN);
                                }
                                Keycode::D => {
                                    cpu.bus.input.press_button(gameboy::input::Button::RIGHT);
                                }
                                Keycode::Return => {
                                    cpu.bus.input.press_button(gameboy::input::Button::START);
                                }
                                Keycode::Tilde => {
                                    cpu.bus.input.press_button(gameboy::input::Button::SELECT);
                                }
                                Keycode::Down => {
                                    cpu.bus.input.press_button(gameboy::input::Button::B);
                                }
                                Keycode::Right => {
                                    cpu.bus.input.press_button(gameboy::input::Button::A);
                                }
                                _ => {}
                            }
                        }
                    }
                    
                    // Handle Key Up events
                    Event::KeyUp { keycode, .. } => {
                        if let Some(keycode) = keycode {
                            match keycode {
                                Keycode::W => {
                                    cpu.bus.input.release_button(gameboy::input::Button::UP);
                                }
                                Keycode::A => {
                                    cpu.bus.input.release_button(gameboy::input::Button::LEFT);
                                }
                                Keycode::S => {
                                    cpu.bus.input.release_button(gameboy::input::Button::DOWN);
                                }
                                Keycode::D => {
                                    cpu.bus.input.release_button(gameboy::input::Button::RIGHT);
                                }
                                Keycode::Return => {
                                    cpu.bus.input.release_button(gameboy::input::Button::START);
                                }
                                Keycode::Tilde => {
                                    cpu.bus.input.release_button(gameboy::input::Button::SELECT);
                                }
                                Keycode::Down => {
                                    cpu.bus.input.release_button(gameboy::input::Button::B);
                                }
                                Keycode::Right => {
                                    cpu.bus.input.release_button(gameboy::input::Button::A);
                                }
                                _ => {}
                            }
                        }
                    }
                    
                    _ => {}
                }
            }
            
            next_event_poll = Instant::now() + Duration::from_millis(2);
        }
        
        // Input: every T-cycle
        cpu.bus.input.cycle();
        
        // PPU: every T-cycle
        cpu.bus.ppu.cycle();
        
        // Timer: every T-cycle unless stopped
        if !cpu.stop {
            cpu.bus.timer.cycle(t_cycles);
        }
        
        // Serial: approximately 8192 Hz
        if t_cycles % 512 == 0 && !cpu.stop {
            cpu.bus.serial.cycle();
        }
        
        // Interrupt handling
        cpu.bus.irq_cycle();
        
        // APU: every T-cycle
        cpu.bus.apu.cycle();
        
        // CPU: one machine cycle every 4 T-cycles
        if t_cycles % 4 == 0 {
            cpu.cycle();
            m_cycles += 1;
        }
        
        // Render approximately once per Game Boy frame
        if t_cycles % FRAME_T_CYCLES == 0 {
            update_screen(
                &mut canvas,
                &mut texture,
                &cpu.bus.ppu.framebuffer,
            );
            
            // Frame pacing
            let now = Instant::now();
            
            if now < next_frame_time {
                thread::sleep(next_frame_time - now);
            }
            
            // Advance schedule; recover if we fall behind
            next_frame_time += FRAME_DURATION;
            
            if Instant::now() > next_frame_time {
                next_frame_time = Instant::now() + FRAME_DURATION;
            }
        }

        // Audio: generate samples at the device's sample rate
        audio_sample_accumulator += audio_sample_rate;

        if audio_sample_accumulator >= GB_CLOCK_HZ {
            audio_sample_accumulator -= GB_CLOCK_HZ;

            let samples = cpu.bus.apu.render_samples(1);
            audio_batch.extend_from_slice(&samples);
        }

        if audio_batch.len() >= 512 {
            for sample in audio_batch.drain(..) {
                if producer.try_push(sample).is_err() {
                    //eprintln!("Audio buffer full!");
                }
            }
        }
    }
    
    // Save the cartridge's RAM to a file
    cpu.bus.cartridge.save_game();

    println!("Emulator exited");
}
