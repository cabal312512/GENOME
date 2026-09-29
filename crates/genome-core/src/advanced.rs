//! Fit the basis that the canonical decoder actually uses, then quantize.
use crate::{Objective, Op, Program, rgb565, unpack565};

pub fn refit(obj: &Objective, budget: usize, passes: usize) -> Program {
    let t = &obj.target;
    let capacity = budget.saturating_sub(20) / 2;
    let gw = ((capacity as f64 * t.width as f64 / t.height as f64).sqrt() as usize)
        .clamp(1, 64)
        .min(capacity.max(1));
    let gh = (capacity / gw).clamp(1, 64);
    let n = gw * gh;
    let mut diagonal = vec![0.; n];
    // Bilinear nodes couple only to the 3x3 neighborhood, never a dense matrix.
    let mut matrix = vec![[0.; 9]; n];
    let mut rhs = vec![[0.; 3]; n];
    let mask_mass = obj
        .mask
        .iter()
        .map(|m| *m as f64 / 255.)
        .sum::<f64>()
        .max(1.);
    for y in 0..t.height {
        for x in 0..t.width {
            let fx = x as f64 * (gw - 1) as f64 / (t.width - 1).max(1) as f64;
            let fy = y as f64 * (gh - 1) as f64 / (t.height - 1).max(1) as f64;
            let xx = fx.floor() as usize;
            let yy = fy.floor() as usize;
            let dx = fx - xx as f64;
            let dy = fy - yy as f64;
            let nodes = [
                (yy * gw + xx, (1. - dx) * (1. - dy)),
                (yy * gw + (xx + 1).min(gw - 1), dx * (1. - dy)),
                ((yy + 1).min(gh - 1) * gw + xx, (1. - dx) * dy),
                ((yy + 1).min(gh - 1) * gw + (xx + 1).min(gw - 1), dx * dy),
            ];
            let i = y * t.width + x;
            let wt =
                1. + obj.strength * t.pixels.len() as f64 / mask_mass * obj.mask[i] as f64 / 255.;
            for &(a, wa) in &nodes {
                if wa == 0. {
                    continue;
                }
                for (c, value) in rhs[a].iter_mut().enumerate() {
                    *value += wt * wa * t.pixels[i][c] as f64;
                }
                for &(b, wb) in &nodes {
                    if a == b {
                        diagonal[a] += wt * wa * wb;
                    } else {
                        let ox = b % gw;
                        let oy = b / gw;
                        let ax = a % gw;
                        let ay = a / gw;
                        let k = ((oy as isize - ay as isize + 1) * 3 + ox as isize - ax as isize
                            + 1) as usize;
                        matrix[a][k] += wt * wa * wb;
                    }
                }
            }
        }
    }
    let mut values: Vec<[f64; 3]> = t
        .resize(gw, gh)
        .pixels
        .iter()
        .map(|p| p.map(f64::from))
        .collect();
    for _ in 0..passes.min(64) {
        for a in 0..n {
            if diagonal[a] < 1e-9 {
                continue;
            }
            let mut b = rhs[a];
            for (k, coefficient) in matrix[a].iter().enumerate() {
                if k == 4 || matrix[a][k] == 0. {
                    continue;
                }
                let x = (a % gw) as isize + (k % 3) as isize - 1;
                let y = (a / gw) as isize + (k / 3) as isize - 1;
                if x < 0 || y < 0 || x >= gw as isize || y >= gh as isize {
                    continue;
                }
                for (c, v) in b.iter_mut().enumerate() {
                    *v -= coefficient * values[y as usize * gw + x as usize][c];
                }
            }
            values[a] = b.map(|v| (v / diagonal[a]).clamp(0., 255.));
        }
    }
    let colors = values
        .iter()
        .map(|c| rgb565(c.map(|v| v.round() as u8)))
        .collect();
    Program {
        width: t.width as u16,
        height: t.height as u16,
        background: rgb565(t.resize(1, 1).pixels[0]),
        ops: vec![Op::Grid {
            w: gw as u8,
            h: gh as u8,
            smooth: true,
            colors,
        }],
    }
}

pub fn quantized_error(sum: [f64; 3], square: f64, weight: f64) -> (u16, f64) {
    let color = rgb565(sum.map(|v| (v / weight.max(1e-9)).round().clamp(0., 255.) as u8));
    let rgb = unpack565(color);
    let e = square
        + (0..3)
            .map(|c| weight * (rgb[c] as f64).powi(2) - 2. * rgb[c] as f64 * sum[c])
            .sum::<f64>();
    (color, e.max(0.))
}
