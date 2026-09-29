use genome_core::{BUDGETS, Candidate, Objective, Search};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};
pub struct Job {
    pub generation: u64,
    pub objective: Objective,
    pub seeds: Vec<Vec<u8>>,
}
#[derive(Clone)]
pub struct Snapshot {
    pub generation: u64,
    pub pool: Vec<Arc<Candidate>>,
    pub evaluated: u64,
    pub improvements: u64,
    pub history: Vec<Arc<Candidate>>,
    pub done: bool,
}
struct Shared {
    job: Mutex<Option<Job>>,
    wake: Condvar,
    snapshot: Mutex<Option<Snapshot>>,
    generation: AtomicU64,
    paused: AtomicBool,
    power: AtomicBool,
    stop: AtomicBool,
    budget: AtomicUsize,
}
pub struct Worker {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Worker {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        let shared = Arc::new(Shared {
            job: Mutex::new(None),
            wake: Condvar::new(),
            snapshot: Mutex::new(None),
            generation: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            power: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            budget: AtomicUsize::new(256),
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("genome-search".into())
            .spawn(move || {
                loop {
                    let mut lock = s.job.lock().unwrap();
                    while lock.is_none() && !s.stop.load(Ordering::Relaxed) {
                        lock = s.wake.wait(lock).unwrap();
                    }
                    if s.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let job = lock.take().unwrap();
                    drop(lock);
                    let generation = job.generation;
                    let mut search = Search::new(job.objective, 0x47454e4f4d45);
                    let emit = |search: &Search, done| {
                        if s.generation.load(Ordering::Acquire) != generation {
                            return;
                        }
                        *s.snapshot.lock().unwrap() = Some(Snapshot {
                            generation,
                            pool: search.pool.clone(),
                            evaluated: search.evaluated,
                            improvements: search.improvements,
                            history: search.history.clone(),
                            done,
                        });
                        ctx.request_repaint();
                    };
                    let active = || {
                        !s.stop.load(Ordering::Relaxed)
                            && s.generation.load(Ordering::Acquire) == generation
                    };
                    for bytes in job.seeds {
                        if !active() {
                            break;
                        }
                        if let Ok(p) = genome_core::parse(&bytes) {
                            search.consider(p);
                        }
                    }
                    emit(&search, false);
                    let mut baselines = Vec::new();
                    let current = s.budget.load(Ordering::Relaxed);
                    baselines.push(current);
                    for b in BUDGETS {
                        for f in [55, 80, 100] {
                            baselines.push((b * f / 100).max(22));
                        }
                    }
                    for b in baselines {
                        if !active() {
                            break;
                        }
                        search.seed_grid(b);
                    }
                    if !active() {
                        continue;
                    }
                    search.seed_gradient(false);
                    search.seed_gradient(true);
                    if active() {
                        genome_core::solve::seed_new(&mut search, current);
                        search.seed_shapes();
                    }
                    emit(&search, false);
                    let mut last = Instant::now();
                    let mut seeded_budget = current;
                    for _ in 0..3000 {
                        if !active() {
                            break;
                        }
                        if s.paused.load(Ordering::Relaxed) {
                            let mut guard = s.job.lock().unwrap();
                            while s.paused.load(Ordering::Relaxed) && active() && guard.is_none() {
                                guard = s.wake.wait(guard).unwrap();
                            }
                            drop(guard);
                            if !active() {
                                break;
                            }
                        }
                        let requested = s.budget.load(Ordering::Relaxed);
                        if requested != seeded_budget {
                            genome_core::solve::seed_new(&mut search, requested);
                            seeded_budget = requested;
                        }
                        search.step(requested);
                        if last.elapsed() > Duration::from_millis(250) {
                            emit(&search, false);
                            last = Instant::now();
                        }
                        if s.power.load(Ordering::Relaxed) {
                            let guard = s.job.lock().unwrap();
                            drop(
                                s.wake
                                    .wait_timeout(guard, Duration::from_millis(12))
                                    .unwrap(),
                            );
                        }
                    }
                    if active() {
                        emit(&search, true);
                    }
                }
            })
            .expect("Cannot start search worker");
        Self {
            shared,
            thread: Some(thread),
        }
    }
    pub fn submit(&self, job: Job) {
        self.shared
            .generation
            .store(job.generation, Ordering::Release);
        self.shared.paused.store(false, Ordering::Relaxed);
        *self.shared.job.lock().unwrap() = Some(job);
        self.shared.wake.notify_one();
    }
    pub fn cancel(&self, generation: u64) {
        self.shared.generation.store(generation, Ordering::Release);
        *self.shared.job.lock().unwrap() = None;
        self.shared.wake.notify_one();
    }
    pub fn pause(&self, paused: bool) {
        let _guard = self.shared.job.lock().unwrap();
        self.shared.paused.store(paused, Ordering::Relaxed);
        self.shared.wake.notify_one();
    }
    pub fn power(&self, power: bool) {
        self.shared.power.store(power, Ordering::Relaxed);
        self.shared.wake.notify_one();
    }
    pub fn budget(&self, budget: usize) {
        self.shared.budget.store(budget, Ordering::Relaxed);
    }
    pub fn take(&self) -> Option<Snapshot> {
        self.shared.snapshot.lock().unwrap().take()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        {
            let _guard = self.shared.job.lock().unwrap();
            self.shared.stop.store(true, Ordering::Relaxed);
            self.shared.wake.notify_one();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generation_isolation_and_cancel() {
        let worker = Worker::new(eframe::egui::Context::default());
        for generation in 1..=3 {
            worker.submit(Job {
                generation,
                objective: Objective::new(
                    genome_core::RgbImage::new(16, 16, [generation as u8 * 60; 3]),
                    vec![],
                    4.,
                ),
                seeds: vec![],
            });
        }
        let start = Instant::now();
        let mut seen = false;
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(s) = worker.take()
                && s.generation == 3
            {
                seen = true;
                assert!(s.pool.iter().all(|c| c.image.width == 16));
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(seen);
        worker.cancel(4);
        std::thread::sleep(Duration::from_millis(30));
        let _ = worker.take();
        std::thread::sleep(Duration::from_millis(40));
        assert!(worker.take().is_none());
    }
}
