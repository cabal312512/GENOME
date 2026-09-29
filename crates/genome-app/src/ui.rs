// Source lineage 5f5a4e1ceaed274dc5faeaff89479842.
mod render;
mod studio;
use crate::{
    locale::Language,
    worker::{Job, Worker},
};
use eframe::egui::{
    self, Align, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    Vec2,
};
use genome_core::{BUDGETS, Candidate, LedgerEntry, Objective, RgbImage};
use render::*;
use std::{
    ffi::OsString,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
enum AuxTask {
    Load(PathBuf),
    Analyze(Arc<Candidate>, Objective),
    Verify(Arc<Candidate>),
    FitRecipe(RgbImage, Vec<u8>, bool, usize, usize),
    Solve(Objective, genome_core::solve::Constraints, usize),
    Exchange(Arc<Candidate>, Objective),
    ExportRecipe(genome_core::recipe::Recipe, PathBuf, String),
    VerifyRecipe(genome_core::recipe::Recipe),
}
enum AuxResult {
    Loaded(PathBuf, crate::io::Imported),
    Ledger(u64, Vec<LedgerEntry>),
    Verified(u64, String),
    Error(String),
    Recipe(genome_core::recipe::Recipe, RgbImage),
    Solved(genome_core::solve::Solution),
    Exchanges(Vec<Arc<Candidate>>, Arc<Candidate>),
    Exported(usize),
    RecipeVerified(u64, String),
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    None,
    Rectangle,
    Brush,
    Erase,
}
#[derive(Clone, Copy, PartialEq)]
enum View {
    Split,
    Wipe,
    Heat,
}
pub struct Genome {
    mode: u8,
    studio: studio::Studio,
    constraints: genome_core::solve::Constraints,
    solution: Option<genome_core::solve::Solution>,
    exchanges: Vec<Arc<Candidate>>,
    exchange_before: Option<Arc<Candidate>>,
    trial: Option<Arc<Candidate>>,
    cancellation: Arc<std::sync::atomic::AtomicU64>,
    lang: Language,
    dark: bool,
    power: bool,
    settings: bool,
    sidebar: bool,
    structure: bool,
    licenses: bool,
    worker: Worker,
    generation: u64,
    paused: bool,
    done: bool,
    budget: usize,
    source: Option<RgbImage>,
    source_name: String,
    source_size: (u32, u32),
    original: Option<TextureHandle>,
    objective: Option<Objective>,
    pool: Vec<Arc<Candidate>>,
    current: Option<Arc<Candidate>>,
    pinned: Option<Arc<Candidate>>,
    reconstruction: Option<TextureHandle>,
    texture_id: u64,
    heat: Option<TextureHandle>,
    mask_texture: Option<TextureHandle>,
    evaluated: u64,
    improvements: u64,
    milestones: Vec<Arc<Candidate>>,
    before: Option<Arc<Candidate>>,
    tool: Tool,
    mask: Vec<u8>,
    mask_undo: Vec<Vec<u8>>,
    edit_undo: Vec<Arc<Candidate>>,
    strength: f64,
    brush: f32,
    drag_start: Option<Pos2>,
    view: View,
    wipe: f32,
    zoom: f32,
    pixels: bool,
    ledger: Vec<LedgerEntry>,
    ledger_id: u64,
    preview: Option<usize>,
    verified: Option<(u64, String)>,
    aux_tx: mpsc::SyncSender<(u64, AuxTask)>,
    aux_rx: mpsc::Receiver<(u64, AuxResult)>,
    busy: Option<&'static str>,
    pending: Option<crate::io::Imported>,
    background: [u8; 3],
    toast: Option<(String, Instant, bool)>,
}
impl Genome {
    pub fn new(cc: &eframe::CreationContext<'_>, args: &[OsString]) -> Self {
        fonts(&cc.egui_ctx);
        let saved = preferences()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let mut lang = Language::En;
        let mut dark = false;
        for line in saved.lines().take(8) {
            if let Some(v) = line.strip_prefix("language=") {
                lang = Language::parse(v);
            }
            if line == "dark=1" {
                dark = true;
            }
        }
        for (i, arg) in args.iter().enumerate() {
            if arg == "--dark" {
                dark = true;
            }
            if arg == "--lang"
                && let Some(v) = args.get(i + 1)
            {
                lang = Language::parse(&v.to_string_lossy());
            }
        }
        style(&cc.egui_ctx, dark);
        if let Ok(scale) = std::env::var("GENOME_UI_SCALE")
            && let Ok(scale) = scale.parse::<f32>()
        {
            cc.egui_ctx.set_zoom_factor(scale.clamp(0.75, 2.));
        }
        let (tx, rx) = mpsc::sync_channel::<(u64, AuxTask)>(1);
        let (result_tx, result_rx) = mpsc::channel();
        let ctx = cc.egui_ctx.clone();
        let cancellation = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let token = cancellation.clone();
        std::thread::Builder::new()
            .name("genome-io".into())
            .spawn(move || {
                while let Ok((generation, job)) = rx.recv() {
                    let cancelled =
                        || token.load(std::sync::atomic::Ordering::Relaxed) != generation;
                    let result = match job {
                        AuxTask::Load(path) => {
                            crate::io::load(&path, 256).map(|image| AuxResult::Loaded(path, image))
                        }
                        AuxTask::Analyze(c, obj) => genome_core::ablate(&c, &obj)
                            .map(|ledger| AuxResult::Ledger(c.id, ledger)),
                        AuxTask::Verify(c) => crate::io::verify(&c.bytes)
                            .map(|message| AuxResult::Verified(c.id, message)),
                        AuxTask::FitRecipe(image, mask, cells, grid, colors) => {
                            let reference = if cells {
                                image
                            } else {
                                genome_core::recipe::crop(&image, &mask)
                            };
                            let result = if cells {
                                genome_core::recipe::fit_cells(&reference, &mask, grid, colors)
                            } else {
                                genome_core::recipe::fit_waves(&reference, 32)
                            };
                            result.map(|r| AuxResult::Recipe(r, reference))
                        }
                        AuxTask::Solve(obj, limits, max) => {
                            genome_core::solve::inverse(obj, limits, max, cancelled)
                                .map(AuxResult::Solved)
                        }
                        AuxTask::Exchange(c, obj) => {
                            genome_core::solve::exchange(&c, obj, cancelled)
                                .map(|v| AuxResult::Exchanges(v, c))
                        }
                        AuxTask::ExportRecipe(r, path, kind) => {
                            crate::work::export(&r, &path, &kind).map(AuxResult::Exported)
                        }
                        AuxTask::VerifyRecipe(r) => crate::work::verify(&r).map(|s| {
                            AuxResult::RecipeVerified(
                                genome_core::fingerprint(&r.encode().unwrap()),
                                s,
                            )
                        }),
                    }
                    .unwrap_or_else(AuxResult::Error);
                    if result_tx.send((generation, result)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            })
            .expect("Cannot start IO worker");
        let mut app = Self {
            mode: 0,
            studio: studio::Studio::default(),
            constraints: genome_core::solve::Constraints {
                global: 1.,
                region: 0.5,
                edge: 1.5,
            },
            solution: None,
            exchanges: vec![],
            exchange_before: None,
            trial: None,
            cancellation,
            lang,
            dark,
            power: false,
            settings: false,
            sidebar: false,
            structure: false,
            licenses: false,
            worker: Worker::new(cc.egui_ctx.clone()),
            generation: 0,
            paused: false,
            done: true,
            budget: 256,
            source: None,
            source_name: String::new(),
            source_size: (0, 0),
            original: None,
            objective: None,
            pool: vec![],
            current: None,
            pinned: None,
            reconstruction: None,
            texture_id: 0,
            heat: None,
            mask_texture: None,
            evaluated: 0,
            improvements: 0,
            milestones: vec![],
            before: None,
            tool: Tool::None,
            mask: vec![],
            mask_undo: vec![],
            edit_undo: vec![],
            strength: 4.,
            brush: 10.,
            drag_start: None,
            view: View::Split,
            wipe: 0.5,
            zoom: 1.,
            pixels: false,
            ledger: vec![],
            ledger_id: 0,
            preview: None,
            verified: None,
            aux_tx: tx,
            aux_rx: result_rx,
            busy: None,
            pending: None,
            background: [255; 3],
            toast: None,
        };
        if args.iter().any(|a| a == "--demo") {
            app.demo(&cc.egui_ctx);
        } else if let Some(path) = args
            .first()
            .filter(|a| !a.to_string_lossy().starts_with("--"))
        {
            app.open_path(PathBuf::from(path), &cc.egui_ctx);
        }
        app
    }
    fn t(&self, key: &str) -> &'static str {
        self.lang.text(key)
    }
    fn accent(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(92, 197, 175)
        } else {
            Color32::from_rgb(24, 118, 101)
        }
    }
    fn muted(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(135, 145, 153)
        } else {
            Color32::from_rgb(126, 132, 132)
        }
    }
    fn notify(&mut self, message: String, error: bool) {
        self.toast = Some((message, Instant::now(), error));
    }
    fn persist(&mut self) {
        if let Some(path) = preferences()
            && let Err(e) = std::fs::write(
                path,
                format!("language={}\ndark={}\n", self.lang.code(), self.dark as u8),
            )
        {
            self.notify(e.to_string(), true);
        }
    }
    fn aux(&mut self, task: AuxTask, status: &'static str) {
        if self.busy.is_some() {
            return;
        }
        self.cancellation
            .store(self.generation, std::sync::atomic::Ordering::Relaxed);
        match self.aux_tx.try_send((self.generation, task)) {
            Ok(()) => self.busy = Some(status),
            Err(e) => self.notify(e.to_string(), true),
        }
    }
    fn clear_result(&mut self) {
        self.trial = None;
        self.solution = None;
        self.exchanges.clear();
        self.exchange_before = None;
        self.pool.clear();
        self.current = None;
        self.pinned = None;
        self.reconstruction = None;
        self.heat = None;
        self.texture_id = 0;
        self.ledger.clear();
        self.preview = None;
        self.verified = None;
        self.milestones.clear();
        self.edit_undo.clear();
    }
    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Image / DNA",
                &["png", "jpg", "jpeg", "webp", "bmp", "gif", "dna", "grecipe"],
            )
            .pick_file()
        {
            self.open_path(path, ctx);
        }
    }
    fn open_path(&mut self, path: PathBuf, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("grecipe"))
        {
            match crate::work::read(&path) {
                Ok(recipe) => {
                    self.mode = 1;
                    self.paused = true;
                    self.worker.pause(true);
                    self.studio = studio::Studio::default();
                    if let genome_core::recipe::Kind::Cells { w, h, palette, .. } = &recipe.kind {
                        self.studio.cells = true;
                        self.studio.grid = (*w).max(*h) as usize;
                        self.studio.colors = palette.len();
                    }
                    self.studio.recipe = Some(recipe);
                    self.studio.refresh(ctx);
                }
                Err(e) => self.notify(e, true),
            }
            return;
        }
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dna"))
        {
            match crate::io::read_dna(&path).and_then(|bytes| {
                let image = genome_core::decode(&bytes)?;
                let obj = Objective::new(image, vec![], 0.);
                Candidate::from_bytes(bytes, &obj)
            }) {
                Ok(c) => {
                    self.generation += 1;
                    self.worker.cancel(self.generation);
                    self.clear_result();
                    self.source = None;
                    self.original = None;
                    self.objective = None;
                    self.mask.clear();
                    self.mask_texture = None;
                    self.before = None;
                    self.tool = Tool::None;
                    self.source_name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into();
                    self.budget = BUDGETS
                        .into_iter()
                        .find(|b| *b >= c.bytes.len())
                        .unwrap_or(16384);
                    self.pool.push(Arc::new(c));
                    self.done = true;
                    self.select(ctx);
                }
                Err(e) => self.notify(e, true),
            }
        } else {
            self.generation += 1;
            self.worker.cancel(self.generation);
            self.done = true;
            self.paused = true;
            self.aux(AuxTask::Load(path), "loading");
        }
    }
    fn accept_source(&mut self, image: RgbImage, ctx: &egui::Context) {
        self.clear_result();
        self.mask = vec![0; image.pixels.len()];
        self.mask_undo.clear();
        self.mask_texture = None;
        self.before = None;
        self.tool = Tool::None;
        self.zoom = 1.;
        self.original = Some(texture(ctx, "original", &image));
        self.source = Some(image);
        self.restart(false);
    }
    fn restart(&mut self, preserve: bool) {
        self.trial = None;
        let Some(source) = self.source.clone() else {
            return;
        };
        let seeds = if preserve {
            self.pool.iter().map(|c| c.bytes.clone()).collect()
        } else {
            vec![]
        };
        self.generation += 1;
        self.paused = false;
        self.done = false;
        self.pinned = None;
        self.preview = None;
        self.ledger.clear();
        self.ledger_id = 0;
        self.verified = None;
        self.pool.clear();
        self.milestones.clear();
        let obj = Objective::new(source, self.mask.clone(), self.strength);
        self.current = self
            .current
            .as_ref()
            .and_then(|c| Candidate::from_bytes(c.bytes.clone(), &obj).ok())
            .map(Arc::new);
        self.objective = Some(obj.clone());
        self.worker.budget(self.budget);
        self.worker.submit(Job {
            generation: self.generation,
            objective: obj,
            seeds,
        });
    }
    fn toggle_pause(&mut self) {
        if self.source.is_none() {
            return;
        }
        if self.done {
            self.restart(true);
            return;
        }
        self.paused = !self.paused;
        self.worker.pause(self.paused);
    }
    fn select(&mut self, ctx: &egui::Context) {
        let selected = self
            .pinned
            .clone()
            .filter(|c| c.bytes.len() <= self.budget)
            .or_else(|| {
                self.pool
                    .iter()
                    .filter(|c| c.bytes.len() <= self.budget)
                    .min_by(|a, b| a.metrics.total.total_cmp(&b.metrics.total))
                    .cloned()
            });
        if let Some(c) = &selected
            && self.current.as_ref().is_none_or(|o| o.id != c.id)
        {
            if self.pinned.is_none() {
                self.milestones.push(c.clone());
                if self.milestones.len() > 12 {
                    self.milestones.remove(0);
                }
            }
            self.preview = None;
        }
        self.current = selected;
        self.update_texture(ctx);
    }
    fn update_texture(&mut self, ctx: &egui::Context) {
        let c = self.trial.clone().or_else(|| {
            self.preview
                .and_then(|i| self.ledger.get(i))
                .map(|e| e.without.clone())
                .or_else(|| self.current.clone())
        });
        if let Some(c) = c
            && c.id != self.texture_id
        {
            self.reconstruction = Some(texture(ctx, "reconstruction", &c.image));
            self.texture_id = c.id;
            if let Some(src) = &self.source {
                let mut h = src.clone();
                for ((dst, a), b) in h.pixels.iter_mut().zip(&src.pixels).zip(&c.image.pixels) {
                    let e = (0..3)
                        .map(|j| (a[j] as i16 - b[j] as i16).unsigned_abs() as u32)
                        .sum::<u32>()
                        / 3;
                    *dst = [
                        (18 + e / 3).min(103) as u8,
                        (30 + e * 2).min(235) as u8,
                        (35 + e).min(201) as u8,
                    ];
                }
                if self.trial.is_some()
                    && let Some(before) = &self.current
                {
                    for (i, dst) in h.pixels.iter_mut().enumerate() {
                        let error = |pixel: [u8; 3]| {
                            (0..3)
                                .map(|j| (pixel[j] as i32 - src.pixels[i][j] as i32).abs())
                                .sum::<i32>()
                        };
                        let change = error(before.image.pixels[i]) - error(c.image.pixels[i]);
                        let magnitude = (change.abs() * 2).min(210) as u8;
                        *dst = if change >= 0 {
                            [28, 40 + magnitude, 45 + magnitude / 2]
                        } else {
                            [40 + magnitude, 28, 55 + magnitude / 3]
                        };
                    }
                }
                self.heat = Some(texture(ctx, "heat", &h));
            }
        }
    }
    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(s) = self.worker.take()
            && s.generation == self.generation
        {
            self.pool = s.pool;
            self.evaluated = s.evaluated;
            self.improvements = s.improvements;
            self.done = s.done;
            let _ = s.history;
            self.select(ctx);
        }
        while let Ok((generation, result)) = self.aux_rx.try_recv() {
            self.busy = None;
            if generation != self.generation {
                continue;
            }
            match result {
                AuxResult::Loaded(path, image) => {
                    self.source_name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into();
                    self.source_size = image.source_size;
                    if image.transparent {
                        self.pending = Some(image);
                    } else {
                        self.accept_source(image.composite([255; 3]), ctx);
                    }
                }
                AuxResult::Ledger(id, ledger) => {
                    self.ledger_id = id;
                    self.ledger = ledger;
                }
                AuxResult::Verified(id, message) => self.verified = Some((id, message)),
                AuxResult::Error(e) => self.notify(e, true),
                AuxResult::Recipe(recipe, reference) => {
                    let grid = self.studio.grid;
                    let colors = self.studio.colors;
                    self.studio = studio::Studio::default();
                    self.studio.grid = grid;
                    self.studio.colors = colors;
                    self.studio.cells =
                        matches!(recipe.kind, genome_core::recipe::Kind::Cells { .. });
                    self.studio.reference = Some(reference);
                    self.studio.recipe = Some(recipe);
                    self.studio.refresh(ctx);
                    self.mode = 1;
                }
                AuxResult::Solved(solution) => self.solution = Some(solution),
                AuxResult::Exchanges(candidates, before) => {
                    self.exchanges = candidates;
                    self.exchange_before = Some(before);
                    self.mode = 2;
                }
                AuxResult::Exported(bytes) => {
                    self.notify(format!("{} · {} B", self.t("saved"), bytes), false)
                }
                AuxResult::RecipeVerified(id, text) => self.studio.verified = Some((id, text)),
            }
        }
    }
    fn save(&mut self, kind: &str) {
        let Some(c) = self.current.clone() else {
            return;
        };
        let ext = if kind == "dna" { "dna" } else { "png" };
        let stem = std::path::Path::new(&self.source_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!(
                "{stem}-{}.{}",
                if kind == "ladder" {
                    "budgets".into()
                } else {
                    format!("{}B", c.bytes.len())
                },
                ext
            ))
            .save_file()
        {
            let result = match kind {
                "dna" => crate::io::save_bytes(&path, &c.bytes),
                "ladder" => crate::io::ladder(&path, &crate::cli::solved(&self.pool)),
                _ => crate::io::save_png(&path, &c.image, 1),
            };
            match result {
                Ok(()) => self.notify(self.t("saved").into(), false),
                Err(e) => self.notify(e, true),
            }
        }
    }
    fn mask_changed(&mut self, ctx: &egui::Context) {
        self.solution = None;
        self.exchanges.clear();
        self.exchange_before = None;
        if self.before.is_none() {
            self.before = self.current.clone();
        }
        self.refresh_mask(ctx);
        self.restart(true);
    }
    fn refresh_mask(&mut self, ctx: &egui::Context) {
        if let Some(src) = &self.source {
            let pixels: Vec<Color32> = self
                .mask
                .iter()
                .map(|v| {
                    Color32::from_rgba_unmultiplied(35, 171, 145, (*v as u16 * 85 / 255) as u8)
                })
                .collect();
            self.mask_texture = Some(ctx.load_texture(
                "region-mask",
                egui::ColorImage::new([src.width, src.height], pixels),
                egui::TextureOptions::NEAREST,
            ));
        }
    }
    fn undo(&mut self, ctx: &egui::Context) {
        if self.tool != Tool::None {
            if let Some(mask) = self.mask_undo.pop() {
                self.mask = mask;
                self.mask_changed(ctx);
            }
        } else if let Some(c) = self.edit_undo.pop() {
            self.pinned = Some(c);
            self.preview = None;
            self.select(ctx);
        }
    }
    fn demo(&mut self, ctx: &egui::Context) {
        let mut image = RgbImage::new(256, 256, [223, 236, 229]);
        for y in 0..256 {
            for x in 0..256 {
                let c = if (x as i32 - 178).pow(2) + (y as i32 - 72).pow(2) < 30 * 30 {
                    [40, 147, 125]
                } else if y > 210usize.saturating_sub(x / 5) {
                    [44, 72, 73]
                } else if y as i32 > 150 + (x as i32 - 187).abs() / 2 {
                    [60, 85, 78]
                } else if y as i32 > 80 + (x as i32 - 92).abs() * 3 / 4 {
                    [116, 132, 116]
                } else {
                    [
                        (236 - y / 18) as u8,
                        (244 - y / 22) as u8,
                        (239 - y / 30) as u8,
                    ]
                };
                image.pixels[y * 256 + x] = c;
            }
        }
        self.source_name = "Study 01".into();
        self.source_size = (256, 256);
        self.accept_source(image, ctx);
    }
}
impl eframe::App for Genome {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(self.surface()).to_array()
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.cancellation
            .store(self.generation, std::sync::atomic::Ordering::Relaxed);
        self.poll(ctx);
        if !ctx.wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::O)) {
                self.open_dialog(ctx);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S)) {
                if self.mode == 1 {
                    self.studio_export("recipe");
                } else {
                    self.save("dna");
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                if self.mode == 1 {
                    self.studio.playing = !self.studio.playing;
                } else {
                    self.toggle_pause();
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z)) {
                if self.mode == 1 {
                    self.studio.undo(ctx);
                } else {
                    self.undo(ctx);
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.tool = Tool::None;
                self.preview = None;
                self.settings = false;
                self.trial = None;
                self.texture_id = 0;
                self.update_texture(ctx);
            }
        }
        let paths = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        });
        if let Some(path) = paths.first() {
            self.open_path(path.clone(), ctx);
        }
        self.toolbar(ctx);
        if self.mode == 1 {
            self.studio_ui(ctx);
        } else {
            self.footer(ctx);
            if self.sidebar || self.mode == 2 {
                egui::SidePanel::right("ledger")
                    .exact_width(247.)
                    .resizable(false)
                    .frame(
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(17, 8))
                            .fill(self.surface()),
                    )
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            if self.mode == 2 {
                                self.lab_panel(ui, ctx)
                            } else {
                                self.panel(ui, ctx)
                            }
                        });
                    });
            }
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(24, 18))
                        .fill(if self.dark {
                            Color32::from_rgb(21, 25, 28)
                        } else {
                            Color32::from_rgb(240, 244, 243)
                        }),
                )
                .show(ctx, |ui| self.canvas(ui, ctx));
        }
        self.dialogs(ctx);
        if let Some((message, time, error)) = &self.toast
            && time.elapsed() < Duration::from_secs(if *error { 14 } else { 3 })
        {
            egui::Area::new(egui::Id::new("toast"))
                .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0., -123.))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_max_width(520.);
                            ui.label(RichText::new(message).size(12.).color(if *error {
                                Color32::from_rgb(186, 82, 62)
                            } else {
                                ui.visuals().text_color()
                            }));
                        });
                });
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let r = ctx.content_rect().shrink(10.);
            let p = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop"),
            ));
            p.rect_filled(r, 8, Color32::from_black_alpha(100));
            p.rect_stroke(
                r,
                8,
                Stroke::new(2.0_f32, self.accent()),
                StrokeKind::Inside,
            );
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                self.t("drop"),
                FontId::proportional(22.),
                Color32::WHITE,
            );
        }
    }
}
fn preferences() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.join("genome.genome-settings"))
}
fn texture(ctx: &egui::Context, name: &str, image: &RgbImage) -> TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgb([image.width, image.height], &image.bytes()),
        if name == "original" {
            egui::TextureOptions::LINEAR
        } else {
            egui::TextureOptions::NEAREST
        },
    )
}
fn fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    defs.font_data.insert(
        "ui-cjk".into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../assets/ui-cjk.otf"
        ))),
    );
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
        .join("Fonts");
    for (name, file) in [
        ("system", "segoeui.ttf"),
        ("cjk", "msyh.ttc"),
        ("hangul", "malgun.ttf"),
    ] {
        if let Ok(bytes) = std::fs::read(root.join(file)) {
            defs.font_data
                .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            let family = defs
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap();
            if name == "system" {
                family.insert(0, name.into());
            } else {
                family.push(name.into());
            }
            defs.families
                .get_mut(&egui::FontFamily::Monospace)
                .unwrap()
                .push(name.into());
        }
    }
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        defs.families
            .get_mut(&family)
            .unwrap()
            .push("ui-cjk".into());
    }
    ctx.set_fonts(defs);
}
pub fn icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../../../assets/icon-64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}
