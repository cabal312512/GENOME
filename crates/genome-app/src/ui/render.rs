use super::*;
impl Genome {
    pub(super) fn surface(&self) -> Color32 {
        if self.dark {
            Color32::from_rgb(27, 31, 34)
        } else {
            Color32::from_rgb(250, 252, 251)
        }
    }
    pub(super) fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .show_separator_line(false)
            .exact_height(57.)
            .frame(
                egui::Frame::new()
                    .fill(self.surface())
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(27.), Sense::hover());
                    mark(ui.painter(), r, self.accent());
                    ui.label(RichText::new("genome").size(18.).strong());
                    ui.add_space(16.);
                    if icon_button(ui, "open", false, self.accent())
                        .on_hover_text(format!("{} · Ctrl O", self.t("open")))
                        .clicked()
                    {
                        self.open_dialog(ctx);
                    }
                    if self.mode == 1 && self.studio.recipe.is_some() {
                        if icon_button(ui, "save", false, self.accent())
                            .on_hover_text(self.t("save_recipe"))
                            .clicked()
                        {
                            self.studio_export("recipe");
                        }
                        ui.menu_button("···", |ui| {
                            for (kind, key) in [
                                ("png", "tile_png"),
                                ("html", "player"),
                                ("atlas", "atlas"),
                                ("svg", "svg"),
                                ("palette", "palette_file"),
                            ] {
                                if ui
                                    .add_enabled(
                                        self.studio
                                            .recipe
                                            .as_ref()
                                            .is_some_and(|r| super::studio::can_export(r, kind)),
                                        egui::Button::new(self.t(key)),
                                    )
                                    .clicked()
                                {
                                    ui.close();
                                    self.studio_export(kind);
                                }
                            }
                        });
                    } else if self.current.is_some() && self.mode != 1 {
                        if icon_button(ui, "save", false, self.accent())
                            .on_hover_text(format!("{} · Ctrl S", self.t("save")))
                            .clicked()
                        {
                            self.save("dna");
                        }
                        ui.menu_button(RichText::new("···").size(20.), |ui| {
                            if ui.button(self.t("png")).clicked() {
                                ui.close();
                                self.save("png");
                            }
                            if ui.button(self.t("ladder")).clicked() {
                                ui.close();
                                self.save("ladder");
                            }
                        });
                    }
                    ui.add_space(8.);
                    for (mode, key) in [(0, "rebuild"), (1, "create"), (2, "explore")] {
                        if ui
                            .selectable_label(self.mode == mode, self.t(key))
                            .clicked()
                        {
                            self.mode = mode;
                            self.paused = true;
                            self.worker.pause(true);
                            self.trial = None;
                            self.texture_id = 0;
                            self.update_texture(ctx);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, "settings", self.settings, self.accent())
                            .on_hover_text(self.t("settings"))
                            .clicked()
                        {
                            self.settings = !self.settings;
                        }
                        if icon_button(
                            ui,
                            if self.dark { "sun" } else { "moon" },
                            false,
                            self.accent(),
                        )
                        .on_hover_text(self.t("theme"))
                        .clicked()
                        {
                            self.dark = !self.dark;
                            style(ctx, self.dark);
                            self.persist();
                        }
                        if self.current.is_some() && self.mode != 1 {
                            if icon_button(ui, "ledger", self.sidebar, self.accent())
                                .on_hover_text(self.t("ledger"))
                                .clicked()
                            {
                                self.sidebar = !self.sidebar;
                            }
                            if self.source.is_some()
                                && icon_button(
                                    ui,
                                    "protect",
                                    self.tool != Tool::None,
                                    self.accent(),
                                )
                                .on_hover_text(self.t("protect"))
                                .clicked()
                            {
                                self.tool = if self.tool == Tool::None {
                                    Tool::Rectangle
                                } else {
                                    Tool::None
                                };
                                if self.tool != Tool::None {
                                    self.sidebar = true;
                                    self.view = View::Split;
                                }
                            }
                        }
                    });
                });
            });
    }
    pub(super) fn footer(&mut self, ctx: &egui::Context) {
        let old = self.budget;
        egui::TopBottomPanel::bottom("memory")
            .show_separator_line(false)
            .exact_height(109.)
            .frame(
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(22, 12))
                    .fill(self.surface()),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.t("memory"))
                            .color(self.muted())
                            .size(12.),
                    );
                    ui.add_space(8.);
                    ui.scope(|ui| {
                        ui.style_mut()
                            .text_styles
                            .insert(egui::TextStyle::Button, FontId::monospace(20.));
                        ui.add(
                            egui::DragValue::new(&mut self.budget)
                                .range(32..=16384)
                                .speed(1.)
                                .suffix(" B")
                                .update_while_editing(false),
                        );
                    });
                    if let Some(c) = &self.current {
                        ui.add_space(6.);
                        ui.label(
                            RichText::new(format!("{} B {}", c.bytes.len(), self.t("used")))
                                .monospace()
                                .color(self.muted())
                                .size(12.),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if self.source.is_some() {
                            if !self.done
                                && icon_button(ui, "stop", false, self.accent())
                                    .on_hover_text(self.t("cancel"))
                                    .clicked()
                            {
                                self.generation += 1;
                                self.worker.cancel(self.generation);
                                self.done = true;
                                self.paused = true;
                            }
                            if icon_button(ui, "reset", false, self.accent())
                                .on_hover_text(self.t("restart"))
                                .clicked()
                            {
                                self.restart(false);
                            }
                            if icon_button(
                                ui,
                                if self.paused || self.done {
                                    "play"
                                } else {
                                    "pause"
                                },
                                false,
                                self.accent(),
                            )
                            .on_hover_text(self.t(if self.paused || self.done {
                                "resume"
                            } else {
                                "pause"
                            }))
                            .clicked()
                            {
                                self.toggle_pause();
                            }
                        }
                        let status = self.busy.unwrap_or(if self.source.is_none() || self.done {
                            "ready"
                        } else if self.paused {
                            "paused"
                        } else {
                            "searching"
                        });
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(7.), Sense::hover());
                        ui.painter().circle_filled(
                            r.center(),
                            2.5,
                            if status == "searching" {
                                self.accent()
                            } else {
                                self.muted()
                            },
                        );
                        ui.label(RichText::new(self.t(status)).size(11.).color(self.muted()))
                            .on_hover_text(format!(
                                "{} candidates · {} improvements",
                                self.evaluated, self.improvements
                            ));
                    });
                });
                ui.add_space(4.);
                let accent = self.accent();
                budget_rail(ui, &mut self.budget, accent);
            });
        if old != self.budget {
            self.trial = None;
            self.solution = None;
            self.exchanges.clear();
            self.exchange_before = None;
            self.pinned = None;
            self.preview = None;
            self.ledger.clear();
            self.milestones.clear();
            self.worker.budget(self.budget);
            self.select(ctx);
            if self.done && self.source.is_some() {
                self.restart(true);
            }
        }
    }
    pub(super) fn panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(10.);
        if self.tool != Tool::None && self.source.is_some() {
            ui.label(RichText::new(self.t("protect")).size(14.).strong())
                .on_hover_text(self.t("protect_note"));
            ui.add_space(8.);
            ui.horizontal(|ui| {
                for (tool, key) in [
                    (Tool::Rectangle, "rectangle"),
                    (Tool::Brush, "brush"),
                    (Tool::Erase, "erase"),
                ] {
                    if ui
                        .selectable_label(self.tool == tool, self.t(key))
                        .clicked()
                    {
                        self.tool = tool;
                    }
                }
            });
            let priority = self.t("strength");
            ui.label(RichText::new(priority).size(11.).color(self.muted()));
            let response = ui
                .scope(|ui| {
                    ui.spacing_mut().slider_width = ui.available_width() - 52.;
                    ui.add(egui::Slider::new(&mut self.strength, 0.5..=12.))
                })
                .inner;
            if response.drag_stopped() || response.changed() && !response.dragged() {
                self.mask_changed(ctx);
            }
            if self.tool == Tool::Brush || self.tool == Tool::Erase {
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = ui.available_width() - 58.;
                    ui.add(egui::Slider::new(&mut self.brush, 2.0..=32.0).suffix(" px"));
                });
            }
            ui.horizontal(|ui| {
                if ui.button(self.t("undo")).clicked() {
                    self.undo(ctx);
                }
                if ui.button(self.t("clear")).clicked() {
                    self.mask_undo.push(self.mask.clone());
                    if self.mask_undo.len() > 20 {
                        self.mask_undo.remove(0);
                    }
                    self.mask.fill(0);
                    self.mask_changed(ctx);
                }
            });
            if let (Some(c), Some(obj)) = (&self.current, &self.objective)
                && self.mask.iter().any(|v| *v > 0)
            {
                let m = obj.score(&c.image);
                ui.add_space(6.);
                stat(
                    ui,
                    self.t("region"),
                    format!("{:.3}", m.region),
                    self.accent(),
                );
                stat(
                    ui,
                    self.t("global"),
                    format!("{:.3}", m.global),
                    self.muted(),
                );
                if let Some(before) = &self.before {
                    let b = obj.score(&before.image);
                    ui.label(
                        RichText::new(format!(
                            "{}  {:.3} / {:.3}",
                            self.t("baseline"),
                            b.region,
                            b.global
                        ))
                        .size(10.)
                        .color(self.muted()),
                    );
                }
            }
            ui.add_space(12.);
            ui.separator();
            ui.add_space(12.);
        }
        ui.label(RichText::new(self.t("ledger")).size(14.).strong());
        ui.add_space(12.);
        let Some(c) = self.current.clone() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(c.bytes.len().to_string())
                    .size(30.)
                    .monospace(),
            );
            ui.label(
                RichText::new(format!("/ {} B", self.budget))
                    .size(12.)
                    .color(self.muted()),
            );
        });
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.), Sense::hover());
        ui.painter()
            .rect_filled(bar, 2, ui.visuals().faint_bg_color);
        ui.painter().rect_filled(
            Rect::from_min_size(
                bar.min,
                Vec2::new(bar.width() * c.bytes.len() as f32 / self.budget as f32, 5.),
            ),
            2,
            self.accent(),
        );
        ui.add_space(12.);
        stat(ui, self.t("header"), "16 B".into(), self.muted());
        if let Ok(p) = genome_core::parse(&c.bytes) {
            for name in [
                "grid",
                "gradient",
                "rectangle",
                "ellipse",
                "triangle",
                "residual",
                "mirror",
                "partition",
            ] {
                let bytes: usize = p
                    .ops
                    .iter()
                    .filter(|op| op.name() == name)
                    .map(|op| {
                        let mut one = p.clone();
                        one.ops = vec![op.clone()];
                        genome_core::encode(&one).unwrap().len() - 16
                    })
                    .sum();
                if bytes > 0 {
                    stat(
                        ui,
                        self.t(name),
                        format!("{bytes} B"),
                        ui.visuals().text_color(),
                    );
                }
            }
        }
        if self.source.is_some() {
            ui.add_space(8.);
            stat(
                ui,
                self.t("error"),
                format!("{:.4}", c.metrics.total),
                self.muted(),
            );
            ui.label(RichText::new("E ↓").size(10.).color(self.muted()))
                .on_hover_text(self.t("error_detail"));
        }
        ui.add_space(10.);
        if self.source.is_some()
            && self.mask.iter().any(|m| *m > 0)
            && ui
                .add_enabled(
                    self.busy.is_none(),
                    egui::Button::new(self.t("redistribute")),
                )
                .clicked()
        {
            self.begin_exchange();
        }
        ui.separator();
        ui.add_space(10.);
        let verified = self.verified.as_ref().is_some_and(|(id, _)| *id == c.id);
        if verified {
            ui.label(
                RichText::new(self.t("verified"))
                    .size(12.)
                    .color(if self.dark {
                        Color32::from_rgb(134, 181, 140)
                    } else {
                        Color32::from_rgb(59, 119, 78)
                    }),
            )
            .on_hover_text(self.verified.as_ref().unwrap().1.clone());
        } else if ui
            .add_enabled(
                self.busy.is_none(),
                egui::Button::new(self.t(if self.busy == Some("verifying") {
                    "verifying"
                } else {
                    "verify"
                }))
                .min_size(Vec2::new(ui.available_width(), 30.)),
            )
            .on_hover_text(self.t("verify_note"))
            .clicked()
        {
            self.paused = true;
            self.worker.pause(true);
            self.aux(AuxTask::Verify(c.clone()), "verifying");
        }
        if ui.button(self.t("structure")).clicked() {
            self.structure = true;
        }
        if let Some(obj) = self.objective.clone() {
            ui.add_space(10.);
            if self.ledger_id != c.id || self.ledger.is_empty() {
                if ui
                    .add_enabled(
                        self.busy.is_none(),
                        egui::Button::new(self.t(if self.busy == Some("analyzing") {
                            "analyzing"
                        } else {
                            "analyze"
                        })),
                    )
                    .clicked()
                {
                    self.paused = true;
                    self.worker.pause(true);
                    self.aux(AuxTask::Analyze(c.clone(), obj), "analyzing");
                }
            } else {
                ui.label(
                    RichText::new("ΔE / B")
                        .monospace()
                        .size(11.)
                        .color(self.muted()),
                )
                .on_hover_text(self.t("contribution_note"));
                let mut choose = None;
                for (i, e) in self.ledger.iter().enumerate() {
                    let text = format!(
                        "{:02}  {}   {:+.5}",
                        i + 1,
                        self.t(e.name),
                        e.error_change / e.saved_bytes.max(1) as f64
                    );
                    if ui
                        .selectable_label(self.preview == Some(i), RichText::new(text).size(11.))
                        .on_hover_text(format!("{} B · ΔE {:+.6}", e.saved_bytes, e.error_change))
                        .clicked()
                    {
                        choose = Some(i);
                    }
                }
                if let Some(i) = choose {
                    self.preview = if self.preview == Some(i) {
                        None
                    } else {
                        Some(i)
                    };
                    self.update_texture(ctx);
                }
                if let Some(i) = self.preview {
                    ui.label(
                        RichText::new(self.t("without"))
                            .size(11.)
                            .color(self.accent()),
                    );
                    if ui.button(self.t("delete")).clicked() {
                        self.edit_undo.push(c.clone());
                        if self.edit_undo.len() > 32 {
                            self.edit_undo.remove(0);
                        }
                        self.pinned = Some(self.ledger[i].without.clone());
                        self.preview = None;
                        self.paused = true;
                        self.worker.pause(true);
                        self.select(ctx);
                    }
                }
            }
        }
        if !self.edit_undo.is_empty() && ui.button(self.t("undo")).clicked() {
            self.tool = Tool::None;
            self.undo(ctx);
        }
        if self.milestones.len() > 1 {
            ui.add_space(12.);
            egui::CollapsingHeader::new(self.t("history")).show(ui, |ui| {
                let mut selected = None;
                for (i, c) in self.milestones.iter().enumerate() {
                    if ui
                        .selectable_label(
                            self.pinned.as_ref().is_some_and(|p| p.id == c.id),
                            format!(
                                "{:02}   {} B   E {:.3}",
                                i + 1,
                                c.bytes.len(),
                                c.metrics.total
                            ),
                        )
                        .clicked()
                    {
                        selected = Some(c.clone());
                    }
                }
                if let Some(c) = selected {
                    self.pinned = Some(c);
                    self.select(ctx);
                }
                if ui.button(self.t("live")).clicked() {
                    self.pinned = None;
                    self.select(ctx);
                }
            });
        }
    }
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.current.is_none() && self.source.is_none() {
            let center = ui.max_rect().center();
            mark(
                ui.painter(),
                Rect::from_center_size(center - Vec2::new(0., 44.), Vec2::splat(48.)),
                self.accent(),
            );
            ui.painter().text(
                center + Vec2::new(0., 16.),
                egui::Align2::CENTER_CENTER,
                self.t("drop"),
                FontId::proportional(19.),
                ui.visuals().text_color(),
            );
            ui.painter().text(
                center + Vec2::new(0., 47.),
                egui::Align2::CENTER_CENTER,
                "PNG  ·  JPG  ·  WEBP  ·  DNA",
                FontId::monospace(10.),
                self.muted(),
            );
            if ui
                .put(
                    Rect::from_center_size(center + Vec2::new(0., 90.), Vec2::new(140., 29.)),
                    egui::Button::new(RichText::new(self.t("demo")).size(12.)).frame(false),
                )
                .clicked()
            {
                self.demo(ctx);
            }
            if ui
                .interact(
                    Rect::from_center_size(center, Vec2::new(260., 130.)),
                    ui.id().with("drop_open"),
                    Sense::click(),
                )
                .clicked()
            {
                self.open_dialog(ctx);
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&self.source_name)
                        .size(12.)
                        .color(self.muted()),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(format!("{}%", (self.zoom * 100.) as u32), |ui| {
                    for z in [1., 1.5, 2., 3.] {
                        if ui
                            .selectable_label(self.zoom == z, format!("{}%", (z * 100.) as u32))
                            .clicked()
                        {
                            self.zoom = z;
                            ui.close();
                        }
                    }
                    ui.checkbox(&mut self.pixels, self.lang.text("pixels"));
                });
                if self.source.is_some() {
                    ui.menu_button(
                        self.t(match self.view {
                            View::Split => "split",
                            View::Wipe => "wipe",
                            View::Heat => "heat",
                        }),
                        |ui| {
                            for (v, k) in [
                                (View::Split, "split"),
                                (View::Wipe, "wipe"),
                                (View::Heat, "heat"),
                            ] {
                                if ui.selectable_label(self.view == v, self.t(k)).clicked() {
                                    self.view = v;
                                    ui.close();
                                }
                            }
                        },
                    );
                }
            });
        });
        ui.add_space(18.);
        let area = ui.available_rect_before_wrap();
        let gap = 22.;
        if self.source.is_some() && self.view == View::Split {
            let half = (area.width() - gap) / 2.;
            let a = Rect::from_min_size(area.min, Vec2::new(half, area.height()));
            let b = Rect::from_min_size(
                Pos2::new(a.max.x + gap, area.min.y),
                Vec2::new(half, area.height()),
            );
            self.image_view(ui, a, true, false, ctx);
            self.image_view(ui, b, false, false, ctx);
        } else {
            self.image_view(ui, area, false, self.view == View::Wipe, ctx);
        }
        ui.allocate_rect(area, Sense::hover());
    }
    fn image_view(
        &mut self,
        ui: &mut egui::Ui,
        area: Rect,
        original: bool,
        wipe: bool,
        ctx: &egui::Context,
    ) {
        let tex = if original {
            self.original.clone()
        } else if self.view == View::Heat {
            self.heat.clone()
        } else {
            self.reconstruction.clone()
        };
        let Some(tex) = tex else {
            return;
        };
        let text = if original {
            self.t("original")
        } else if self.view == View::Heat {
            self.t("heat")
        } else {
            self.t("reconstruction")
        };
        ui.painter().text(
            area.min,
            egui::Align2::LEFT_TOP,
            text,
            FontId::proportional(11.),
            self.muted(),
        );
        let dims = tex.size();
        let available =
            Rect::from_min_max(area.min + Vec2::new(0., 25.), area.max - Vec2::new(0., 6.));
        let scale = (available.width() / dims[0] as f32).min(available.height() / dims[1] as f32)
            * self.zoom;
        let rect = Rect::from_center_size(
            available.center(),
            Vec2::new(dims[0] as f32 * scale, dims[1] as f32 * scale),
        );
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
        let painter = ui.painter().with_clip_rect(available);
        painter.rect_filled(
            rect.expand(2.),
            6,
            if self.dark {
                Color32::from_black_alpha(45)
            } else {
                Color32::from_black_alpha(10)
            },
        );
        ui.scope(|ui| {
            ui.set_clip_rect(available);
            egui::Image::new((tex.id(), rect.size()))
                .corner_radius(4)
                .paint_at(ui, rect);
        });
        if wipe && let Some(orig) = &self.original {
            let left = Rect::from_min_max(
                rect.min,
                Pos2::new(rect.left() + rect.width() * self.wipe, rect.bottom()),
            );
            painter.with_clip_rect(left.intersect(available)).image(
                orig.id(),
                rect,
                uv,
                Color32::WHITE,
            );
            let xx = rect.left() + rect.width() * self.wipe;
            painter.line_segment(
                [Pos2::new(xx, rect.top()), Pos2::new(xx, rect.bottom())],
                Stroke::new(1.5_f32, Color32::WHITE),
            );
            painter.circle_filled(Pos2::new(xx, rect.center().y), 9., Color32::WHITE);
        }
        if self.pixels && scale >= 3. {
            let color = Color32::from_black_alpha(32);
            for x in 0..=dims[0] {
                let xx = rect.left() + x as f32 * scale;
                painter.line_segment(
                    [Pos2::new(xx, rect.top()), Pos2::new(xx, rect.bottom())],
                    Stroke::new(0.5_f32, color),
                );
            }
            for y in 0..=dims[1] {
                let yy = rect.top() + y as f32 * scale;
                painter.line_segment(
                    [Pos2::new(rect.left(), yy), Pos2::new(rect.right(), yy)],
                    Stroke::new(0.5_f32, color),
                );
            }
        }
        if original
            && self.tool != Tool::None
            && let Some(mask) = &self.mask_texture
        {
            painter.image(mask.id(), rect, uv, Color32::WHITE);
        }
        if !original && let Some(e) = self.preview.and_then(|i| self.ledger.get(i)) {
            let b = e.bounds;
            let r = Rect::from_min_size(
                rect.min
                    + Vec2::new(
                        b[0] as f32 / 255. * rect.width(),
                        b[1] as f32 / 255. * rect.height(),
                    ),
                Vec2::new(
                    b[2] as f32 / 255. * rect.width(),
                    b[3] as f32 / 255. * rect.height(),
                ),
            );
            painter.rect_stroke(
                r,
                0,
                Stroke::new(1.5_f32, self.accent()),
                StrokeKind::Inside,
            );
        }
        let response = ui.interact(
            rect.intersect(available),
            ui.id().with(if original {
                "original-image"
            } else {
                "dna-image"
            }),
            Sense::click_and_drag(),
        );
        if wipe
            && response.dragged()
            && let Some(p) = response.interact_pointer_pos()
        {
            self.wipe = ((p.x - rect.left()) / rect.width()).clamp(0., 1.);
        }
        if original && self.tool != Tool::None {
            let normalize = |p: Pos2| {
                [
                    (p.x - rect.left()) / rect.width(),
                    (p.y - rect.top()) / rect.height(),
                ]
            };
            if response.drag_started() || response.clicked() {
                self.mask_undo.push(self.mask.clone());
                if self.mask_undo.len() > 20 {
                    self.mask_undo.remove(0);
                }
                if self.mask_undo.len() > 20 {
                    self.mask_undo.remove(0);
                }
                self.drag_start = response.interact_pointer_pos();
            }
            if let Some(p) = response
                .interact_pointer_pos()
                .filter(|_| response.dragged() || response.clicked())
            {
                if self.tool == Tool::Rectangle {
                    if let Some(start) = self.drag_start {
                        painter.rect_stroke(
                            Rect::from_two_pos(start, p),
                            1,
                            Stroke::new(1.5_f32, self.accent()),
                            StrokeKind::Inside,
                        );
                    }
                } else if let Some(src) = &self.source {
                    let n = normalize(p);
                    let cx = n[0] * src.width as f32;
                    let cy = n[1] * src.height as f32;
                    for y in (cy - self.brush).max(0.) as usize
                        ..((cy + self.brush).ceil() as usize).min(src.height)
                    {
                        for x in (cx - self.brush).max(0.) as usize
                            ..((cx + self.brush).ceil() as usize).min(src.width)
                        {
                            if (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)
                                <= self.brush.powi(2)
                            {
                                self.mask[y * src.width + x] =
                                    if self.tool == Tool::Erase { 0 } else { 255 };
                            }
                        }
                    }
                    self.refresh_mask(ctx);
                }
            }
            if response.drag_stopped() || response.clicked() {
                if self.tool == Tool::Rectangle
                    && let (Some(start), Some(end), Some(src)) = (
                        self.drag_start,
                        response.interact_pointer_pos(),
                        &self.source,
                    )
                {
                    let [x0, y0, x1, y1] = genome_core::normalized_rect(
                        normalize(start),
                        normalize(end),
                        src.width,
                        src.height,
                    );
                    for y in y0..y1 {
                        for x in x0..x1 {
                            self.mask[y * src.width + x] = 255;
                        }
                    }
                }
                self.drag_start = None;
                self.mask_changed(ctx);
            }
        }
    }
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.settings {
            let mut open = true;
            egui::Window::new(self.t("settings"))
                .id(egui::Id::new("settings-dialog"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(275.)
                .show(ctx, |ui| {
                    ui.add_space(4.);
                    ui.label(
                        RichText::new(self.t("language"))
                            .small()
                            .color(self.muted()),
                    );
                    let old = self.lang;
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(self.lang.name())
                        .width(235.)
                        .show_ui(ui, |ui| {
                            for l in [Language::En, Language::Zh, Language::Ja, Language::Ko] {
                                ui.selectable_value(&mut self.lang, l, l.name());
                            }
                        });
                    if old != self.lang {
                        self.persist();
                    }
                    ui.add_space(12.);
                    ui.label(RichText::new(self.t("theme")).small().color(self.muted()));
                    let old = self.dark;
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.dark, false, self.lang.text("light"));
                        ui.selectable_value(&mut self.dark, true, self.lang.text("dark"));
                    });
                    if old != self.dark {
                        style(ctx, self.dark);
                        self.persist();
                    }
                    ui.add_space(12.);
                    if ui
                        .checkbox(&mut self.power, self.lang.text("power"))
                        .changed()
                    {
                        self.worker.power(self.power);
                    }
                    ui.add_space(14.);
                    ui.separator();
                    ui.add_space(8.);
                    ui.label(RichText::new(self.t("about")).size(11.).color(self.muted()))
                        .on_hover_text(self.t("limits"));
                    if ui.small_button(self.t("licenses")).clicked() {
                        self.licenses = true;
                    }
                    ui.add_space(8.);
                    ui.label(
                        RichText::new("Ctrl O  ·  Ctrl S  ·  Space  ·  Ctrl Z")
                            .monospace()
                            .size(10.)
                            .color(self.muted()),
                    );
                });
            self.settings = open;
        }
        if self.licenses {
            let mut open = true;
            egui::Window::new(self.t("licenses"))
                .open(&mut open)
                .default_size([620., 420.])
                .show(ctx, |ui| {
                    let lines: Vec<_> = crate::NOTICES.lines().collect();
                    egui::ScrollArea::both().show_rows(ui, 16., lines.len(), |ui, range| {
                        for i in range {
                            ui.label(RichText::new(lines[i]).monospace().size(11.));
                        }
                    });
                });
            self.licenses = open;
        }
        if self.structure
            && let Some(c) = &self.current
        {
            let mut open = true;
            let text = genome_core::inspect(&c.bytes).unwrap_or_default();
            egui::Window::new(self.t("structure"))
                .open(&mut open)
                .default_size([580., 360.])
                .show(ctx, |ui| {
                    egui::ScrollArea::both().show(ui, |ui| {
                        ui.label(RichText::new(text).monospace().size(11.));
                    });
                });
            self.structure = open;
        }
        if self.pending.is_some() {
            egui::Window::new(self.t("background"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        for color in [[255; 3], [24, 27, 31], [226, 216, 190]] {
                            let b = egui::Button::new("   ")
                                .fill(Color32::from_rgb(color[0], color[1], color[2]))
                                .stroke(Stroke::new(
                                    if self.background == color {
                                        2_f32
                                    } else {
                                        0.5_f32
                                    },
                                    self.accent(),
                                ));
                            if ui.add(b).clicked() {
                                self.background = color;
                            }
                        }
                        ui.color_edit_button_srgb(&mut self.background);
                    });
                    ui.add_space(10.);
                    ui.horizontal(|ui| {
                        if ui.button(self.t("apply")).clicked()
                            && let Some(img) = self.pending.take()
                        {
                            self.accept_source(img.composite(self.background), ctx);
                        }
                        if ui.button(self.t("cancel")).clicked() {
                            self.pending = None;
                        }
                    });
                });
        }
    }
}
pub(super) fn style(ctx: &egui::Context, dark: bool) {
    let mut s = egui::Style {
        visuals: if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        },
        ..Default::default()
    };
    let accent = if dark {
        Color32::from_rgb(92, 197, 175)
    } else {
        Color32::from_rgb(24, 118, 101)
    };
    s.visuals.override_text_color = Some(if dark {
        Color32::from_rgb(221, 225, 225)
    } else {
        Color32::from_rgb(43, 51, 53)
    });
    s.visuals.selection.bg_fill = if dark {
        Color32::from_rgb(31, 66, 60)
    } else {
        Color32::from_rgb(217, 238, 231)
    };
    s.visuals.selection.stroke = Stroke::new(1.0_f32, accent);
    s.visuals.widgets.inactive.bg_fill = if dark {
        Color32::from_rgb(36, 42, 46)
    } else {
        Color32::from_rgb(233, 240, 237)
    };
    s.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    s.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    s.visuals.widgets.hovered.bg_fill = if dark {
        Color32::from_rgb(52, 58, 60)
    } else {
        Color32::from_rgb(222, 235, 230)
    };
    s.visuals.widgets.hovered.weak_bg_fill = s.visuals.widgets.hovered.bg_fill;
    s.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    s.visuals.widgets.active.bg_fill = s.visuals.selection.bg_fill;
    s.visuals.widgets.active.weak_bg_fill = s.visuals.selection.bg_fill;
    s.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, accent);
    s.visuals.widgets.active.bg_stroke = Stroke::NONE;
    s.visuals.window_fill = if dark {
        Color32::from_rgb(30, 35, 38)
    } else {
        Color32::from_rgb(250, 252, 251)
    };
    s.visuals.panel_fill = s.visuals.window_fill;
    s.visuals.window_corner_radius = egui::CornerRadius::same(9);
    s.visuals.menu_corner_radius = egui::CornerRadius::same(7);
    s.visuals.window_stroke = Stroke::new(
        1.0_f32,
        if dark {
            Color32::from_rgb(58, 64, 68)
        } else {
            Color32::from_rgb(210, 221, 216)
        },
    );
    for w in [
        &mut s.visuals.widgets.inactive,
        &mut s.visuals.widgets.hovered,
        &mut s.visuals.widgets.active,
    ] {
        w.corner_radius = egui::CornerRadius::same(6);
    }
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(
        1.0_f32,
        if dark {
            Color32::from_rgb(42, 48, 52)
        } else {
            Color32::from_rgb(226, 228, 222)
        },
    );
    s.spacing.item_spacing = Vec2::new(8., 7.);
    s.spacing.button_padding = Vec2::new(10., 6.);
    s.spacing.interact_size = Vec2::new(28., 28.);
    s.spacing.slider_width = 170.;
    s.spacing.slider_rail_height = 3.;
    s.visuals.handle_shape = egui::style::HandleShape::Circle;
    s.animation_time = 0.08;
    for (style, size) in [
        (egui::TextStyle::Body, 13.),
        (egui::TextStyle::Button, 12.),
        (egui::TextStyle::Small, 11.),
        (egui::TextStyle::Heading, 18.),
        (egui::TextStyle::Monospace, 12.),
    ] {
        s.text_styles.insert(
            style.clone(),
            FontId::new(
                size,
                if style == egui::TextStyle::Monospace {
                    egui::FontFamily::Monospace
                } else {
                    egui::FontFamily::Proportional
                },
            ),
        );
    }
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.set_style(s);
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(if dark {
        egui::SystemTheme::Dark
    } else {
        egui::SystemTheme::Light
    }));
}
fn stat(ui: &mut egui::Ui, label: &str, value: String, color: Color32) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.).color(color));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).monospace().size(11.).color(color));
        });
    });
}
fn icon_button(ui: &mut egui::Ui, kind: &str, selected: bool, accent: Color32) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(31.), Sense::click());
    let visuals = ui.style().interact(&response);
    if selected || response.hovered() {
        ui.painter().rect_filled(
            r,
            5,
            if selected {
                ui.visuals().selection.bg_fill
            } else {
                visuals.bg_fill
            },
        );
    }
    let p = ui.painter();
    let c = if selected {
        accent
    } else {
        ui.visuals().text_color()
    };
    let st = Stroke::new(1.4_f32, c);
    let center = r.center();
    let at = |x: f32, y: f32| center + Vec2::new(x, y);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], st);
    };
    match kind {
        "open" => {
            p.add(egui::Shape::line(
                vec![
                    at(-8., 6.),
                    at(-8., -6.),
                    at(-2., -6.),
                    at(0., -3.),
                    at(8., -3.),
                    at(8., 6.),
                    at(-8., 6.),
                ],
                st,
            ));
        }
        "save" => {
            line((0., -8.), (0., 3.));
            line((-4., -1.), (0., 3.));
            line((0., 3.), (4., -1.));
            p.add(egui::Shape::line(
                vec![at(-7., 2.), at(-7., 7.), at(7., 7.), at(7., 2.)],
                st,
            ));
        }
        "stop" => {
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::splat(10.)),
                2,
                st,
                StrokeKind::Inside,
            );
        }
        "play" => {
            p.add(egui::Shape::convex_polygon(
                vec![at(-4., -6.), at(6., 0.), at(-4., 6.)],
                c,
                Stroke::NONE,
            ));
        }
        "pause" => {
            p.rect_filled(Rect::from_min_max(at(-5., -6.), at(-2., 6.)), 1, c);
            p.rect_filled(Rect::from_min_max(at(2., -6.), at(5., 6.)), 1, c);
        }
        "ledger" => {
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(16., 16.)),
                2,
                st,
                StrokeKind::Inside,
            );
            line((1., -7.), (1., 7.));
            line((4., -3.), (6., -3.));
            line((4., 1.), (6., 1.));
        }
        "protect" => {
            p.rect_stroke(
                Rect::from_center_size(center, Vec2::new(16., 14.)),
                3,
                st,
                StrokeKind::Inside,
            );
            line((-3., -6.), (-3., -9.));
            line((3., -6.), (3., -9.));
            line((-3., -9.), (3., -9.));
            p.circle_filled(center, 1.5, c);
        }
        "settings" => {
            for (y, x) in [(-5., -2.), (0., 4.), (5., -4.)] {
                line((-7., y), (7., y));
                p.circle_filled(at(x, y), 2.5, ui.visuals().panel_fill);
                p.circle_stroke(at(x, y), 2., st);
            }
        }
        "sun" => {
            p.circle_stroke(center, 3.8, st);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.;
                line((a.cos() * 6., a.sin() * 6.), (a.cos() * 8., a.sin() * 8.));
            }
        }
        "moon" => {
            // Two intersecting equal-radius circles. Both arcs share exact
            // endpoints, forming one closed outline with no detached segments.
            let radius = 7.0_f32;
            let offset = 3.0_f32;
            let half = offset / 2.;
            let reach = (radius * radius - 2. * half * half).sqrt() / 2f32.sqrt();
            let top = Vec2::new(half - reach, -half - reach);
            let bottom = Vec2::new(half + reach, -half + reach);
            let start = top.y.atan2(top.x);
            let end = bottom.y.atan2(bottom.x) - std::f32::consts::TAU;
            let mut points: Vec<_> = (0..=40)
                .map(|i| {
                    let a = start + (end - start) * i as f32 / 40.;
                    at(radius * a.cos(), radius * a.sin())
                })
                .collect();
            let inner_start = (bottom.y + offset).atan2(bottom.x - offset);
            let inner_end = (top.y + offset).atan2(top.x - offset) + std::f32::consts::TAU;
            points.extend((1..40).map(|i| {
                let a = inner_start + (inner_end - inner_start) * i as f32 / 40.;
                at(offset + radius * a.cos(), -offset + radius * a.sin())
            }));
            p.add(egui::Shape::closed_line(points, st));
        }
        "reset" => {
            let radius = 6.5_f32;
            let end = std::f32::consts::TAU - 0.65;
            let points: Vec<_> = (0..=48)
                .map(|i| {
                    let a = 0.4 + (end - 0.4) * i as f32 / 48.;
                    at(radius * a.cos(), radius * a.sin())
                })
                .collect();
            let tip = *points.last().unwrap();
            let tangent = Vec2::new(-end.sin(), end.cos());
            let normal = Vec2::new(end.cos(), end.sin());
            let base = tip - tangent * 4.;
            p.add(egui::Shape::line(points, st));
            p.add(egui::Shape::line(
                vec![base + normal * 2.7, tip, base - normal * 2.7],
                st,
            ));
        }
        _ => {}
    }
    response
}
fn mark(p: &egui::Painter, rect: Rect, _accent: Color32) {
    let at =
        |x: f32, y: f32| rect.min + Vec2::new(x / 256. * rect.width(), y / 256. * rect.height());
    let r = |a: f32, b: f32, c: f32, d: f32| Rect::from_min_max(at(a, b), at(c, d));
    let bg = Color32::from_rgb(40, 51, 57);
    let fg = Color32::from_rgb(245, 244, 237);
    p.rect_filled(rect, rect.width() * 0.21, bg);
    p.rect_filled(r(62., 58., 194., 198.), rect.width() * 0.14, fg);
    p.rect_filled(r(86., 82., 170., 174.), rect.width() * 0.07, bg);
    p.rect_filled(r(139., 50., 204., 116.), 0, bg);
    p.rect_filled(r(129., 116., 194., 140.), 0, fg);
    p.rect_filled(r(170., 116., 194., 159.), 0, fg);
    p.rect_filled(
        r(171., 61., 196., 86.),
        rect.width() * 0.02,
        Color32::from_rgb(80, 190, 164),
    );
}
fn budget_rail(ui: &mut egui::Ui, budget: &mut usize, accent: Color32) {
    let (r, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 47.),
        Sense::click_and_drag(),
    );
    let left = r.left() + 24.;
    let width = r.width() - 48.;
    let yy = r.top() + 11.;
    if (response.dragged() || response.clicked())
        && let Some(p) = response.interact_pointer_pos()
    {
        let t = ((p.x - left) / width).clamp(0., 1.);
        *budget = (2f32.powf(5. + 9. * t).round() as usize).clamp(32, 16384);
    }
    let t = ((*budget as f32).log2() - 5.) / 9.;
    let xx = left + width * t;
    let p = ui.painter();
    let dim = if ui.visuals().dark_mode {
        Color32::from_rgb(62, 69, 72)
    } else {
        Color32::from_rgb(214, 224, 220)
    };
    p.line_segment(
        [Pos2::new(left, yy), Pos2::new(left + width, yy)],
        Stroke::new(2.0_f32, dim),
    );
    p.line_segment(
        [Pos2::new(left, yy), Pos2::new(xx, yy)],
        Stroke::new(2.0_f32, accent),
    );
    for i in 0..10 {
        let x = left + width * i as f32 / 9.;
        p.circle_filled(
            Pos2::new(x, yy),
            2.5,
            if i as f32 / 9. <= t { accent } else { dim },
        );
    }
    p.circle_filled(Pos2::new(xx, yy + 1.), 7., Color32::from_black_alpha(18));
    p.circle_filled(Pos2::new(xx, yy), 6., ui.visuals().window_fill);
    p.circle_stroke(Pos2::new(xx, yy), 6., Stroke::new(1.5_f32, accent));
    p.circle_filled(Pos2::new(xx, yy), 2., accent);
    for (i, b) in BUDGETS.into_iter().enumerate() {
        let x = left + width * i as f32 / 9.;
        let label = if b < 1024 {
            format!("{b}")
        } else {
            format!("{}k", b / 1024)
        };
        let cell = Rect::from_center_size(Pos2::new(x, yy + 24.), Vec2::new(43., 21.));
        let selected = *budget == b;
        if selected {
            ui.painter()
                .rect_filled(cell, 5, ui.visuals().selection.bg_fill);
        }
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::monospace(10.),
            if selected {
                accent
            } else {
                ui.visuals().weak_text_color()
            },
        );
        if ui
            .interact(cell, ui.id().with(("preset", b)), Sense::click())
            .clicked()
        {
            *budget = b;
        }
    }
}
