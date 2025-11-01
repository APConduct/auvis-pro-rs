use anyhow::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use gpui::*;
use mlua::{Lua, Table, Value};
use rustfft::{FftPlanner, num_complex::Complex};

const FFT_SIZE: usize = 2048;
const FREQ_BINS: usize = 128;

pub mod audio {

    use std::sync::{Arc, Mutex};

    use rustfft::{Fft, FftPlanner, num_complex::Complex};

    #[derive(Clone)]
    pub struct Frame {
        pub frequencies: Vec<f32>,
        pub timestamp: f64,
    }

    impl Default for Frame {
        fn default() -> Self {
            Self {
                frequencies: vec![0.0, super::FREQ_BINS as f32],
                timestamp: 0.0,
            }
        }
    }

    pub struct Processor {
        sample_buffer: Vec<f32>,
        fft_buffer: Vec<Complex<f32>>,
        planner: FftPlanner<f32>,
        current_frame: Arc<Mutex<Frame>>,
    }

    impl Processor {
        pub fn new() -> Self {
            Self {
                sample_buffer: vec![0.0; super::FFT_SIZE],
                fft_buffer: vec![Complex::new(0.0, 0.0); super::FFT_SIZE],
                planner: FftPlanner::new(),
                current_frame: Arc::new(Mutex::new(Frame::default())),
            }
        }

        pub fn process_samples(&mut self, samples: &[f32]) {
            let len = samples.len().min(super::FFT_SIZE);
            self.sample_buffer.rotate_left(len);
            self.sample_buffer[super::FFT_SIZE - len..].copy_from_slice(&samples[..len]);

            for (i, sample) in self.sample_buffer.iter().enumerate() {
                let window = 0.5
                    * (1.0
                        - (2.0 * std::f32::consts::PI * i as f32 / super::FFT_SIZE as f32).cos());
                self.fft_buffer[i] = Complex::new(sample * window, 0.0)
            }

            let fft = self.planner.plan_fft_forward(super::FFT_SIZE);
            fft.process(&mut self.fft_buffer);

            let mut frame = self.current_frame.lock().unwrap();
            for i in 0..super::FREQ_BINS {
                let freq_idx = Self::log_map(i, super::FREQ_BINS, super::FFT_SIZE / 2);
                let magnitude = self.fft_buffer[freq_idx].norm() / (super::FFT_SIZE as f32);
                frame.frequencies[i] = magnitude.min(1.0);
            }
            frame.timestamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64();
        }

        fn log_map(index: usize, bins: usize, max: usize) -> usize {
            let log_index = (index as f32 / bins as f32).powf(2.0) * max as f32;
            log_index as usize
        }

        pub fn get_frame_arc(&self) -> Arc<Mutex<Frame>> {
            self.current_frame.clone()
        }
    }
}

pub mod draw {
    #[derive(Clone, serde::Serialize, serde::Deserialize)]
    pub struct Command {
        pub draw_type: String,
        pub positions: Vec<(f32, f32)>,
        pub colors: Vec<f32>,
        pub smoothing: f32,
    }

    impl Default for Command {
        fn default() -> Self {
            Self {
                draw_type: "bars".to_string(),
                positions: Vec::new(),
                colors: Vec::new(),
                smoothing: 0.8,
            }
        }
    }
}

pub mod lua {
    use std::path::Path;

    use mlua::{Lua, Result};

    pub struct SkinEngine {
        lua: super::Lua,
        last_frame_time: f64,
    }

    impl SkinEngine {
        pub fn new() -> Result<Self> {
            let lua = Lua::new();

            lua.globals().set(
                "lerp",
                lua.create_function(|_, (a, b, t): (f32, f32, f32)| Ok(a + (b - a) * t))?,
            )?;

            Ok(Self {
                lua,
                last_frame_time: 0.0,
            })
        }

        pub fn load_skin(&mut self, script_path: &Path) -> Result<()> {
            let script = std::fs::read_to_string(script_path)?;
            self.lua.load(&script).exec()?;
            Ok(())
        }

        pub fn load_skin_string(&mut self, script: &str) -> Result<()> {
            self.lua.load(script).exec()?;
            Ok(())
        }

        pub fn render_frame(
            &mut self,
            audio_frame: &super::audio::Frame,
        ) -> Result<super::draw::Command> {
            todo!()
        }
    }
}

fn main() {
    println!("Hello, world!");
}
