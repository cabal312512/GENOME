use genome_core::{Candidate, Result, RgbImage};
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub struct Imported {
    pub rgba: RgbaImage,
    pub source_size: (u32, u32),
    pub transparent: bool,
}
impl Imported {
    pub fn composite(&self, background: [u8; 3]) -> RgbImage {
        let mut out = RgbImage::new(
            self.rgba.width() as usize,
            self.rgba.height() as usize,
            [0; 3],
        );
        for (dst, src) in out.pixels.iter_mut().zip(self.rgba.pixels()) {
            for c in 0..3 {
                dst[c] = ((src[c] as u32 * src[3] as u32
                    + background[c] as u32 * (255 - src[3] as u32)
                    + 127)
                    / 255) as u8;
            }
        }
        out
    }
}
pub fn read_dna(path: &Path) -> Result<Vec<u8>> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > genome_core::MAX_BYTES as u64 {
        return Err("DNA exceeds 16384 bytes".into());
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    f.take((genome_core::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    genome_core::parse(&bytes)?;
    Ok(bytes)
}
pub fn load(path: &Path, longest: u32) -> Result<Imported> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err("Image exceeds 32 MiB".into());
    }
    let mut reader = ImageReader::new(std::io::BufReader::new(f))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    if w as u64 * h as u64 > 16_000_000 {
        return Err("Image exceeds 16 megapixels".into());
    }
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    img.apply_orientation(orientation);
    let size = (img.width(), img.height());
    let rgba = img
        .resize(longest, longest, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let transparent = rgba.pixels().any(|p| p[3] < 255);
    Ok(Imported {
        rgba,
        source_size: size,
        transparent,
    })
}
pub fn save_png(path: &Path, image: &RgbImage, scale: u32) -> Result<()> {
    let buffer = image::RgbImage::from_raw(image.width as u32, image.height as u32, image.bytes())
        .ok_or("Invalid RGB buffer")?;
    let buffer = if scale > 1 {
        image::imageops::resize(
            &buffer,
            buffer.width() * scale.min(8),
            buffer.height() * scale.min(8),
            image::imageops::FilterType::Nearest,
        )
    } else {
        buffer
    };
    buffer
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| e.to_string())
}
pub fn save_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|e| e.to_string())
}

pub fn verify(bytes: &[u8]) -> Result<String> {
    let expected = genome_core::decode(bytes)?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let parent = exe.parent().ok_or("Executable directory unavailable")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let dir = parent.join(format!(".genome-verify-{}-{stamp}", std::process::id()));
    fs::create_dir(&dir)
        .map_err(|e| format!("Cannot create portable verification directory: {e}"))?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("only.dna"));
            let _ = fs::remove_file(self.0.join("output.rgb"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    fs::write(dir.join("only.dna"), bytes).map_err(|e| e.to_string())?;
    let mut command = Command::new(exe);
    command
        .args(["--decode-raw", "only.dna", "output.rgb"])
        .current_dir(&dir)
        .env_clear();
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command
        .env("TEMP", &dir)
        .env("TMP", &dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) if !s.success() => return Err(format!("Independent decoder failed: {s}")),
            Some(_) => break,
            None => {}
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Independent decoder timed out".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let actual = fs::read(dir.join("output.rgb")).map_err(|e| e.to_string())?;
    if actual != expected.bytes() {
        return Err("Independent RGB reconstruction differs".into());
    }
    Ok(format!(
        "{} bytes · {} × {} · RGB match",
        bytes.len(),
        expected.width,
        expected.height
    ))
}

pub fn ladder(path: &Path, candidates: &[(usize, std::sync::Arc<Candidate>)]) -> Result<()> {
    if candidates.is_empty() {
        return Err("No solved budgets".into());
    }
    let cols = 3;
    let rows = candidates.len().div_ceil(cols);
    let cell_w = 280u32;
    let cell_h = 306u32;
    let mut canvas = image::RgbImage::from_pixel(
        cell_w * cols as u32,
        cell_h * rows as u32,
        image::Rgb([244, 243, 239]),
    );
    for (i, (budget, c)) in candidates.iter().enumerate() {
        let x = (i % cols) as u32 * cell_w;
        let y = (i / cols) as u32 * cell_h;
        let image =
            image::RgbImage::from_raw(c.image.width as u32, c.image.height as u32, c.image.bytes())
                .unwrap();
        let max = image.width().max(image.height());
        let img = image::imageops::resize(
            &image,
            (image.width() * 256 / max).max(1),
            (image.height() * 256 / max).max(1),
            image::imageops::FilterType::Nearest,
        );
        image::imageops::overlay(
            &mut canvas,
            &img,
            (x + (cell_w - img.width()) / 2) as i64,
            (y + 12 + (256 - img.height()) / 2) as i64,
        );
        bitmap_label(
            &mut canvas,
            x + 12,
            y + 282,
            &format!("{} / {} B", c.bytes.len(), budget),
        );
    }
    canvas
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| e.to_string())
}
fn bitmap_label(img: &mut image::RgbImage, x: u32, y: u32, text: &str) {
    for (i, ch) in text.chars().enumerate() {
        let rows = match ch {
            '0' => [14, 17, 19, 21, 25, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 2, 4, 8, 31],
            '3' => [30, 1, 1, 14, 1, 1, 30],
            '4' => [2, 6, 10, 18, 31, 2, 2],
            '5' => [31, 16, 16, 30, 1, 1, 30],
            '6' => [14, 16, 16, 30, 17, 17, 14],
            '7' => [31, 1, 2, 4, 8, 8, 8],
            '8' => [14, 17, 17, 14, 17, 17, 14],
            '9' => [14, 17, 17, 15, 1, 1, 14],
            'B' => [30, 17, 17, 30, 17, 17, 30],
            '/' => [1, 2, 2, 4, 8, 8, 16],
            _ => [0; 7],
        };
        for (yy, row) in rows.iter().enumerate() {
            for xx in 0..5 {
                if row & (1 << (4 - xx)) != 0 {
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let px = x + i as u32 * 12 + xx * 2 + dx;
                            let py = y + yy as u32 * 2 + dy;
                            if px < img.width() && py < img.height() {
                                img.put_pixel(px, py, image::Rgb([58, 61, 62]));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name)
    }
    #[test]
    fn input_formats_orientation_alpha() {
        for name in ["formats.jpg", "formats.webp", "formats.bmp", "formats.gif"] {
            let img = load(&fixture(name), 256).unwrap();
            assert_eq!(img.source_size, (24, 12));
            assert!(!img.transparent);
        }
        let img = load(&fixture("orientation.jpg"), 256).unwrap();
        assert_eq!(img.source_size, (12, 24));
        let img = load(&fixture("transparent.png"), 256).unwrap();
        assert!(img.transparent);
        assert_eq!(img.composite([255; 3]).pixels[0], [255; 3]);
        assert_eq!(img.composite([0; 3]).pixels[0], [0; 3]);
    }
}
