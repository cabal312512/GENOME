use super::*;
use genome_core::recipe::{Kind, Recipe};
pub(super) struct Studio {
    pub recipe: Option<Recipe>,
    pub reference: Option<RgbImage>,
    pub texture: Option<TextureHandle>,
    pub original: Option<TextureHandle>,
    pub cells: bool,
    pub grid: usize,
    pub colors: usize,
    pub playing: bool,
    pub tiled: bool,
    pub time: u16,
    pub paint: u8,
    pub color: usize,
    pub undo: Vec<Recipe>,
    pub verified: Option<(u64, String)>,
    pending_edit: Option<Recipe>,
    clock: Instant,
    last_render: Instant,
    pub error: Option<f64>,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            recipe: None,
            reference: None,
            texture: None,
            original: None,
            cells: false,
            grid: 32,
            colors: 8,
            playing: false,
            tiled: false,
            time: 0,
            paint: 0,
            color: 0,
            undo: vec![],
            verified: None,
            pending_edit: None,
            clock: Instant::now(),
            last_render: Instant::now(),
            error: None,
        }
    }
}
impl Studio {
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if let Some(r) = &self.recipe {
            if let Ok(img) = r.render(128, 128, self.time) {
                self.texture = Some(texture(ctx, "recipe-preview", &img));
            }
            if let Some(reference) = &self.reference {
                self.original = Some(texture(ctx, "recipe-input", reference));
                if let Ok(img) = r.render(reference.width, reference.height, 0) {
                    self.error = Some(
                        Objective::new(reference.clone(), vec![], 0.)
                            .score(&img)
                            .global,
                    );
                }
            }
        }
        self.last_render = Instant::now();
    }
    pub fn undo(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.undo.pop() {
            self.recipe = Some(r);
            self.pending_edit = None;
            self.verified = None;
            self.refresh(ctx);
        }
    }
}
impl Genome {
    pub(super) fn studio_export(&mut self, kind: &str) {
        let Some(r) = self.studio.recipe.clone() else {
            return;
        };
        if self.busy.is_some() {
            return;
        }
        let ext = match kind {
            "recipe" => "grecipe",
            "palette" => "txt",
            "atlas" | "png" => "png",
            other => other,
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(format!(
                "genome-{}.{}",
                if kind == "atlas" { "16-frames" } else { kind },
                ext
            ))
            .save_file()
        {
            self.aux(AuxTask::ExportRecipe(r, path, kind.into()), "exporting");
        }
    }
    fn fit_recipe(&mut self) {
        if let Some(image) = self.source.clone() {
            self.paused = true;
            self.worker.pause(true);
            self.aux(
                AuxTask::FitRecipe(
                    image,
                    self.mask.clone(),
                    self.studio.cells,
                    self.studio.grid,
                    self.studio.colors,
                ),
                "fitting",
            );
        }
    }
    pub(super) fn studio_ui(&mut self, ctx: &egui::Context) {
        let before = self.studio.recipe.clone();
        let mut changed = false;
        let mut refit = false;
        let mut undo = false;
        let mut verify = false;
        let mut export = None;
        let lang = self.lang;
        let t = |key| lang.text(key);
        egui::SidePanel::right("studio-controls")
            .exact_width(238.)
            .resizable(false)
            .frame(egui::Frame::new().fill(self.surface()).inner_margin(18))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.studio.cells, false, t("pattern"));
                        ui.selectable_value(&mut self.studio.cells, true, t("pixel_art"));
                    });
                    if self.studio.cells {
                        ui.horizontal(|ui| {
                            ui.label(t("grid_size"));
                            for n in [16, 32, 64] {
                                ui.selectable_value(&mut self.studio.grid, n, n.to_string());
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(t("colors"));
                            for n in [4, 8, 16] {
                                ui.selectable_value(&mut self.studio.colors, n, n.to_string());
                            }
                        });
                    }
                    if ui
                        .add_enabled(
                            self.source.is_some() && self.busy.is_none(),
                            egui::Button::new(t("extract")),
                        )
                        .clicked()
                    {
                        refit = true;
                    }
                    if self.source.is_none() && self.studio.recipe.is_none() {
                        ui.label(RichText::new(t("open_first")).small().weak());
                    }
                    ui.add_space(12.);
                    if let Some(r) = &mut self.studio.recipe {
                        let actual = r.encode().map(|b| b.len()).unwrap_or(0);
                        ui.label(RichText::new(format!("{actual} B")).monospace().size(24.));
                        ui.label(RichText::new(t("recipe_payload")).small().weak());
                        if let Some(e) = self.studio.error {
                            ui.label(
                                RichText::new(format!("{}  {:.3}", t("error"), e))
                                    .small()
                                    .weak(),
                            );
                            if e > 2.5 {
                                ui.label(RichText::new(t("loose_fit")).small());
                            }
                        }
                        ui.add_space(10.);
                        ui.separator();
                        ui.add_space(8.);
                        match &mut r.kind {
                            Kind::Waves { mean, terms } => {
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}",
                                        terms.len(),
                                        t("frequencies")
                                    ))
                                    .small()
                                    .weak(),
                                );
                                ui.horizontal(|ui| {
                                    ui.label(t("base_color"));
                                    changed |= ui.color_edit_button_srgb(mean).changed();
                                });
                                changed |= slider(ui, &mut r.gain, 0..=768, t("contrast"));
                                changed |= slider(ui, &mut r.density, 1..=12, t("density"));
                                ui.collapsing(t("coordinates"), |ui| {
                                    changed |= slider(ui, &mut r.shear, -8..=8, t("direction"));
                                    changed |= slider(ui, &mut r.warp, 0..=128, t("bend"));
                                    if ui.button(t("variant")).clicked() {
                                        r.seed = r.seed.wrapping_add(1);
                                        r.phase = 384;
                                        changed = true;
                                    }
                                    if ui.button(t("reset_structure")).clicked() {
                                        r.density = 1;
                                        r.shear = 0;
                                        r.warp = 0;
                                        r.gain = 256;
                                        r.phase = 0;
                                        changed = true;
                                    }
                                });
                            }
                            Kind::Cells { palette, w, h, .. } => {
                                ui.label(
                                    RichText::new(format!(
                                        "{w} × {h} · {} {}",
                                        palette.len(),
                                        t("colors")
                                    ))
                                    .small()
                                    .weak(),
                                );
                                egui::Grid::new("recipe-palette")
                                    .num_columns(4)
                                    .spacing(Vec2::new(12., 6.))
                                    .show(ui, |ui| {
                                        for (i, color) in palette.iter_mut().enumerate() {
                                            ui.vertical(|ui| {
                                                changed |=
                                                    ui.color_edit_button_srgb(color).changed();
                                                if ui
                                                    .selectable_label(
                                                        self.studio.color == i,
                                                        format!("{}", i + 1),
                                                    )
                                                    .clicked()
                                                {
                                                    self.studio.color = i;
                                                }
                                            });
                                            if (i + 1) % 4 == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                                ui.horizontal_wrapped(|ui| {
                                    for (mode, key) in
                                        [(0, "view"), (1, "paint"), (2, "lock_cells"), (3, "erase")]
                                    {
                                        if ui
                                            .selectable_label(self.studio.paint == mode, t(key))
                                            .clicked()
                                        {
                                            self.studio.paint = mode;
                                            self.studio.tiled = false;
                                            self.studio.playing = false;
                                        }
                                    }
                                });
                                if ui.button(t("cleanup")).clicked() {
                                    r.cleanup();
                                    changed = true;
                                }
                                if ui
                                    .button(t("merge_color"))
                                    .on_hover_text(t("merge_note"))
                                    .clicked()
                                {
                                    let k = self.studio.color;
                                    let to = if k == 0 { 1 } else { 0 };
                                    if r.merge_color(k, to).is_ok() {
                                        self.studio.color = 0;
                                        changed = true;
                                    }
                                }
                                changed |= slider(ui, &mut r.shade, 0..=64, t("texture_inside"));
                            }
                        }
                        ui.add_space(10.);
                        ui.separator();
                        ui.add_space(8.);
                        ui.checkbox(&mut self.studio.tiled, t("tile_view"));
                        ui.horizontal(|ui| {
                            if ui
                                .button(t(if self.studio.playing {
                                    "pause"
                                } else {
                                    "play_loop"
                                }))
                                .clicked()
                            {
                                self.studio.playing = !self.studio.playing;
                                self.studio.clock = Instant::now();
                            }
                            if ui.button(t("undo")).clicked() {
                                undo = true;
                            }
                        });
                        ui.collapsing(t("loop_settings"), |ui| {
                            changed |= slider(ui, &mut r.motion, -4..=4, t("motion"));
                            ui.horizontal(|ui| {
                                ui.label(t("period"));
                                changed |= ui
                                    .add(
                                        egui::DragValue::new(&mut r.period_ms)
                                            .range(250..=30000)
                                            .suffix(" ms"),
                                    )
                                    .changed();
                            });
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.studio.time, 0..=1024)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                self.studio.playing = false;
                                changed = true;
                            }
                        });
                        ui.add_space(10.);
                        if ui
                            .add_enabled(self.busy.is_none(), egui::Button::new(t("verify_recipe")))
                            .clicked()
                        {
                            verify = true;
                        }
                        let id = r
                            .encode()
                            .map(|b| genome_core::fingerprint(&b))
                            .unwrap_or(0);
                        if let Some((verified, text)) = &self.studio.verified
                            && *verified == id
                        {
                            ui.label(
                                RichText::new(t("verified")).color(Color32::from_rgb(24, 145, 116)),
                            )
                            .on_hover_text(text);
                        }
                        if let Ok(info) = crate::work::html(r) {
                            ui.collapsing(t("export_cost"), |ui| {
                                ui.label(format!("{}: {} B", t("recipe_payload"), info.payload));
                                ui.label(format!("{}: {} B", t("resources"), info.resources));
                                ui.label(format!("{}: {} B", t("runtime"), info.runtime));
                                ui.label(format!("HTML: {} B", info.text.len()));
                            });
                        }
                        ui.menu_button(t("export"), |ui| {
                            for (kind, key) in [
                                ("recipe", "save_recipe"),
                                ("png", "tile_png"),
                                ("html", "player"),
                                ("atlas", "atlas"),
                                ("svg", "svg"),
                                ("palette", "palette_file"),
                            ] {
                                if ui
                                    .add_enabled(can_export(r, kind), egui::Button::new(t(key)))
                                    .clicked()
                                {
                                    export = Some(kind);
                                    ui.close();
                                }
                            }
                        });
                    }
                    if let Some(busy) = self.busy {
                        ui.label(RichText::new(t(busy)).small().weak());
                    }
                });
            });
        if self.studio.playing && self.studio.last_render.elapsed() > Duration::from_millis(90) {
            if let Some(r) = &self.studio.recipe {
                let step =
                    (self.studio.clock.elapsed().as_millis() * 1024 / r.period_ms as u128) as u16;
                self.studio.time = (self.studio.time + step) % 1024;
                self.studio.clock = Instant::now();
            }
            if let Some(r) = &self.studio.recipe
                && let Ok(img) = r.render(128, 128, self.studio.time)
            {
                self.studio.texture = Some(texture(ctx, "recipe-preview", &img));
            }
            self.studio.last_render = Instant::now();
        }
        if self.studio.playing {
            ctx.request_repaint_after(Duration::from_millis(90));
        }
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(if self.dark {
                        Color32::from_rgb(21, 25, 28)
                    } else {
                        Color32::from_rgb(240, 244, 243)
                    })
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                let heading = if self.studio.recipe.is_some() {
                    t("recipe")
                } else if self.source.is_some() {
                    t("create")
                } else {
                    t("open_first")
                };
                ui.label(RichText::new(heading).small().weak());
                ui.add_space(14.);
                let area = ui.available_rect_before_wrap();
                if let Some(texture) = &self.studio.texture {
                    let paired = self.studio.original.is_some() && !self.studio.tiled;
                    let side = area
                        .height()
                        .min(if paired {
                            area.width() / 2. - 10.
                        } else {
                            area.width()
                        })
                        .max(1.);
                    let aspect = self
                        .studio
                        .recipe
                        .as_ref()
                        .map(|r| Vec2::new(r.width as f32, r.height as f32))
                        .unwrap_or(Vec2::splat(1.));
                    let size = aspect / aspect.x.max(aspect.y) * side;
                    let rect = Rect::from_center_size(
                        area.center() + Vec2::new(if paired { side / 2. + 10. } else { 0. }, 0.),
                        size,
                    );
                    if paired && let Some(original) = &self.studio.original {
                        let r = rect.translate(Vec2::new(-side - 20., 0.));
                        ui.painter().image(
                            original.id(),
                            r,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    let tiles = if self.studio.tiled { 3 } else { 1 };
                    for y in 0..tiles {
                        for x in 0..tiles {
                            let r = Rect::from_min_size(
                                rect.min + Vec2::new(x as f32, y as f32) * size / tiles as f32,
                                size / tiles as f32,
                            );
                            ui.painter().image(
                                texture.id(),
                                r,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                                Color32::WHITE,
                            );
                        }
                    }
                    if self.studio.paint != 0 && !self.studio.tiled {
                        let response =
                            ui.interact(rect, ui.id().with("pixel-paint"), Sense::click_and_drag());
                        if (response.clicked() || response.dragged())
                            && let Some(pos) = response.interact_pointer_pos()
                            && let Some(Recipe {
                                kind:
                                    Kind::Cells {
                                        w,
                                        h,
                                        indices,
                                        locked,
                                        palette,
                                    },
                                ..
                            }) = &mut self.studio.recipe
                        {
                            let x = ((pos.x - rect.left()) / rect.width() * *w as f32)
                                .floor()
                                .clamp(0., *w as f32 - 1.)
                                as usize;
                            let y = ((pos.y - rect.top()) / rect.height() * *h as f32)
                                .floor()
                                .clamp(0., *h as f32 - 1.)
                                as usize;
                            let i = y * *w as usize + x;
                            match self.studio.paint {
                                1 if !locked[i] => {
                                    indices[i] = self.studio.color.min(palette.len() - 1) as u8
                                }
                                2 => locked[i] = true,
                                3 => locked[i] = false,
                                _ => {}
                            }
                            changed = true;
                        }
                        if let Some(Recipe {
                            kind: Kind::Cells { w, h, locked, .. },
                            ..
                        }) = &self.studio.recipe
                        {
                            for (i, locked) in locked.iter().enumerate() {
                                if *locked {
                                    let r = Rect::from_min_size(
                                        rect.min
                                            + Vec2::new(
                                                (i % *w as usize) as f32 / *w as f32,
                                                (i / *w as usize) as f32 / *h as f32,
                                            ) * size,
                                        Vec2::new(
                                            rect.width() / *w as f32,
                                            rect.height() / *h as f32,
                                        ),
                                    );
                                    ui.painter().rect_stroke(
                                        r,
                                        0,
                                        Stroke::new(1_f32, self.accent()),
                                        StrokeKind::Inside,
                                    );
                                }
                            }
                        }
                    }
                } else if let Some(original) = &self.original {
                    let side = area.width().min(area.height());
                    let r = Rect::from_center_size(area.center(), Vec2::splat(side));
                    ui.painter().image(
                        original.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                        Color32::WHITE,
                    );
                }
            });
        if changed {
            if self.studio.pending_edit.is_none() && before != self.studio.recipe {
                self.studio.pending_edit = before;
            }
            self.studio.verified = None;
            self.studio.refresh(ctx);
        }
        if !ctx.input(|i| i.pointer.primary_down())
            && let Some(r) = self.studio.pending_edit.take()
        {
            self.studio.undo.push(r);
            if self.studio.undo.len() > 32 {
                self.studio.undo.remove(0);
            }
        }
        if refit {
            self.fit_recipe();
        }
        if undo {
            self.studio.undo(ctx);
        }
        if verify && let Some(r) = self.studio.recipe.clone() {
            self.aux(AuxTask::VerifyRecipe(r), "verifying");
        }
        if let Some(kind) = export {
            self.studio_export(kind);
        }
    }
    pub(super) fn begin_exchange(&mut self) {
        if let (Some(c), Some(obj)) = (self.current.clone(), self.objective.clone()) {
            self.paused = true;
            self.worker.pause(true);
            self.mode = 2;
            self.aux(AuxTask::Exchange(c, obj), "solving");
        }
    }
    pub(super) fn lab_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(10.);
        ui.label(RichText::new(self.t("requirements")).size(15.).strong());
        ui.add_space(10.);
        let old = [
            self.constraints.global,
            self.constraints.region,
            self.constraints.edge,
        ];
        for (key, which) in [("global", 0), ("region", 1), ("edge_limit", 2)] {
            let text = self.t(key);
            ui.horizontal(|ui| {
                ui.label(RichText::new(text).small());
                let value = match which {
                    0 => &mut self.constraints.global,
                    1 => &mut self.constraints.region,
                    _ => &mut self.constraints.edge,
                };
                ui.add(
                    egui::DragValue::new(value)
                        .range(0.0..=100.0)
                        .speed(0.01)
                        .max_decimals(3),
                );
            });
        }
        if old
            != [
                self.constraints.global,
                self.constraints.region,
                self.constraints.edge,
            ]
        {
            self.solution = None;
        }
        ui.label(
            RichText::new(format!("≤ {} B", self.budget))
                .monospace()
                .small()
                .weak(),
        );
        if ui
            .add_enabled(
                self.objective.is_some() && self.busy.is_none(),
                egui::Button::new(self.t("solve_minimum")),
            )
            .clicked()
            && let Some(obj) = self.objective.clone()
        {
            self.paused = true;
            self.worker.pause(true);
            self.aux(
                AuxTask::Solve(obj, self.constraints, self.budget),
                "solving",
            );
        }
        if self.busy.is_some() {
            ui.horizontal(|ui| {
                ui.label(self.t("solving"));
                if ui.button(self.t("cancel")).clicked() {
                    self.generation += 1;
                    self.worker.cancel(self.generation);
                    self.cancellation
                        .store(self.generation, std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
        ui.label(RichText::new(self.t("finite_search")).small().weak());
        let mut choose = None;
        let mut preview = None;
        if let Some(s) = &self.solution {
            ui.add_space(8.);
            ui.label(self.t(if s.best.is_some() {
                "constraints_met"
            } else {
                "constraints_failed"
            }));
            ui.label(
                RichText::new(format!("{}: {:?}", self.t("tested"), s.tested))
                    .small()
                    .weak(),
            );
            let c = s.best.as_ref().unwrap_or(&s.nearest);
            ui.label(format!("{} B", c.bytes.len()));
            ui.label(
                RichText::new(format!(
                    "G {:.3} · R {:.3}\nEdge {:.3}",
                    c.metrics.global, c.metrics.region, c.metrics.edge
                ))
                .monospace()
                .small(),
            );
            ui.horizontal(|ui| {
                if ui.button(self.t("preview")).clicked() {
                    preview = Some(c.clone());
                }
                if ui
                    .button(self.t(if s.best.is_some() {
                        "apply"
                    } else {
                        "use_compromise"
                    }))
                    .clicked()
                {
                    choose = Some(c.clone());
                }
            });
        }
        ui.add_space(16.);
        ui.separator();
        ui.add_space(12.);
        ui.label(RichText::new(self.t("exchange")).size(15.).strong());
        if ui
            .add_enabled(
                self.current.is_some() && self.objective.is_some() && self.busy.is_none(),
                egui::Button::new(self.t("redistribute")),
            )
            .clicked()
        {
            self.begin_exchange();
        }
        if let Some(before) = &self.exchange_before {
            ui.label(
                RichText::new(format!("{}: {} B", self.t("cap"), before.bytes.len()))
                    .small()
                    .weak(),
            );
            for (i, c) in self.exchanges.iter().enumerate() {
                ui.add_space(8.);
                ui.label(format!("{:02} · {} B", i + 1, c.bytes.len()));
                ui.label(
                    RichText::new(format!(
                        "{} B {}",
                        before.bytes.len() - c.bytes.len(),
                        self.t("freed")
                    ))
                    .small()
                    .weak(),
                );
                ui.label(
                    RichText::new(format!(
                        "Δ R {:+.3} · Δ G {:+.3}",
                        c.metrics.region - before.metrics.region,
                        c.metrics.global - before.metrics.global
                    ))
                    .small()
                    .monospace(),
                );
                ui.horizontal(|ui| {
                    if ui.button(self.t("preview")).clicked() {
                        preview = Some(c.clone());
                    }
                    if ui.button(self.t("apply")).clicked() {
                        choose = Some(c.clone());
                    }
                });
            }
        }
        if self.trial.is_some() {
            if ui.button(self.t("change_map")).clicked() {
                self.view = View::Heat;
            }
            ui.label(RichText::new(self.t("change_legend")).small().weak());
            ui.label(
                RichText::new(self.t("preview_only"))
                    .small()
                    .color(self.accent()),
            );
            if ui.button(self.t("cancel")).clicked() {
                self.trial = None;
                self.texture_id = 0;
                self.update_texture(ctx);
            }
        }
        if !self.edit_undo.is_empty() && ui.button(self.t("undo")).clicked() {
            self.tool = Tool::None;
            self.trial = None;
            self.undo(ctx);
        }
        if let Some(c) = preview {
            self.trial = Some(c);
            self.texture_id = 0;
            self.update_texture(ctx);
        }
        if let Some(c) = choose {
            if let Some(old) = self.current.clone() {
                self.edit_undo.push(old);
                if self.edit_undo.len() > 32 {
                    self.edit_undo.remove(0);
                }
            }
            self.trial = None;
            self.texture_id = 0;
            self.pinned = Some(c);
            self.select(ctx);
        }
    }
}
fn slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    label: &str,
) -> bool {
    ui.label(RichText::new(label).small().weak());
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 48.).max(60.);
        ui.spacing_mut().interact_size.y = 18.;
        ui.add(egui::Slider::new(value, range)).changed()
    })
    .inner
}

pub(super) fn can_export(r: &Recipe, kind: &str) -> bool {
    match kind {
        "palette" => matches!(r.kind, Kind::Cells { .. }),
        "svg" => {
            matches!(r.kind, Kind::Cells { .. })
                && r.shade == 0
                && r.warp == 0
                && r.shear == 0
                && r.density == 1
        }
        _ => true,
    }
}
