//! Editable, bounded recipes. All image-specific coefficients are serialized.
use crate::{Result, RgbImage, format::crc32};
pub const SINE: &[u8; 2048] = include_bytes!("../../../assets/sine1024.bin");
pub fn sine(phase: i32) -> i32 {
    let i = phase.rem_euclid(1024) as usize * 2;
    i16::from_le_bytes([SINE[i], SINE[i + 1]]) as i32
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub x: i8,
    pub y: i8,
    pub cosine: [i16; 3],
    pub sine: [i16; 3],
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Waves {
        mean: [u8; 3],
        terms: Vec<Term>,
    },
    Cells {
        w: u8,
        h: u8,
        palette: Vec<[u8; 3]>,
        indices: Vec<u8>,
        locked: Vec<bool>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub width: u16,
    pub height: u16,
    pub seed: u32,
    pub period_ms: u16,
    pub density: u8,
    pub shear: i8,
    pub warp: u8,
    pub gain: u16,
    pub phase: u16,
    pub motion: i8,
    pub shade: u8,
    pub kind: Kind,
}
impl Recipe {
    fn new(image: &RgbImage, kind: Kind) -> Self {
        Self {
            width: image.width as u16,
            height: image.height as u16,
            seed: 42,
            period_ms: 2400,
            density: 1,
            shear: 0,
            warp: 0,
            gain: 256,
            phase: 0,
            motion: 1,
            shade: 0,
            kind,
        }
    }
    pub fn validate(&self) -> Result<()> {
        if self.width == 0
            || self.height == 0
            || self.width > 512
            || self.height > 512
            || !(250..=30000).contains(&self.period_ms)
            || !(1..=12).contains(&self.density)
            || !(-8..=8).contains(&self.shear)
            || self.warp > 128
            || self.gain > 768
            || self.phase > 1023
            || !(-4..=4).contains(&self.motion)
            || self.shade > 64
        {
            return Err("Recipe parameters exceed limits".into());
        }
        match &self.kind {
            Kind::Waves { terms, .. } => {
                if terms.is_empty()
                    || terms.len() > 48
                    || terms.iter().any(|t| {
                        !(-31..=31).contains(&t.x)
                            || !(-31..=31).contains(&t.y)
                            || (t.x == 0 && t.y == 0)
                            || t.cosine
                                .iter()
                                .chain(&t.sine)
                                .any(|c| !(-8192..=8192).contains(c))
                    })
                {
                    return Err("Invalid periodic terms".into());
                }
            }
            Kind::Cells {
                w,
                h,
                palette,
                indices,
                locked,
            } => {
                if *w == 0
                    || *h == 0
                    || *w > 64
                    || *h > 64
                    || palette.is_empty()
                    || palette.len() > 16
                    || indices.len() != *w as usize * *h as usize
                    || locked.len() != indices.len()
                    || indices.iter().any(|i| *i as usize >= palette.len())
                {
                    return Err("Invalid palette grid".into());
                }
            }
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut b = b"GREC\x01".to_vec();
        b.push(if matches!(self.kind, Kind::Waves { .. }) {
            0
        } else {
            1
        });
        b.extend(self.width.to_le_bytes());
        b.extend(self.height.to_le_bytes());
        b.extend(self.seed.to_le_bytes());
        b.extend(self.period_ms.to_le_bytes());
        b.extend([self.density, self.shear as u8, self.warp]);
        b.extend(self.gain.to_le_bytes());
        b.extend(self.phase.to_le_bytes());
        b.extend([self.motion as u8, self.shade]);
        match &self.kind {
            Kind::Waves { mean, terms } => {
                b.extend(mean);
                b.push(terms.len() as u8);
                for t in terms {
                    b.extend([t.x as u8, t.y as u8]);
                    for c in t.cosine.iter().chain(&t.sine) {
                        b.extend(c.to_le_bytes());
                    }
                }
            }
            Kind::Cells {
                w,
                h,
                palette,
                indices,
                locked,
            } => {
                b.extend([*w, *h, palette.len() as u8]);
                for c in palette {
                    b.extend(c);
                }
                for pair in indices.chunks(2) {
                    b.push(pair[0] | pair.get(1).copied().unwrap_or(0) << 4);
                }
                for flags in locked.chunks(8) {
                    b.push(
                        flags
                            .iter()
                            .enumerate()
                            .fold(0, |v, (i, b)| v | ((*b as u8) << i)),
                    );
                }
            }
        }
        b.extend(crc32(&b).to_le_bytes());
        Ok(b)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if !(33..=8192).contains(&bytes.len()) || &bytes[..5] != b"GREC\x01" {
            return Err("Unsupported or oversized recipe".into());
        }
        let end = bytes.len() - 4;
        if crc32(&bytes[..end]) != u32::from_le_bytes(bytes[end..].try_into().unwrap()) {
            return Err("Recipe checksum mismatch".into());
        }
        let mut r = Reader {
            b: &bytes[..end],
            i: 5,
        };
        let tag = r.byte()?;
        let width = r.word()?;
        let height = r.word()?;
        let seed = u32::from_le_bytes(r.array()?);
        let period_ms = r.word()?;
        let density = r.byte()?;
        let shear = r.byte()? as i8;
        let warp = r.byte()?;
        let gain = r.word()?;
        let phase = r.word()?;
        let motion = r.byte()? as i8;
        let shade = r.byte()?;
        let kind = match tag {
            0 => {
                let mean = r.array()?;
                let count = r.byte()?;
                if !(1..=48).contains(&count) {
                    return Err("Invalid term count".into());
                }
                let mut terms = vec![];
                for _ in 0..count {
                    let x = r.byte()? as i8;
                    let y = r.byte()? as i8;
                    let mut co = [0; 3];
                    let mut si = [0; 3];
                    for v in co.iter_mut().chain(si.iter_mut()) {
                        *v = r.word()? as i16;
                    }
                    terms.push(Term {
                        x,
                        y,
                        cosine: co,
                        sine: si,
                    });
                }
                Kind::Waves { mean, terms }
            }
            1 => {
                let w = r.byte()?;
                let h = r.byte()?;
                let k = r.byte()?;
                if w == 0 || h == 0 || w > 64 || h > 64 || !(1..=16).contains(&k) {
                    return Err("Invalid cell dimensions".into());
                }
                let mut palette = vec![];
                for _ in 0..k {
                    palette.push(r.array()?);
                }
                let n = w as usize * h as usize;
                let mut indices = vec![];
                for _ in 0..n.div_ceil(2) {
                    let v = r.byte()?;
                    indices.extend([v & 15, v >> 4]);
                }
                indices.truncate(n);
                let mut locked = vec![];
                for _ in 0..n.div_ceil(8) {
                    let v = r.byte()?;
                    locked.extend((0..8).map(|i| v & (1 << i) != 0));
                }
                locked.truncate(n);
                Kind::Cells {
                    w,
                    h,
                    palette,
                    indices,
                    locked,
                }
            }
            _ => return Err("Unknown recipe type".into()),
        };
        if r.i != end {
            return Err("Trailing recipe bytes".into());
        }
        let out = Self {
            width,
            height,
            seed,
            period_ms,
            density,
            shear,
            warp,
            gain,
            phase,
            motion,
            shade,
            kind,
        };
        out.validate()?;
        Ok(out)
    }
    /// Coordinates and time are turns in 0..1024, wrapped before evaluation.
    pub fn sample(&self, x: i32, y: i32, time: i32) -> [u8; 3] {
        let time = time.rem_euclid(1024);
        let y = y.rem_euclid(1024);
        let x = x.rem_euclid(1024);
        let u = x * self.density as i32
            + self.shear as i32 * y
            + self.warp as i32 * sine(y + time) / 32767;
        let v = y * self.density as i32;
        match &self.kind {
            Kind::Waves { mean, terms } => {
                let mut sum = [0i64; 3];
                for (i, t) in terms.iter().enumerate() {
                    let hash = self
                        .seed
                        .wrapping_add(i as u32 * 131)
                        .wrapping_mul(1664525)
                        .wrapping_add(1013904223);
                    let p = t.x as i32 * u
                        + t.y as i32 * v
                        + time * self.motion as i32 * ((hash % 3 + 1) as i32)
                        + (hash % 1024) as i32 * self.phase as i32 / 1024;
                    let co = sine(p + 256) as i64;
                    let si = sine(p) as i64;
                    for (j, a) in sum.iter_mut().enumerate() {
                        *a += t.cosine[j] as i64 * co + t.sine[j] as i64 * si;
                    }
                }
                std::array::from_fn(|c| {
                    (mean[c] as i64 + sum[c] * self.gain as i64 / (32767 * 16 * 256)).clamp(0, 255)
                        as u8
                })
            }
            Kind::Cells {
                w,
                h,
                palette,
                indices,
                ..
            } => {
                let xx = u.rem_euclid(1024) as usize * *w as usize / 1024;
                let yy = v.rem_euclid(1024) as usize * *h as usize / 1024;
                let base = palette[indices[yy * *w as usize + xx] as usize];
                let shade =
                    self.shade as i32 * sine(u * 3 + v * 2 + time * self.motion as i32) / 32767;
                base.map(|c| (c as i32 + shade).clamp(0, 255) as u8)
            }
        }
    }
    pub fn render(&self, width: usize, height: usize, time: u16) -> Result<RgbImage> {
        self.validate()?;
        if width == 0 || height == 0 || width > 512 || height > 512 {
            return Err("Recipe canvas exceeds 512".into());
        }
        let mut img = RgbImage::new(width, height, [0; 3]);
        for y in 0..height {
            for x in 0..width {
                img.pixels[y * width + x] = self.sample(
                    (x * 1024 / width) as i32,
                    (y * 1024 / height) as i32,
                    time as i32,
                );
            }
        }
        Ok(img)
    }
    pub fn cleanup(&mut self) -> usize {
        let Kind::Cells {
            w,
            h,
            indices,
            locked,
            ..
        } = &mut self.kind
        else {
            return 0;
        };
        let old = indices.clone();
        let mut count = 0;
        for y in 1..*h as usize - 1 {
            for x in 1..*w as usize - 1 {
                let i = y * *w as usize + x;
                if locked[i] {
                    continue;
                }
                let neighbors = [
                    old[i - 1],
                    old[i + 1],
                    old[i - *w as usize],
                    old[i + *w as usize],
                ];
                if neighbors.iter().all(|c| *c == neighbors[0]) && old[i] != neighbors[0] {
                    indices[i] = neighbors[0];
                    count += 1;
                }
            }
        }
        count
    }
    pub fn merge_color(&mut self, from: usize, to: usize) -> Result<()> {
        let Kind::Cells {
            palette,
            indices,
            locked,
            ..
        } = &mut self.kind
        else {
            return Err("A palette recipe is required".into());
        };
        if from >= palette.len() || to >= palette.len() || from == to {
            return Err("Choose two different colors".into());
        }
        if indices
            .iter()
            .zip(locked.iter())
            .any(|(i, l)| *l && *i as usize == from)
        {
            return Err("Protected cells use this color".into());
        }
        for i in indices {
            if *i as usize == from {
                *i = to as u8;
            }
            if *i as usize > from {
                *i -= 1;
            }
        }
        palette.remove(from);
        Ok(())
    }
}
struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}
impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let v = *self.b.get(self.i).ok_or("Truncated recipe")?;
        self.i += 1;
        Ok(v)
    }
    fn word(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut b = [0; N];
        for v in &mut b {
            *v = self.byte()?;
        }
        Ok(b)
    }
}

