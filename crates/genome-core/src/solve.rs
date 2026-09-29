//! Finite inverse search and actual same-cap representation exchange.
use crate::{Candidate, Objective, Result, Search, advanced, encode, parse, partition};
use std::sync::Arc;
#[derive(Clone, Copy, Debug)]
pub struct Constraints {
    pub global: f64,
    pub region: f64,
    pub edge: f64,
}
impl Constraints {
    pub fn accepts(&self, c: &Candidate) -> bool {
        c.metrics.global <= self.global
            && c.metrics.region <= self.region
            && c.metrics.edge <= self.edge
    }
}
pub struct Solution {
    pub best: Option<Arc<Candidate>>,
    pub nearest: Arc<Candidate>,
    pub tested: Vec<usize>,
    pub pool: Vec<Arc<Candidate>>,
}
pub fn seed_new(s: &mut Search, budget: usize) {
    for fraction in [55, 80, 100] {
        s.consider(advanced::refit(&s.objective, budget * fraction / 100, 24));
    }
    s.consider(partition::fit(&s.objective, budget, false));
}
pub fn inverse(
    obj: Objective,
    limits: Constraints,
    max: usize,
    cancel: impl Fn() -> bool,
) -> Result<Solution> {
    if [limits.global, limits.region, limits.edge]
        .iter()
        .any(|v| !v.is_finite() || *v < 0.)
    {
        return Err("Constraints must be finite and nonnegative".into());
    }
    let mut s = Search::new(obj, 42);
    let mut feasible = vec![];
    let mut tested = vec![];
    for budget in crate::BUDGETS.into_iter().filter(|b| *b <= max) {
        if cancel() {
            return Err("Cancelled".into());
        }
        s.seed_grid(budget);
        seed_new(&mut s, budget);
        for _ in 0..48 {
            if cancel() {
                return Err("Cancelled".into());
            }
            s.step(budget);
        }
        tested.push(budget);
        for c in &s.pool {
            if c.bytes.len() <= max && limits.accepts(c) {
                feasible.push(c.clone());
            }
        }
    }
    let best = feasible.into_iter().min_by_key(|c| c.bytes.len());
    // Constraints are selected from actual candidates, never inferred from weighted E.
    let violation = |c: &Candidate| {
        (c.metrics.global - limits.global).max(0.)
            + (c.metrics.region - limits.region).max(0.)
            + (c.metrics.edge - limits.edge).max(0.)
    };
    let nearest = s
        .pool
        .iter()
        .filter(|c| c.bytes.len() <= max)
        .min_by(|a, b| violation(a).total_cmp(&violation(b)))
        .ok_or("No feasible byte budget")?
        .clone();
    Ok(Solution {
        best,
        nearest,
        tested,
        pool: s.pool,
    })
}
pub fn exchange(
    current: &Candidate,
    obj: Objective,
    cancel: impl Fn() -> bool,
) -> Result<Vec<Arc<Candidate>>> {
    let cap = current.bytes.len();
    let mut s = Search::new(obj, 91);
    s.consider(parse(&current.bytes)?);
    // Refit entire representations and freed budgets. Deletions are only seeds;
    // the displayed proposal always includes complete reallocation and rescoring.
    seed_new(&mut s, cap);
    let p = parse(&current.bytes)?;
    for i in 0..p.ops.len().min(32) {
        if cancel() {
            return Err("Cancelled".into());
        }
        let mut q = p.clone();
        q.ops.remove(i);
        s.consider(q);
    }
    for _ in 0..240 {
        if cancel() {
            return Err("Cancelled".into());
        }
        s.step(cap);
    }
    let mut candidates: Vec<_> = s
        .pool
        .into_iter()
        .filter(|c| c.bytes.len() <= cap && c.bytes != current.bytes)
        .collect();
    candidates.sort_by(|a, b| a.metrics.total.total_cmp(&b.metrics.total));
    candidates.truncate(3);
    for c in &candidates {
        assert_eq!(encode(&parse(&c.bytes)?)?, c.bytes);
    }
    Ok(candidates)
}
