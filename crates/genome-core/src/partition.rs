//! Bounded binary rectangular partition coding; absolute pixel coverage, no gaps.
use crate::{Objective, Op, Program, Result, RgbImage, unpack565};
use std::collections::BinaryHeap;

fn walk(data: &[u8], w: usize, h: usize, mut leaf: impl FnMut([usize; 4], u16)) -> Result<()> {
    let mut stack = vec![([0, 0, w, h], 0)];
    let mut i = 0;
    while let Some((r, depth)) = stack.pop() {
        if depth > 64 || i >= data.len() {
            return Err("Invalid partition tree depth or length".into());
        }
        let tag = data[i];
        i += 1;
        if tag == 0 {
            if i + 2 > data.len() {
                return Err("Truncated partition color".into());
            }
            leaf(r, u16::from_le_bytes([data[i], data[i + 1]]));
            i += 2;
        } else if tag == 1 || tag == 2 {
            let q = *data.get(i).ok_or("Truncated partition split")? as usize;
            i += 1;
            let axis = (tag - 1) as usize;
            let len = r[axis + 2] - r[axis];
            let split = q * len / 256;
            if split == 0 || split >= len {
                return Err("Empty partition child".into());
            }
            let mut a = r;
            let mut b = r;
            a[axis + 2] = r[axis] + split;
            b[axis] = a[axis + 2];
            stack.push((b, depth + 1));
            stack.push((a, depth + 1));
        } else {
            return Err("Unknown partition node".into());
        }
    }
    if i != data.len() {
        return Err("Trailing partition data".into());
    }
    Ok(())
}
pub fn validate(data: &[u8], w: usize, h: usize) -> Result<()> {
    walk(data, w, h, |_, _| {})
}
pub fn render(data: &[u8], out: &mut RgbImage) -> Result<()> {
    walk(data, out.width, out.height, |r, c| {
        let color = unpack565(c);
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                out.pixels[y * out.width + x] = color;
            }
        }
    })
}
struct Integral {
    width: usize,
    data: Vec<[f64; 5]>,
}
impl Integral {
    fn new(obj: &Objective) -> Self {
        let t = &obj.target;
        let width = t.width + 1;
        let mut data = vec![[0.; 5]; width * (t.height + 1)];
        let mass = obj
            .mask
            .iter()
            .map(|m| *m as f64 / 255.)
            .sum::<f64>()
            .max(1.);
        for y in 0..t.height {
            let mut row = [0.; 5];
            for x in 0..t.width {
                let i = y * t.width + x;
                let c = t.pixels[i];
                let wt =
                    1. + obj.strength * t.pixels.len() as f64 / mass * obj.mask[i] as f64 / 255.;
                row[0] += wt;
                for j in 0..3 {
                    row[j + 1] += wt * c[j] as f64;
                    row[4] += wt * (c[j] as f64).powi(2);
                }
                for j in 0..5 {
                    data[(y + 1) * width + x + 1][j] = data[y * width + x + 1][j] + row[j];
                }
            }
        }
        Self { width, data }
    }
    fn stats(&self, r: [usize; 4]) -> (u16, f64) {
        let [x, y, xx, yy] = r;
        let a = self.data[yy * self.width + xx];
        let b = self.data[y * self.width + xx];
        let c = self.data[yy * self.width + x];
        let d = self.data[y * self.width + x];
        let z: [f64; 5] = std::array::from_fn(|j| a[j] - b[j] - c[j] + d[j]);
        crate::advanced::quantized_error([z[1], z[2], z[3]], z[4], z[0])
    }
    fn split(&self, r: [usize; 4], midpoint: bool) -> (f64, u8, u8) {
        let old = self.stats(r).1;
        let mut best = (0., 0, 0);
        for axis in 0..2 {
            let len = r[axis + 2] - r[axis];
            let mut previous = 0;
            for q in 1..=255 {
                if midpoint && q != 128 {
                    continue;
                }
                let cut = q * len / 256;
                if cut == 0 || cut == previous {
                    continue;
                }
                previous = cut;
                let mut a = r;
                let mut b = r;
                a[axis + 2] = r[axis] + cut;
                b[axis] = a[axis + 2];
                let gain = old - self.stats(a).1 - self.stats(b).1;
                if gain > best.0 {
                    best = (gain, (axis + 1) as u8, q as u8);
                }
            }
        }
        best
    }
}
struct Node {
    r: [usize; 4],
    color: u16,
    split: Option<(u8, u8, usize, usize)>,
    depth: usize,
}
#[derive(PartialEq)]
struct Proposal(f64, usize, u8, u8);
impl Eq for Proposal {}
impl PartialOrd for Proposal {
    fn partial_cmp(&self, b: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(b))
    }
}
impl Ord for Proposal {
    fn cmp(&self, b: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&b.0).then(self.1.cmp(&b.1))
    }
}

pub fn fit(obj: &Objective, budget: usize, midpoint: bool) -> Program {
    let t = &obj.target;
    let integral = Integral::new(obj);
    let r = [0, 0, t.width, t.height];
    let color = integral.stats(r).0;
    let mut nodes = vec![Node {
        r,
        color,
        split: None,
        depth: 0,
    }];
    let mut queue = BinaryHeap::new();
    let s = integral.split(r, midpoint);
    queue.push(Proposal(s.0, 0, s.1, s.2));
    let mut bytes = 22;
    while bytes + 5 <= budget.min(crate::MAX_BYTES) {
        let Some(Proposal(gain, i, tag, q)) = queue.pop() else {
            break;
        };
        if gain <= 0. || nodes[i].depth >= 64 {
            continue;
        }
        let r = nodes[i].r;
        let axis = tag as usize - 1;
        let cut = q as usize * (r[axis + 2] - r[axis]) / 256;
        let mut a = r;
        let mut b = r;
        a[axis + 2] = r[axis] + cut;
        b[axis] = a[axis + 2];
        let start = nodes.len();
        let depth = nodes[i].depth + 1;
        nodes[i].split = Some((tag, q, start, start + 1));
        for bounds in [a, b] {
            let idx = nodes.len();
            nodes.push(Node {
                r: bounds,
                color: integral.stats(bounds).0,
                split: None,
                depth,
            });
            let s = integral.split(bounds, midpoint);
            if s.0 > 0. {
                queue.push(Proposal(s.0, idx, s.1, s.2));
            }
        }
        bytes += 5;
    }
    let mut data = vec![];
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        if let Some((tag, q, a, b)) = nodes[i].split {
            data.extend([tag, q]);
            stack.push(b);
            stack.push(a);
        } else {
            data.push(0);
            data.extend(nodes[i].color.to_le_bytes());
        }
    }
    Program {
        width: t.width as u16,
        height: t.height as u16,
        background: color,
        ops: vec![Op::Partition { data }],
    }
}