/// Ordinary sparse Fourier regression, then coefficient quantization. No templates.
pub fn fit_waves_base(image: &RgbImage, terms: usize) -> Result<Recipe> {
    let n = 32;
    let small = image.resize(n, n);
    let mean = image.resize(1, 1).pixels[0];
    let mut all = vec![];
    let table: Vec<Vec<(f64, f64)>> = (0..32)
        .map(|f| {
            (0..32)
                .map(|x| {
                    let a = std::f64::consts::TAU * (f - 16) as f64 * (x as f64 + 0.5) / 32.;
                    (a.cos(), a.sin())
                })
                .collect()
        })
        .collect();
    for fx in 0i8..16 {
        for fy in -15i8..16 {
            if fx == 0 && fy <= 0 {
                continue;
            }
            let mut co = [0.; 3];
            let mut si = [0.; 3];
            for y in 0..n {
                for x in 0..n {
                    let (cx, sx) = table[(fx + 16) as usize][x];
                    let (cy, sy) = table[(fy + 16) as usize][y];
                    let a = cx * cy - sx * sy;
                    let b = sx * cy + cx * sy;
                    for c in 0..3 {
                        let v = small.pixels[y * n + x][c] as f64 - mean[c] as f64;
                        co[c] += v * a / 512.;
                        si[c] += v * b / 512.;
                    }
                }
            }
            let energy = co.iter().chain(&si).map(|v| v * v).sum::<f64>();
            all.push((
                energy,
                Term {
                    x: fx,
                    y: fy,
                    cosine: co.map(|v| (v * 16.).round().clamp(-8192., 8192.) as i16),
                    sine: si.map(|v| (v * 16.).round().clamp(-8192., 8192.) as i16),
                },
            ));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let r = Recipe::new(
        image,
        Kind::Waves {
            mean,
            terms: all
                .into_iter()
                .take(terms.clamp(1, 48))
                .map(|v| v.1)
                .collect(),
        },
    );
    Recipe::decode(&r.encode()?)
}

/// Correct the low-resolution proposal's phase and amplitude using the exact
/// integer playback basis on the original standard canvas. Sparse frequencies
/// stay fixed; three coordinate sweeps are bounded and repeatable.
pub fn fit_waves(image: &RgbImage, count: usize) -> Result<Recipe> {
    let mut r = fit_waves_base(image, count)?;
    let Kind::Waves { mean, terms } = &mut r.kind else {
        unreachable!()
    };
    let mut residual: Vec<[f64; 3]> = image
        .pixels
        .iter()
        .map(|p| std::array::from_fn(|c| p[c] as f64 - mean[c] as f64))
        .collect();
    let mut bases = vec![];
    let mut coefficients = vec![];
    for term in terms.iter() {
        for cosine in [true, false] {
            let mut basis = Vec::with_capacity(image.pixels.len());
            for y in 0..image.height {
                for x in 0..image.width {
                    let phase = term.x as i32 * (x * 1024 / image.width) as i32
                        + term.y as i32 * (y * 1024 / image.height) as i32
                        + if cosine { 256 } else { 0 };
                    basis.push(sine(phase) as i16);
                }
            }
            let coefficient = if cosine { term.cosine } else { term.sine }.map(|c| c as f64 / 16.);
            for (e, b) in residual.iter_mut().zip(&basis) {
                for c in 0..3 {
                    e[c] -= coefficient[c] * *b as f64 / 32767.;
                }
            }
            bases.push(basis);
            coefficients.push(coefficient);
        }
    }
    for _ in 0..3 {
        for (basis, coefficient) in bases.iter().zip(coefficients.iter_mut()) {
            let mut numerator = [0.; 3];
            let mut denominator = 0.;
            for (e, b) in residual.iter().zip(basis) {
                let b = *b as f64 / 32767.;
                denominator += b * b;
                for c in 0..3 {
                    numerator[c] += e[c] * b;
                }
            }
            let delta = numerator.map(|v| v / denominator.max(1e-9));
            for c in 0..3 {
                coefficient[c] += delta[c];
            }
            for (e, b) in residual.iter_mut().zip(basis) {
                for c in 0..3 {
                    e[c] -= delta[c] * *b as f64 / 32767.;
                }
            }
        }
    }
    for (i, term) in terms.iter_mut().enumerate() {
        term.cosine = coefficients[i * 2].map(|v| (v * 16.).round().clamp(-8192., 8192.) as i16);
        term.sine = coefficients[i * 2 + 1].map(|v| (v * 16.).round().clamp(-8192., 8192.) as i16);
    }
    // Delete only exactly zero quantized units; no imaginary padding to fill a budget.
    if terms.iter().any(|t| t.cosine != [0; 3] || t.sine != [0; 3]) {
        terms.retain(|t| t.cosine != [0; 3] || t.sine != [0; 3]);
    }
    Recipe::decode(&r.encode()?)
}

pub fn fit_cells(image: &RgbImage, mask: &[u8], grid: usize, colors: usize) -> Result<Recipe> {
    let longest = image.width.max(image.height);
    let w = (image.width * grid.clamp(8, 64) / longest).max(1);
    let h = (image.height * grid.clamp(8, 64) / longest).max(1);
    let mut small = image.resize(w, h);
    let mut locked = vec![false; w * h];
    if mask.len() == image.pixels.len() {
        // A marked one-pixel connection must influence its output cell before
        // quantization, rather than merely locking an already lost feature.
        let mut sums = vec![[0u64; 3]; w * h];
        let mut weights = vec![0u64; w * h];
        for (i, &priority) in mask.iter().enumerate() {
            if priority == 0 {
                continue;
            }
            let cell =
                (i / image.width * h / image.height) * w + (i % image.width * w / image.width);
            locked[cell] = true;
            weights[cell] += priority as u64;
            for (sum, channel) in sums[cell].iter_mut().zip(image.pixels[i]) {
                *sum += channel as u64 * priority as u64;
            }
        }
        for i in 0..w * h {
            if weights[i] > 0 {
                small.pixels[i] = sums[i].map(|v| ((v + weights[i] / 2) / weights[i]) as u8);
            }
        }
    }
    let mut palette = vec![small.resize(1, 1).pixels[0]];
    let dist = |a: [u8; 3], b: [u8; 3]| {
        (0..3)
            .map(|c| (a[c] as i32 - b[c] as i32).pow(2) as u32)
            .sum::<u32>()
    };
    while palette.len() < colors.clamp(2, 16) {
        let c = *small
            .pixels
            .iter()
            .max_by_key(|p| palette.iter().map(|c| dist(**p, *c)).min().unwrap())
            .unwrap();
        if palette.contains(&c) {
            break;
        }
        palette.push(c);
    }
    let mut indices = vec![0; w * h];
    for _ in 0..16 {
        let mut sum = vec![[0u64; 3]; palette.len()];
        let mut ns = vec![0; palette.len()];
        for (i, c) in small.pixels.iter().enumerate() {
            let k = palette
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| dist(*c, **p))
                .unwrap()
                .0;
            indices[i] = k as u8;
            ns[k] += 1;
            for j in 0..3 {
                sum[k][j] += c[j] as u64;
            }
        }
        for k in 0..palette.len() {
            if ns[k] > 0 {
                palette[k] = sum[k].map(|v| ((v + ns[k] / 2) / ns[k]) as u8);
            }
        }
    }
    let r = Recipe::new(
        image,
        Kind::Cells {
            w: w as u8,
            h: h as u8,
            palette,
            indices,
            locked,
        },
    );
    Recipe::decode(&r.encode()?)
}

pub fn crop(image: &RgbImage, mask: &[u8]) -> RgbImage {
    if mask.len() != image.pixels.len() {
        return image.clone();
    }
    let mut r = [image.width, image.height, 0, 0];
    for (i, m) in mask.iter().enumerate() {
        if *m > 0 {
            r[0] = r[0].min(i % image.width);
            r[1] = r[1].min(i / image.width);
            r[2] = r[2].max(i % image.width + 1);
            r[3] = r[3].max(i / image.width + 1);
        }
    }
    if r[2] <= r[0] || r[3] <= r[1] {
        return image.clone();
    }
    let mut out = RgbImage::new(r[2] - r[0], r[3] - r[1], [0; 3]);
    for y in r[1]..r[3] {
        for x in r[0]..r[2] {
            out.pixels[(y - r[1]) * out.width + x - r[0]] = image.pixels[y * image.width + x];
        }
    }
    out
}
