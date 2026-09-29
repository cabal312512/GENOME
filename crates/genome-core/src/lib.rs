// Source lineage f51e1a82f64b3feef5fc4810316f0406.
//! A bounded, deterministic image language. No filesystem, GUI, or network access.
pub mod advanced;
pub mod format;
pub mod partition;
pub mod recipe;
pub mod search;
pub mod solve;
pub use format::{Op, Program, decode, encode, inspect, parse, rgb565, unpack565};
pub use search::{Candidate, LedgerEntry, Metrics, Objective, Search, ablate};

pub type Result<T> = std::result::Result<T, String>;
pub const MAX_BYTES: usize = 16384;
pub const BUDGETS: [usize; 10] = [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[u8; 3]>,
}
impl RgbImage {
    pub fn new(width: usize, height: usize, color: [u8; 3]) -> Self {
        assert!((1..=512).contains(&width) && (1..=512).contains(&height));
        Self {
            width,
            height,
            pixels: vec![color; width * height],
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.pixels.iter().flatten().copied().collect()
    }
    pub fn resize(&self, width: usize, height: usize) -> Self {
        let mut out = Self::new(width, height, [0; 3]);
        for y in 0..height {
            for x in 0..width {
                let x0 = x * self.width / width;
                let x1 = ((x + 1) * self.width / width).max(x0 + 1).min(self.width);
                let y0 = y * self.height / height;
                let y1 = ((y + 1) * self.height / height)
                    .max(y0 + 1)
                    .min(self.height);
                let mut s = [0u64; 3];
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        for (c, sum) in s.iter_mut().enumerate() {
                            *sum += self.pixels[yy * self.width + xx][c] as u64;
                        }
                    }
                }
                let n = ((x1 - x0) * (y1 - y0)) as u64;
                out.pixels[y * width + x] = s.map(|v| ((v + n / 2) / n) as u8);
            }
        }
        out
    }
}

pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100000001b3)
    })
}

/// Image-space mapping used by the GUI after removing aspect-ratio letterboxing.
pub fn normalized_rect(a: [f32; 2], b: [f32; 2], width: usize, height: usize) -> [usize; 4] {
    let x0 = (a[0].min(b[0]).clamp(0., 1.) * width as f32).floor() as usize;
    let y0 = (a[1].min(b[1]).clamp(0., 1.) * height as f32).floor() as usize;
    let x1 = (a[0].max(b[0]).clamp(0., 1.) * width as f32).ceil() as usize;
    let y1 = (a[1].max(b[1]).clamp(0., 1.) * height as f32).ceil() as usize;
    [x0.min(width), y0.min(height), x1.min(width), y1.min(height)]
}
