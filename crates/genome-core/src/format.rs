use crate::{MAX_BYTES, Result, RgbImage};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Partition {
        data: Vec<u8>,
    },
    Grid {
        w: u8,
        h: u8,
        smooth: bool,
        colors: Vec<u16>,
    },
    Gradient {
        vertical: bool,
        a: u16,
        b: u16,
    },
    Rect {
        r: [u8; 4],
        color: u16,
        alpha: u8,
    },
    Ellipse {
        r: [u8; 4],
        color: u16,
        alpha: u8,
    },
    Triangle {
        points: [u8; 6],
        color: u16,
        alpha: u8,
    },
    Haar {
        r: [u8; 4],
        scale: u8,
        coeffs: Vec<(u8, [i8; 3])>,
    },
    Mirror {
        vertical: bool,
    },
}
impl Op {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Partition { .. } => "partition",
            Self::Grid { .. } => "grid",
            Self::Gradient { .. } => "gradient",
            Self::Rect { .. } => "rectangle",
            Self::Ellipse { .. } => "ellipse",
            Self::Triangle { .. } => "triangle",
            Self::Haar { .. } => "residual",
            Self::Mirror { .. } => "mirror",
        }
    }
    pub fn bounds(&self) -> [u8; 4] {
        match self {
            Self::Rect { r, .. } | Self::Ellipse { r, .. } | Self::Haar { r, .. } => *r,
            Self::Triangle { points: p, .. } => {
                let x = p[0].min(p[2]).min(p[4]);
                let y = p[1].min(p[3]).min(p[5]);
                [
                    x,
                    y,
                    p[0].max(p[2]).max(p[4]) - x,
                    p[1].max(p[3]).max(p[5]) - y,
                ]
            }
            _ => [0, 0, 255, 255],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub width: u16,
    pub height: u16,
    pub background: u16,
    pub ops: Vec<Op>,
}
pub fn rgb565(c: [u8; 3]) -> u16 {
    (((c[0] as u16 * 31 + 127) / 255) << 11)
        | (((c[1] as u16 * 63 + 127) / 255) << 5)
        | ((c[2] as u16 * 31 + 127) / 255)
}
pub fn unpack565(c: u16) -> [u8; 3] {
    [
        (((c >> 11) * 255 + 15) / 31) as u8,
        ((((c >> 5) & 63) * 255 + 31) / 63) as u8,
        (((c & 31) * 255 + 15) / 31) as u8,
    ]
}
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in data {
        c ^= *b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb88320u32 & (0u32.wrapping_sub(c & 1)));
        }
    }
    !c
}
pub fn encode(p: &Program) -> Result<Vec<u8>> {
    if p.width == 0 || p.height == 0 || p.width > 512 || p.height > 512 || p.ops.len() > 1024 {
        return Err("Invalid canvas or operation count".into());
    }
    if p.width as u64 * p.height as u64 * p.ops.len() as u64 > 64 * 1024 * 1024 {
        return Err("DNA exceeds decoder work limit".into());
    }
    let mut v = b"GDNA\x01\x00".to_vec();
    if p.ops.iter().any(|op| matches!(op, Op::Partition { .. })) {
        v[4] = 2;
    }
    v.extend(p.width.to_le_bytes());
    v.extend(p.height.to_le_bytes());
    v.extend(p.background.to_le_bytes());
    for op in &p.ops {
        match op {
            Op::Partition { data } => {
                crate::partition::validate(data, p.width as usize, p.height as usize)?;
                v.push(8);
                v.extend((data.len() as u16).to_le_bytes());
                v.extend(data);
            }
            Op::Grid {
                w,
                h,
                smooth,
                colors,
            } => {
                if *w == 0
                    || *h == 0
                    || *w > 64
                    || *h > 64
                    || colors.len() != *w as usize * *h as usize
                {
                    return Err("Invalid grid".into());
                }
                v.extend([1, *w, *h, *smooth as u8]);
                for c in colors {
                    v.extend(c.to_le_bytes());
                }
            }
            Op::Gradient { vertical, a, b } => {
                v.extend([2, *vertical as u8]);
                v.extend(a.to_le_bytes());
                v.extend(b.to_le_bytes());
            }
            Op::Rect { r, color, alpha } | Op::Ellipse { r, color, alpha } => {
                v.push(if matches!(op, Op::Rect { .. }) { 3 } else { 4 });
                v.extend(r);
                v.extend(color.to_le_bytes());
                v.push(*alpha);
            }
            Op::Triangle {
                points,
                color,
                alpha,
            } => {
                v.push(5);
                v.extend(points);
                v.extend(color.to_le_bytes());
                v.push(*alpha);
            }
            Op::Haar { r, scale, coeffs } => {
                if !(1..=64).contains(scale)
                    || coeffs.is_empty()
                    || coeffs.len() > 16
                    || coeffs.iter().any(|(i, _)| *i >= 16)
                    || coeffs.windows(2).any(|x| x[0].0 >= x[1].0)
                {
                    return Err("Invalid Haar block".into());
                }
                v.push(6);
                v.extend(r);
                v.extend([*scale, coeffs.len() as u8]);
                for (i, c) in coeffs {
                    v.push(*i);
                    v.extend(c.map(|x| x as u8));
                }
            }
            Op::Mirror { vertical } => {
                v.extend([7, *vertical as u8]);
            }
        }
        if v.len() + 4 > MAX_BYTES {
            return Err("DNA exceeds 16384 bytes".into());
        }
    }
    if v.len() + 4 > 8192 {
        v[4] = 2;
    }
    v.extend(crc32(&v).to_le_bytes());
    Ok(v)
}
struct Reader<'a> {
    v: &'a [u8],
    i: usize,
}
impl Reader<'_> {
    fn byte(&mut self) -> Result<u8> {
        let b = *self.v.get(self.i).ok_or("Truncated DNA instruction")?;
        self.i += 1;
        Ok(b)
    }
    fn word(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes([self.byte()?, self.byte()?]))
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut a = [0; N];
        for b in &mut a {
            *b = self.byte()?;
        }
        Ok(a)
    }
    fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Unknown instruction flag".into()),
        }
    }
}
pub fn parse(v: &[u8]) -> Result<Program> {
    if !(16..=MAX_BYTES).contains(&v.len()) {
        return Err("DNA length must be 16..16384 bytes".into());
    }
    if &v[..4] != b"GDNA" {
        return Err("Not a GENOME DNA file".into());
    }
    if ![1, 2].contains(&v[4]) || v[5] != 0 {
        return Err("Unsupported DNA version or flags".into());
    }
    if v[4] == 1 && v.len() > 8192 {
        return Err("DNA v1 exceeds its original size limit".into());
    }
    let end = v.len() - 4;
    if crc32(&v[..end]) != u32::from_le_bytes(v[end..].try_into().unwrap()) {
        return Err("DNA checksum mismatch".into());
    }
    let mut r = Reader { v: &v[..end], i: 6 };
    let mut p = Program {
        width: r.word()?,
        height: r.word()?,
        background: r.word()?,
        ops: Vec::new(),
    };
    if p.width == 0 || p.height == 0 || p.width > 512 || p.height > 512 {
        return Err("Canvas dimensions out of bounds".into());
    }
    while r.i < end {
        let op = match r.byte()? {
            8 if v[4] == 2 => {
                let count = r.word()? as usize;
                if count > MAX_BYTES || r.i + count > end {
                    return Err("Invalid partition length".into());
                }
                let data = r.v[r.i..r.i + count].to_vec();
                r.i += count;
                crate::partition::validate(&data, p.width as usize, p.height as usize)?;
                Op::Partition { data }
            }
            1 => {
                let w = r.byte()?;
                let h = r.byte()?;
                let smooth = r.flag()?;
                if w == 0 || h == 0 || w > 64 || h > 64 {
                    return Err("Grid dimensions out of bounds".into());
                }
                let mut colors = Vec::with_capacity(w as usize * h as usize);
                for _ in 0..w as usize * h as usize {
                    colors.push(r.word()?);
                }
                Op::Grid {
                    w,
                    h,
                    smooth,
                    colors,
                }
            }
            2 => Op::Gradient {
                vertical: r.flag()?,
                a: r.word()?,
                b: r.word()?,
            },
            3 => Op::Rect {
                r: r.array()?,
                color: r.word()?,
                alpha: r.byte()?,
            },
            4 => Op::Ellipse {
                r: r.array()?,
                color: r.word()?,
                alpha: r.byte()?,
            },
            5 => Op::Triangle {
                points: r.array()?,
                color: r.word()?,
                alpha: r.byte()?,
            },
            6 => {
                let rect = r.array()?;
                let scale = r.byte()?;
                let count = r.byte()?;
                if !(1..=64).contains(&scale) || !(1..=16).contains(&count) {
                    return Err("Invalid residual parameters".into());
                }
                let mut coeffs = Vec::with_capacity(count as usize);
                for _ in 0..count {
                    let i = r.byte()?;
                    if i >= 16 || coeffs.last().is_some_and(|(prev, _)| *prev >= i) {
                        return Err("Invalid residual coefficient index".into());
                    }
                    coeffs.push((i, r.array::<3>()?.map(|x| x as i8)));
                }
                Op::Haar {
                    r: rect,
                    scale,
                    coeffs,
                }
            }
            7 => Op::Mirror {
                vertical: r.flag()?,
            },
            _ => return Err("Unknown DNA opcode".into()),
        };
        p.ops.push(op);
        if p.ops.len() > 1024 {
            return Err("Too many DNA operations".into());
        }
    }
    if p.width as u64 * p.height as u64 * p.ops.len() as u64 > 64 * 1024 * 1024 {
        return Err("DNA exceeds decoder work limit".into());
    }
    Ok(p)
}
pub fn bounds(r: [u8; 4], w: usize, h: usize) -> [usize; 4] {
    let x = r[0] as usize * w / 255;
    let y = r[1] as usize * h / 255;
    [
        x,
        y,
        (x + (r[2] as usize * w / 255).max(1)).min(w),
        (y + (r[3] as usize * h / 255).max(1)).min(h),
    ]
}
fn blend(dst: &mut [u8; 3], color: [u8; 3], a: u8) {
    for c in 0..3 {
        dst[c] =
            ((color[c] as u32 * a as u32 + dst[c] as u32 * (255 - a as u32) + 127) / 255) as u8;
    }
}
/// Integer synthesis; maximum intermediate magnitude is bounded by format limits.
#[allow(clippy::needless_range_loop)] // Explicit row/column indexing defines the transform.
pub fn inverse_haar(mut a: [[i32; 3]; 16]) -> [[i32; 3]; 16] {
    for y in 0..4 {
        for c in 0..3 {
            let s = a[y * 4][c];
            let d = a[y * 4 + 1][c];
            let l = a[y * 4 + 2][c];
            let r = a[y * 4 + 3][c];
            a[y * 4][c] = s + d + l;
            a[y * 4 + 1][c] = s + d - l;
            a[y * 4 + 2][c] = s - d + r;
            a[y * 4 + 3][c] = s - d - r;
        }
    }
    for x in 0..4 {
        for c in 0..3 {
            let s = a[x][c];
            let d = a[4 + x][c];
            let l = a[8 + x][c];
            let r = a[12 + x][c];
            a[x][c] = s + d + l;
            a[4 + x][c] = s + d - l;
            a[8 + x][c] = s - d + r;
            a[12 + x][c] = s - d - r;
        }
    }
    a
}
#[allow(clippy::needless_range_loop)] // Keep analysis and normative synthesis visibly symmetric.
pub fn forward_haar(mut a: [[f64; 3]; 16]) -> [[f64; 3]; 16] {
    for x in 0..4 {
        for c in 0..3 {
            let p = a[x][c];
            let q = a[4 + x][c];
            let r = a[8 + x][c];
            let s = a[12 + x][c];
            a[x][c] = (p + q + r + s) / 4.;
            a[4 + x][c] = (p + q - r - s) / 4.;
            a[8 + x][c] = (p - q) / 2.;
            a[12 + x][c] = (r - s) / 2.;
        }
    }
    for y in 0..4 {
        for c in 0..3 {
            let p = a[y * 4][c];
            let q = a[y * 4 + 1][c];
            let r = a[y * 4 + 2][c];
            let s = a[y * 4 + 3][c];
            a[y * 4][c] = (p + q + r + s) / 4.;
            a[y * 4 + 1][c] = (p + q - r - s) / 4.;
            a[y * 4 + 2][c] = (p - q) / 2.;
            a[y * 4 + 3][c] = (r - s) / 2.;
        }
    }
    a
}
pub fn decode(bytes: &[u8]) -> Result<RgbImage> {
    let p = parse(bytes)?;
    let (w, h) = (p.width as usize, p.height as usize);
    let mut img = RgbImage::new(w, h, unpack565(p.background));
    for op in &p.ops {
        match op {
            Op::Partition { data } => crate::partition::render(data, &mut img)?,
            Op::Grid {
                w: gw,
                h: gh,
                smooth,
                colors,
            } => {
                let gw = *gw as usize;
                let gh = *gh as usize;
                let colors: Vec<_> = colors.iter().map(|c| unpack565(*c)).collect();
                for y in 0..h {
                    for x in 0..w {
                        let col = if !smooth {
                            colors[(y * gh / h) * gw + x * gw / w]
                        } else {
                            let fx = x as u64 * (gw - 1) as u64 * 65536 / (w - 1).max(1) as u64;
                            let fy = y as u64 * (gh - 1) as u64 * 65536 / (h - 1).max(1) as u64;
                            let xx = (fx >> 16) as usize;
                            let yy = (fy >> 16) as usize;
                            let dx = fx & 65535;
                            let dy = fy & 65535;
                            let p00 = colors[yy * gw + xx];
                            let p10 = colors[yy * gw + (xx + 1).min(gw - 1)];
                            let p01 = colors[(yy + 1).min(gh - 1) * gw + xx];
                            let p11 = colors[(yy + 1).min(gh - 1) * gw + (xx + 1).min(gw - 1)];
                            std::array::from_fn(|c| {
                                ((p00[c] as u64 * (65536 - dx) * (65536 - dy)
                                    + p10[c] as u64 * dx * (65536 - dy)
                                    + p01[c] as u64 * (65536 - dx) * dy
                                    + p11[c] as u64 * dx * dy
                                    + (1 << 31))
                                    >> 32) as u8
                            })
                        };
                        img.pixels[y * w + x] = col;
                    }
                }
            }
            Op::Gradient { vertical, a, b } => {
                let a = unpack565(*a);
                let b = unpack565(*b);
                let n = if *vertical { h } else { w };
                for y in 0..h {
                    for x in 0..w {
                        let t = if *vertical { y } else { x };
                        let d = (n - 1).max(1);
                        img.pixels[y * w + x] = std::array::from_fn(|c| {
                            ((a[c] as usize * (d - t) + b[c] as usize * t + d / 2) / d) as u8
                        });
                    }
                }
            }
            Op::Rect { r, color, alpha } | Op::Ellipse { r, color, alpha } => {
                let [x0, y0, x1, y1] = bounds(*r, w, h);
                let ww = (x1 - x0) as i64;
                let hh = (y1 - y0) as i64;
                let color = unpack565(*color);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let dx = (2 * (x - x0) + 1) as i64 - ww;
                        let dy = (2 * (y - y0) + 1) as i64 - hh;
                        if matches!(op, Op::Rect { .. })
                            || dx * dx * hh * hh + dy * dy * ww * ww <= ww * ww * hh * hh
                        {
                            blend(&mut img.pixels[y * w + x], color, *alpha);
                        }
                    }
                }
            }
            Op::Triangle {
                points: p,
                color,
                alpha,
            } => {
                let pts = [
                    (
                        p[0] as i64 * w as i64 * 2 / 255,
                        p[1] as i64 * h as i64 * 2 / 255,
                    ),
                    (
                        p[2] as i64 * w as i64 * 2 / 255,
                        p[3] as i64 * h as i64 * 2 / 255,
                    ),
                    (
                        p[4] as i64 * w as i64 * 2 / 255,
                        p[5] as i64 * h as i64 * 2 / 255,
                    ),
                ];
                let cross = |a: (i64, i64), b: (i64, i64), c: (i64, i64)| {
                    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
                };
                if cross(pts[0], pts[1], pts[2]) == 0 {
                    continue;
                }
                let color = unpack565(*color);
                for y in 0..h {
                    for x in 0..w {
                        let q = (x as i64 * 2 + 1, y as i64 * 2 + 1);
                        let e = [
                            cross(pts[0], pts[1], q),
                            cross(pts[1], pts[2], q),
                            cross(pts[2], pts[0], q),
                        ];
                        if e.iter().all(|v| *v >= 0) || e.iter().all(|v| *v <= 0) {
                            blend(&mut img.pixels[y * w + x], color, *alpha);
                        }
                    }
                }
            }
            Op::Haar { r, scale, coeffs } => {
                let mut a = [[0i32; 3]; 16];
                for (i, c) in coeffs {
                    a[*i as usize] = c.map(|v| v as i32 * *scale as i32);
                }
                let a = inverse_haar(a);
                let [x0, y0, x1, y1] = bounds(*r, w, h);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let cell = (y - y0) * 4 / (y1 - y0) * 4 + (x - x0) * 4 / (x1 - x0);
                        for (dst, delta) in img.pixels[y * w + x].iter_mut().zip(a[cell]) {
                            *dst = (*dst as i32 + delta).clamp(0, 255) as u8;
                        }
                    }
                }
            }
            Op::Mirror { vertical } => {
                if *vertical {
                    for y in h.div_ceil(2)..h {
                        for x in 0..w {
                            img.pixels[y * w + x] = img.pixels[(h - 1 - y) * w + x];
                        }
                    }
                } else {
                    for y in 0..h {
                        for x in w.div_ceil(2)..w {
                            img.pixels[y * w + x] = img.pixels[y * w + w - 1 - x];
                        }
                    }
                }
            }
        }
    }
    Ok(img)
}
pub fn inspect(bytes: &[u8]) -> Result<String> {
    let p = parse(bytes)?;
    let mut s = format!(
        "GENOME DNA v{}\n{} × {} RGB / {} bytes\nHeader + CRC: 16 bytes\nBackground: {:?}\n",
        bytes[4],
        p.width,
        p.height,
        bytes.len(),
        unpack565(p.background)
    );
    for (i, op) in p.ops.iter().enumerate() {
        let mut one = p.clone();
        one.ops = vec![op.clone()];
        s.push_str(&format!(
            "{:03}  {:10} {:4} B  {:?}\n",
            i + 1,
            op.name(),
            encode(&one)?.len() - 16,
            op
        ));
    }
    Ok(s)
}
