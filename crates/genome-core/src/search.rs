use crate::format::{bounds, forward_haar};
use crate::{
    BUDGETS, MAX_BYTES, Op, Program, Result, RgbImage, decode, encode, fingerprint, rgb565,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Metrics {
    pub global: f64,
    pub region: f64,
    pub edge: f64,
    pub total: f64,
}
#[derive(Clone)]
pub struct Objective {
    pub target: RgbImage,
    pub mask: Vec<u8>,
    pub strength: f64,
    pub id: u64,
    levels: Vec<RgbImage>,
}
fn mse(a: &RgbImage, b: &RgbImage) -> f64 {
    let sum: u64 = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .map(|(a, b)| {
            (0..3)
                .map(|c| {
                    let d = a[c] as i64 - b[c] as i64;
                    (d * d) as u64
                })
                .sum::<u64>()
        })
        .sum();
    sum as f64 / (a.pixels.len() * 3) as f64 / 65025. * 100.
}
impl Objective {
    pub fn new(target: RgbImage, mut mask: Vec<u8>, strength: f64) -> Self {
        if mask.len() != target.pixels.len() {
            mask = vec![0; target.pixels.len()];
        }
        let strength = if strength.is_finite() {
            strength.clamp(0., 16.)
        } else {
            0.
        };
        let mut id =
            fingerprint(&target.bytes()) ^ fingerprint(&mask).rotate_left(17) ^ strength.to_bits();
        id ^= (target.width as u64) << 32 | target.height as u64;
        let max = target.width.max(target.height);
        let levels = [32, 64, 128]
            .iter()
            .map(|n| {
                target.resize(
                    (target.width * n / max).max(1),
                    (target.height * n / max).max(1),
                )
            })
            .collect();
        Self {
            target,
            mask,
            strength,
            id,
            levels,
        }
    }
    pub fn score(&self, image: &RgbImage) -> Metrics {
        assert_eq!(
            (image.width, image.height),
            (self.target.width, self.target.height)
        );
        let global = mse(image, &self.target);
        let mut multi = global * 0.5;
        let mut edge = 0.;
        for (k, t) in self.levels.iter().enumerate() {
            let a = image.resize(t.width, t.height);
            multi += mse(&a, t) * [0.1, 0.15, 0.25][k];
            if k == 1 {
                let mut n = 0u64;
                for y in 0..t.height {
                    for x in 0..t.width {
                        for (dx, dy) in [(1, 0), (0, 1)] {
                            if x + dx >= t.width || y + dy >= t.height {
                                continue;
                            }
                            let i = y * t.width + x;
                            let j = (y + dy) * t.width + x + dx;
                            for c in 0..3 {
                                let d = (t.pixels[j][c] as i32 - t.pixels[i][c] as i32)
                                    - (a.pixels[j][c] as i32 - a.pixels[i][c] as i32);
                                edge += (d * d) as f64;
                                n += 1;
                            }
                        }
                    }
                }
                edge = if n > 0 {
                    edge / n as f64 / 65025. * 100.
                } else {
                    0.
                };
            }
        }
        let mut sum = 0f64;
        let mut n = 0u64;
        for (i, m) in self.mask.iter().enumerate() {
            if *m > 0 {
                for c in 0..3 {
                    let d = image.pixels[i][c] as f64 - self.target.pixels[i][c] as f64;
                    sum += d * d * *m as f64;
                }
                n += *m as u64;
            }
        }
        let region = if n > 0 {
            sum / (n * 3) as f64 / 65025. * 100.
        } else {
            0.
        };
        Metrics {
            global,
            region,
            edge,
            total: multi + edge * 0.05 + self.strength * region,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Candidate {
    pub bytes: Vec<u8>,
    pub image: RgbImage,
    pub metrics: Metrics,
    pub objective_id: u64,
    pub id: u64,
}
impl Candidate {
    pub fn from_bytes(bytes: Vec<u8>, obj: &Objective) -> Result<Self> {
        let image = decode(&bytes)?;
        if (image.width, image.height) != (obj.target.width, obj.target.height) {
            return Err("Candidate canvas does not match target".into());
        }
        let metrics = obj.score(&image);
        let id = fingerprint(&bytes);
        Ok(Self {
            bytes,
            image,
            metrics,
            objective_id: obj.id,
            id,
        })
    }
}
#[derive(Clone, Debug)]
pub struct LedgerEntry {
    pub index: usize,
    pub name: &'static str,
    pub saved_bytes: usize,
    pub error_change: f64,
    pub without: Arc<Candidate>,
    pub bounds: [u8; 4],
}
pub fn ablate(candidate: &Candidate, obj: &Objective) -> Result<Vec<LedgerEntry>> {
    let p = crate::parse(&candidate.bytes)?;
    let current = obj.score(&candidate.image).total;
    p.ops
        .iter()
        .enumerate()
        .map(|(i, op)| {
            let mut without = p.clone();
            without.ops.remove(i);
            let without = Arc::new(Candidate::from_bytes(encode(&without)?, obj)?);
            Ok(LedgerEntry {
                index: i,
                name: op.name(),
                saved_bytes: candidate.bytes.len() - without.bytes.len(),
                error_change: without.metrics.total - current,
                without,
                bounds: op.bounds(),
            })
        })
        .collect()
}

pub struct Search {
    pub objective: Objective,
    pub pool: Vec<Arc<Candidate>>,
    pub baselines: Vec<Arc<Candidate>>,
    pub evaluated: u64,
    pub improvements: u64,
    pub history: Vec<Arc<Candidate>>,
    rng: u64,
    steps: u64,
}
impl Search {
    pub fn new(objective: Objective, seed: u64) -> Self {
        let mut s = Self {
            objective,
            pool: Vec::new(),
            baselines: Vec::new(),
            evaluated: 0,
            improvements: 0,
            history: Vec::new(),
            rng: seed.max(1),
            steps: 0,
        };
        let t = &s.objective.target;
        let p = Program {
            width: t.width as u16,
            height: t.height as u16,
            background: rgb565(t.resize(1, 1).pixels[0]),
            ops: vec![],
        };
        s.consider(p);
        s
    }
    fn random(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng as usize) % n.max(1)
    }
    pub fn consider(&mut self, p: Program) -> bool {
        let Ok(bytes) = encode(&p) else {
            return false;
        };
        if self.pool.iter().any(|c| c.bytes == bytes) {
            return false;
        }
        let Ok(c) = Candidate::from_bytes(bytes, &self.objective) else {
            return false;
        };
        self.evaluated += 1;
        if self
            .pool
            .iter()
            .any(|o| o.bytes.len() <= c.bytes.len() && o.metrics.total <= c.metrics.total)
        {
            return false;
        }
        self.pool
            .retain(|o| !(o.bytes.len() >= c.bytes.len() && o.metrics.total >= c.metrics.total));
        let c = Arc::new(c);
        self.pool.push(c.clone());
        self.pool.sort_by_key(|c| c.bytes.len());
        self.improvements += 1;
        self.history.push(c);
        if self.history.len() > 24 {
            self.history.remove(0);
        }
        // DNA lengths are bounded to 8192; additionally cap the Pareto frontier.
        if self.pool.len() > 192 {
            let protected: Vec<_> = BUDGETS
                .iter()
                .filter_map(|b| self.best(*b).map(|c| c.id))
                .collect();
            if let Some(i) =
                (1..self.pool.len() - 1).find(|i| !protected.contains(&self.pool[*i].id))
            {
                self.pool.remove(i);
            }
        }
        true
    }
    pub fn best(&self, budget: usize) -> Option<Arc<Candidate>> {
        self.pool
            .iter()
            .filter(|c| c.bytes.len() <= budget)
            .min_by(|a, b| a.metrics.total.total_cmp(&b.metrics.total))
            .cloned()
    }
    pub fn seed_grid(&mut self, budget: usize) {
        let t = &self.objective.target;
        let mut p = Program {
            width: t.width as u16,
            height: t.height as u16,
            background: rgb565(t.resize(1, 1).pixels[0]),
            ops: vec![],
        };
        let capacity = budget.saturating_sub(20) / 2;
        if capacity == 0 {
            return;
        }
        let aspect = t.width as f64 / t.height as f64;
        let gw = ((capacity as f64 * aspect).sqrt() as usize)
            .clamp(1, 64)
            .min(capacity);
        let gh = (capacity / gw).clamp(1, 64);
        let grid = t.resize(gw, gh);
        for smooth in [false, true] {
            p.ops = vec![Op::Grid {
                w: gw as u8,
                h: gh as u8,
                smooth,
                colors: grid.pixels.iter().map(|c| rgb565(*c)).collect(),
            }];
            self.consider(p.clone());
        }
        if let Some(c) = self.best(budget) {
            self.baselines.push(c);
        }
    }
    pub fn seed_gradient(&mut self, vertical: bool) {
        let t = &self.objective.target;
        let line = if vertical {
            t.resize(1, 16)
        } else {
            t.resize(16, 1)
        };
        let mut a = [0u8; 3];
        let mut b = [0u8; 3];
        for c in 0..3 {
            let mean = line.pixels.iter().map(|p| p[c] as f64).sum::<f64>() / 16.;
            let slope = line
                .pixels
                .iter()
                .enumerate()
                .map(|(i, p)| (i as f64 - 7.5) * (p[c] as f64 - mean))
                .sum::<f64>()
                / 340.;
            a[c] = (mean - 7.5 * slope).round().clamp(0., 255.) as u8;
            b[c] = (mean + 7.5 * slope).round().clamp(0., 255.) as u8;
        }
        self.consider(Program {
            width: t.width as u16,
            height: t.height as u16,
            background: rgb565(t.resize(1, 1).pixels[0]),
            ops: vec![Op::Gradient {
                vertical,
                a: rgb565(a),
                b: rgb565(b),
            }],
        });
    }
    pub fn seed_all(&mut self) {
        for b in BUDGETS.into_iter().filter(|b| *b <= 8192) {
            for fraction in [55, 80, 100] {
                self.seed_grid((b * fraction / 100).max(22));
            }
        }
        self.seed_gradient(false);
        self.seed_gradient(true);
    }
    /// A separate greedy structural start prevents dense grids from crowding out
    /// useful intermediate geometric programs on flat artwork and logos.
    pub fn seed_shapes(&mut self) {
        let t = &self.objective.target;
        let (w, h) = (t.width, t.height);
        let mut groups = vec![(0usize, [0u64; 3], [w, h, 0, 0]); 512];
        for y in 0..h {
            for x in 0..w {
                let c = t.pixels[y * w + x];
                let k = (c[0] as usize / 32) * 64 + (c[1] as usize / 32) * 8 + c[2] as usize / 32;
                let (n, sum, r) = &mut groups[k];
                *n += 1;
                for j in 0..3 {
                    sum[j] += c[j] as u64;
                }
                r[0] = r[0].min(x);
                r[1] = r[1].min(y);
                r[2] = r[2].max(x + 1);
                r[3] = r[3].max(y + 1);
            }
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.0));
        groups.retain(|g| g.0 >= (w * h / 1000).max(1));
        groups.truncate(12);
        let color = |g: &(usize, [u64; 3], [usize; 4])| rgb565(g.1.map(|s| (s / g.0 as u64) as u8));
        let mut p = Program {
            width: w as u16,
            height: h as u16,
            background: color(&groups[0]),
            ops: vec![],
        };
        self.consider(p.clone());
        let mut error = Candidate::from_bytes(encode(&p).unwrap(), &self.objective)
            .unwrap()
            .metrics
            .total;
        for g in groups.iter().skip(1) {
            let [x0, y0, x1, y1] = g.2;
            let qx = |x: usize| (x * 255).div_ceil(w).min(255) as u8;
            let qy = |y: usize| (y * 255).div_ceil(h).min(255) as u8;
            let r = [qx(x0), qy(y0), qx(x1 - x0), qy(y1 - y0)];
            let c = color(g);
            let x = qx(x0);
            let y = qy(y0);
            let xx = qx(x1);
            let yy = qy(y1);
            let mx = qx((x0 + x1) / 2);
            let shapes = [
                Op::Rect {
                    r,
                    color: c,
                    alpha: 255,
                },
                Op::Ellipse {
                    r,
                    color: c,
                    alpha: 255,
                },
                Op::Triangle {
                    points: [mx, y, x, yy, xx, yy],
                    color: c,
                    alpha: 255,
                },
                Op::Triangle {
                    points: [x, y, xx, yy, x, yy],
                    color: c,
                    alpha: 255,
                },
                Op::Triangle {
                    points: [xx, y, xx, yy, x, yy],
                    color: c,
                    alpha: 255,
                },
            ];
            let mut winner = None;
            for op in shapes {
                let mut trial = p.clone();
                trial.ops.push(op);
                let bytes = encode(&trial).unwrap();
                let c = Candidate::from_bytes(bytes, &self.objective).unwrap();
                self.evaluated += 1;
                if c.metrics.total < error {
                    error = c.metrics.total;
                    winner = Some(trial.clone());
                }
                self.consider(trial);
            }
            if let Some(best) = winner {
                p = best;
            }
        }
    }
    fn hotspot(&mut self, image: &RgbImage) -> (usize, usize) {
        let mut best = 0;
        let mut err = -1.;
        for _ in 0..64 {
            let i = self.random(image.pixels.len());
            let weight = 1. + self.objective.mask[i] as f64 / 255. * self.objective.strength * 12.;
            let e = (0..3)
                .map(|c| {
                    (image.pixels[i][c] as f64 - self.objective.target.pixels[i][c] as f64).powi(2)
                })
                .sum::<f64>()
                * weight;
            if e > err {
                err = e;
                best = i;
            }
        }
        (best % image.width, best / image.width)
    }
    fn region_color(&self, r: [u8; 4], ellipse: bool) -> u16 {
        let t = &self.objective.target;
        let [x0, y0, x1, y1] = bounds(r, t.width, t.height);
        let mut sum = [0u64; 3];
        let mut n = 0u64;
        let w = (x1 - x0) as i64;
        let h = (y1 - y0) as i64;
        for y in y0..y1 {
            for x in x0..x1 {
                let dx = (2 * (x - x0) + 1) as i64 - w;
                let dy = (2 * (y - y0) + 1) as i64 - h;
                if ellipse && dx * dx * h * h + dy * dy * w * w > w * w * h * h {
                    continue;
                }
                let wt = 1
                    + (self.objective.mask[y * t.width + x] as f64 / 255.
                        * self.objective.strength
                        * 8.) as u64;
                for (c, s) in sum.iter_mut().enumerate() {
                    *s += t.pixels[y * t.width + x][c] as u64 * wt;
                }
                n += wt;
            }
        }
        rgb565(sum.map(|s| (s / n.max(1)) as u8))
    }
    fn residual(&self, image: &RgbImage, r: [u8; 4], count: usize) -> Op {
        let t = &self.objective.target;
        let [x0, y0, x1, y1] = bounds(r, t.width, t.height);
        let mut cells = [[0f64; 3]; 16];
        let mut ns = [0u32; 16];
        for y in y0..y1 {
            for x in x0..x1 {
                let k = (y - y0) * 4 / (y1 - y0) * 4 + (x - x0) * 4 / (x1 - x0);
                ns[k] += 1;
                for (c, cell) in cells[k].iter_mut().enumerate() {
                    *cell += t.pixels[y * t.width + x][c] as f64
                        - image.pixels[y * t.width + x][c] as f64;
                }
            }
        }
        for (a, n) in cells.iter_mut().zip(ns) {
            for v in a {
                *v /= n.max(1) as f64;
            }
        }
        let coeff = forward_haar(cells);
        let scale = (coeff.iter().flatten().map(|x| x.abs()).fold(0f64, f64::max) / 127.)
            .ceil()
            .clamp(1., 64.) as u8;
        let mut entries: Vec<_> = coeff
            .iter()
            .enumerate()
            .map(|(i, c)| {
                (
                    i as u8,
                    c.map(|v| (v / scale as f64).round().clamp(-127., 127.) as i8),
                )
            })
            .collect();
        entries.sort_by_key(|(i, c)| {
            // Coarse Haar functions cover more output cells; weight their energy.
            let row = (*i as usize / 4).min(2);
            let col = (*i as usize % 4).min(2);
            let weight = if row < 2 { 2 } else { 1 } * if col < 2 { 2 } else { 1 };
            -(c.iter().map(|v| (*v as i32).pow(2)).sum::<i32>() * weight)
        });
        entries.retain(|(_, c)| *c != [0; 3]);
        entries.truncate(count.min(16));
        if entries.is_empty() {
            entries.push((0, [0; 3]));
        }
        entries.sort_by_key(|v| v.0);
        Op::Haar {
            r,
            scale,
            coeffs: entries,
        }
    }
    /// One bounded proposal. Every accepted candidate is serialized and decoded in full.
    pub fn step(&mut self, requested_budget: usize) {
        self.steps += 1;
        let budget = if self.steps.is_multiple_of(4) {
            // Keep the v1 random schedule for v1-size experiments.
            BUDGETS[self.random(if requested_budget <= 8192 {
                9
            } else {
                BUDGETS.len()
            })]
        } else {
            requested_budget.clamp(32, MAX_BYTES)
        };
        let mode = self.random(12);
        let cost = match mode {
            0 => 2,
            1..=3 => 11 + 4 * self.random(10),
            _ => 8,
        };
        let base_budget = if mode >= 9 {
            budget
        } else {
            budget.saturating_sub(cost).max(16)
        };
        let Some(base) = self.best(base_budget) else {
            return;
        };
        let Ok(mut p) = crate::parse(&base.bytes) else {
            return;
        };
        if mode == 0 {
            p.ops.push(Op::Mirror {
                vertical: self.random(2) == 1,
            });
            self.consider(p);
            return;
        }
        if mode == 9 && !p.ops.is_empty() {
            let i = self.random(p.ops.len());
            p.ops.remove(i);
            self.consider(p);
            return;
        }
        if mode == 10 && !p.ops.is_empty() {
            let i = self.random(p.ops.len());
            let mut modified = p.ops[i].clone();
            match &mut modified {
                Op::Grid { colors, smooth, .. } => {
                    if self.random(3) == 0 {
                        *smooth = !*smooth;
                    } else {
                        let j = self.random(colors.len());
                        let c = crate::unpack565(colors[j]);
                        let channel = self.random(3);
                        let delta = if self.random(2) == 0 { -8 } else { 8 };
                        let mut c = c;
                        c[channel] = (c[channel] as i32 + delta).clamp(0, 255) as u8;
                        colors[j] = rgb565(c);
                    }
                }
                Op::Rect { r, color, alpha } | Op::Ellipse { r, color, alpha } => {
                    let axis = self.random(4);
                    r[axis] = (r[axis] as i32 + if self.random(2) == 0 { -4 } else { 4 })
                        .clamp(0, 255) as u8;
                    *color = self.region_color(*r, false);
                    *alpha = 255;
                }
                _ => {
                    p.ops.remove(i);
                    self.consider(p);
                    return;
                }
            }
            p.ops[i] = modified;
            self.consider(p);
            return;
        }
        let (x, y) = self.hotspot(&base.image);
        let sizes = [8usize, 16, 24, 40, 64, 96, 144, 255];
        let mut rw = sizes[self.random(sizes.len())];
        let mut rh = rw;
        if self.random(3) == 0 {
            rh = sizes[self.random(sizes.len())];
        }
        if self.steps.is_multiple_of(11) {
            rw = 255;
            rh = 255;
        }
        let px = x * 255 / base.image.width;
        let py = y * 255 / base.image.height;
        let r = [
            px.saturating_sub(rw / 2).min(255 - rw) as u8,
            py.saturating_sub(rh / 2).min(255 - rh) as u8,
            rw as u8,
            rh as u8,
        ];
        let op = if mode <= 3 {
            let count = budget.saturating_sub(base.bytes.len() + 7) / 4;
            if count == 0 {
                return;
            }
            self.residual(&base.image, r, count)
        } else if mode == 8 {
            let x = r[0];
            let y = r[1];
            let xx = x.saturating_add(r[2]);
            let yy = y.saturating_add(r[3]);
            Op::Triangle {
                points: if self.random(2) == 0 {
                    [x, y, xx, y, xx, yy]
                } else {
                    [x, y, x, yy, xx, yy]
                },
                color: self.region_color(r, false),
                alpha: 255,
            }
        } else if mode.is_multiple_of(2) {
            Op::Ellipse {
                r,
                color: self.region_color(r, true),
                alpha: 255,
            }
        } else {
            Op::Rect {
                r,
                color: self.region_color(r, false),
                alpha: 255,
            }
        };
        p.ops.push(op);
        if let Ok(b) = encode(&p)
            && b.len() <= budget
        {
            self.consider(p);
        }
    }
}
