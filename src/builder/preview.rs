use super::*;

impl VisualBuilderApp {
    fn load_preview_texture(
        ctx: &egui::Context,
        asset: &AssetEntry,
        textures: &mut HashMap<String, egui::TextureHandle>,
    ) -> Option<egui::TextureId> {
        if let Some(tex) = textures.get(&asset.source_path) {
            return Some(tex.id());
        }
        let img = image::open(&asset.source_path).ok()?.to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let handle = ctx.load_texture(
            format!("asset_preview_{}", asset.id),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        let id = handle.id();
        textures.insert(asset.source_path.clone(), handle);
        Some(id)
    }

    pub(super) fn wrap_node_in_horizontal(nodes: &mut [CanvasNode], target_id: usize, row_id: usize) -> bool {
        for node in nodes.iter_mut() {
            if node.id == target_id {
                let was_free = node.free_pos;
                let ox = node.offset_x;
                let oy = node.offset_y;
                let mut inner = node.clone();
                inner.free_pos = false;
                inner.offset_x = 0.0;
                inner.offset_y = 0.0;
                let mut row = CanvasNode::new(
                    row_id,
                    WidgetNode::Horizontal {
                        children: vec![inner],
                    },
                );
                row.free_pos = was_free;
                row.offset_x = ox;
                row.offset_y = oy;
                *node = row;
                return true;
            }
            if let Some(children) = node.widget.children_mut() {
                if Self::wrap_node_in_horizontal(children, target_id, row_id) {
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn render_preview_node(
        node: &CanvasNode,
        ui: &mut egui::Ui,
        bus: &mut DataBus,
        assets: &[AssetEntry],
        textures: &mut HashMap<String, egui::TextureHandle>,
        log: &mut String,
        selected_id: Option<usize>,
        edit_mode: bool,
        rects: &mut Vec<(usize, egui::Rect, bool)>,
    ) {
        let is_container = node.widget.children().is_some();
        if node.offset_y > 0.01 {
            ui.add_space(node.offset_y);
        }
        // Measure ONLY the widget rect itself (not leading add_space) so the blue selection box never stretches!
        let mut widget_rect = egui::Rect::NOTHING;
        if node.offset_x > 0.01 {
            ui.horizontal(|ui| {
                ui.add_space(node.offset_x);
                let inner = ui.vertical(|ui| {
                    Self::render_preview_widget_inner(
                        node,
                        ui,
                        bus,
                        assets,
                        textures,
                        log,
                        selected_id,
                        edit_mode,
                        rects,
                    );
                });
                widget_rect = inner.response.rect;
            });
        } else {
            let inner = ui.scope(|ui| {
                Self::render_preview_widget_inner(
                    node,
                    ui,
                    bus,
                    assets,
                    textures,
                    log,
                    selected_id,
                    edit_mode,
                    rects,
                );
            });
            widget_rect = inner.response.rect;
        }

        rects.push((node.id, widget_rect, is_container));
        if edit_mode && selected_id == Some(node.id) {
            ui.painter().rect_stroke(
                widget_rect.expand(2.0),
                4.0,
                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(88, 166, 255)),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_preview_widget_inner(
        node: &CanvasNode,
        ui: &mut egui::Ui,
        bus: &mut DataBus,
        assets: &[AssetEntry],
        textures: &mut HashMap<String, egui::TextureHandle>,
        log: &mut String,
        selected_id: Option<usize>,
        edit_mode: bool,
        rects: &mut Vec<(usize, egui::Rect, bool)>,
    ) {
        if node.text_color.is_some() || node.bg_color.is_some() {
            ui.scope(|ui| {
                if let Some([r, g, b]) = node.text_color {
                    let c = egui::Color32::from_rgb(r, g, b);
                    ui.visuals_mut().override_text_color = Some(c);
                    ui.visuals_mut().widgets.noninteractive.fg_stroke.color = c;
                    ui.visuals_mut().widgets.inactive.fg_stroke.color = c;
                }
                if let Some([r, g, b]) = node.bg_color {
                    let bg = egui::Color32::from_rgb(r, g, b);
                    let bg_h = egui::Color32::from_rgb(
                        r.saturating_add(20),
                        g.saturating_add(20),
                        b.saturating_add(20),
                    );
                    ui.visuals_mut().widgets.inactive.bg_fill = bg;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = bg;
                    ui.visuals_mut().widgets.hovered.bg_fill = bg_h;
                    ui.visuals_mut().widgets.hovered.weak_bg_fill = bg_h;
                    ui.visuals_mut().widgets.active.bg_fill = bg_h;
                    ui.visuals_mut().widgets.active.weak_bg_fill = bg_h;
                }
                Self::render_preview_widget_body(
                    node,
                    ui,
                    bus,
                    assets,
                    textures,
                    log,
                    selected_id,
                    edit_mode,
                    rects,
                );
            });
        } else {
            Self::render_preview_widget_body(
                node,
                ui,
                bus,
                assets,
                textures,
                log,
                selected_id,
                edit_mode,
                rects,
            );
        }
    }

    fn build_styled_layout_job(
        ui: &egui::Ui,
        text: &str,
        style: &TextStyleSpec,
        default_size: f32,
        monospace: bool,
        wrap_width: f32,
    ) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap_width.max(24.0);
        // Keep job.halign = LEFT (setting Center/RIGHT on LayoutJob uses negative X offsets in egui);
        // alignment is handled by TextEdit::horizontal_align and ui.with_layout instead.
        job.halign = egui::Align::LEFT;
        if style.align == TextAlign::Justify {
            job.justify = true;
        }
        let base_size = if style.font_size > 1.0 {
            style.font_size
        } else {
            default_size
        };
        let (final_size, valign) = match style.script {
            TextScript::Normal => (base_size, egui::Align::Center),
            TextScript::Superscript => ((base_size * 0.72).max(8.0), egui::Align::TOP),
            TextScript::Subscript => ((base_size * 0.72).max(8.0), egui::Align::BOTTOM),
        };
        let size = if style.bold && style.script == TextScript::Normal {
            final_size + 0.8
        } else {
            final_size
        };
        let family = if monospace {
            egui::FontFamily::Monospace
        } else {
            egui::FontFamily::Proportional
        };
        let color = if style.bold {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let format = egui::TextFormat {
            font_id: egui::FontId::new(size, family),
            color,
            italics: style.italic,
            underline: if style.underline {
                egui::Stroke::new(1.0_f32, color)
            } else {
                egui::Stroke::NONE
            },
            valign,
            ..Default::default()
        };
        job.append(text, 0.0, format);
        job
    }

    #[allow(clippy::too_many_arguments)]
    fn render_preview_widget_body(
        node: &CanvasNode,
        ui: &mut egui::Ui,
        bus: &mut DataBus,
        assets: &[AssetEntry],
        textures: &mut HashMap<String, egui::TextureHandle>,
        log: &mut String,
        selected_id: Option<usize>,
        edit_mode: bool,
        rects: &mut Vec<(usize, egui::Rect, bool)>,
    ) {
        match &node.widget {
            WidgetNode::Horizontal { children } => {
                if ui.available_width() < 260.0 {
                    ui.horizontal_wrapped(|ui| {
                        for child in children {
                            Self::render_preview_node(
                                child,
                                ui,
                                bus,
                                assets,
                                textures,
                                log,
                                selected_id,
                                edit_mode,
                                rects,
                            );
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        for child in children {
                            Self::render_preview_node(
                                child,
                                ui,
                                bus,
                                assets,
                                textures,
                                log,
                                selected_id,
                                edit_mode,
                                rects,
                            );
                        }
                    });
                }
            }
            WidgetNode::Vertical { children } => {
                ui.vertical(|ui| {
                    for child in children {
                        Self::render_preview_node(
                            child,
                            ui,
                            bus,
                            assets,
                            textures,
                            log,
                            selected_id,
                            edit_mode,
                            rects,
                        );
                    }
                });
            }
            WidgetNode::ScrollArea {
                id,
                vertical,
                horizontal,
                max_height,
                children,
            } => {
                let mut scroll = egui::ScrollArea::new([*horizontal, *vertical])
                    .id_salt(format!("preview_scroll_{}_{}", node.id, id));
                if *max_height > 0.0 {
                    scroll = scroll.max_height(*max_height);
                }
                scroll.show(ui, |ui| {
                    for child in children {
                        Self::render_preview_node(
                            child,
                            ui,
                            bus,
                            assets,
                            textures,
                            log,
                            selected_id,
                            edit_mode,
                            rects,
                        );
                    }
                });
            }
            WidgetNode::Grid {
                id,
                num_columns,
                striped,
                children,
            } => {
                let cols = (*num_columns).max(1);
                egui::Grid::new(format!("preview_grid_{}_{}", node.id, id))
                    .num_columns(cols)
                    .striped(*striped)
                    .show(ui, |ui| {
                        for (idx, child) in children.iter().enumerate() {
                            Self::render_preview_node(
                                child,
                                ui,
                                bus,
                                assets,
                                textures,
                                log,
                                selected_id,
                                edit_mode,
                                rects,
                            );
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                        if !children.is_empty() && children.len() % cols != 0 {
                            ui.end_row();
                        }
                    });
            }
            WidgetNode::GridRow12 { gap, children, .. } => {
                let avail_rect = ui.available_rect_before_wrap();
                let avail_w = (avail_rect.width() - 2.0).max(60.0);
                let col_w = ((avail_w - *gap * 11.0) / 12.0).max(4.0);

                // Pack children into wrapped 12-column rows
                let mut rows: Vec<Vec<&CanvasNode>> = Vec::new();
                let mut cur_row: Vec<&CanvasNode> = Vec::new();
                let mut used: u8 = 0;
                for child in children {
                    let span = child.col_span.clamp(1, 12);
                    if used > 0 && used + span > 12 {
                        rows.push(cur_row);
                        cur_row = Vec::new();
                        used = 0;
                    }
                    cur_row.push(child);
                    used += span;
                }
                if !cur_row.is_empty() {
                    rows.push(cur_row);
                }

                ui.vertical(|ui| {
                    ui.set_max_width(avail_w);
                    if rows.is_empty() {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_max_width((avail_w - 16.0).max(60.0));
                            ui.label(
                                egui::RichText::new(
                                    "12-Column Grid — keep selected and add widgets (set Col Span 1–12 in Inspector)",
                                )
                                .small()
                                .italics(),
                            );
                        });
                    } else {
                        for row in rows {
                            ui.horizontal_top(|ui| {
                                ui.set_max_width(avail_w);
                                ui.spacing_mut().item_spacing.x = *gap;
                                for child in row {
                                    let span = child.col_span.clamp(1, 12) as f32;
                                    let cell_w = (col_w * span + *gap * (span - 1.0)).max(24.0);
                                    let cell_min = ui.cursor().min;
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(cell_w, 0.0),
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.set_width(cell_w);
                                            ui.set_max_width(cell_w);
                                            // Hard right boundary clip so nothing ever overshoots under the Inspector
                                            let cell_clip = egui::Rect::from_min_max(
                                                cell_min,
                                                egui::pos2(
                                                    (cell_min.x + cell_w).min(avail_rect.right()),
                                                    avail_rect.bottom(),
                                                ),
                                            );
                                            ui.set_clip_rect(ui.clip_rect().intersect(cell_clip));
                                            ui.style_mut().spacing.text_edit_width =
                                                (cell_w - 72.0).clamp(36.0, 200.0);
                                            ui.style_mut().spacing.slider_width =
                                                (cell_w - 92.0).clamp(36.0, 150.0);
                                            ui.style_mut().spacing.interact_size.x = 24.0;
                                            Self::render_preview_node(
                                                child,
                                                ui,
                                                bus,
                                                assets,
                                                textures,
                                                log,
                                                selected_id,
                                                edit_mode,
                                                rects,
                                            );
                                        },
                                    );
                                }
                            });
                            ui.add_space(*gap);
                        }
                    }
                });
            }
            WidgetNode::SplitView {
                vertical_split,
                ratio,
                gap,
                show_guides,
                children,
                ..
            } => {
                let avail_rect = ui.available_rect_before_wrap();
                let avail_w = avail_rect.width().max(160.0);
                let avail_h = avail_rect.height().max(260.0);
                let r = ratio.clamp(0.15, 0.85);

                let draw_pane_12_guides =
                    |painter: &egui::Painter, pane_rect: egui::Rect, col_gap: f32| {
                        let col_w = ((pane_rect.width() - col_gap * 11.0) / 12.0).max(4.0);
                        let guide_fill = egui::Color32::from_rgba_unmultiplied(60, 64, 72, 24);
                        let guide_stroke = egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgba_unmultiplied(84, 90, 100, 44),
                        );
                        for col in 0..12 {
                            let x = pane_rect.left() + col as f32 * (col_w + col_gap);
                            let col_rect = egui::Rect::from_min_size(
                                egui::pos2(x, pane_rect.top()),
                                egui::vec2(col_w, pane_rect.height()),
                            );
                            painter.rect(col_rect, 2.0, guide_fill, guide_stroke);
                        }
                    };

                if *vertical_split {
                    let pane_a_w = ((avail_w - *gap) * r).max(60.0);
                    let pane_b_w = (avail_w - *gap - pane_a_w).max(60.0);

                    if edit_mode && *show_guides {
                        let rect_a = egui::Rect::from_min_size(
                            avail_rect.min,
                            egui::vec2(pane_a_w, avail_h),
                        );
                        let rect_b = egui::Rect::from_min_size(
                            egui::pos2(avail_rect.left() + pane_a_w + *gap, avail_rect.top()),
                            egui::vec2(pane_b_w, avail_h),
                        );
                        draw_pane_12_guides(ui.painter(), rect_a, 6.0);
                        draw_pane_12_guides(ui.painter(), rect_b, 6.0);
                        // Center split divider line
                        let div_x = avail_rect.left() + pane_a_w + *gap * 0.5;
                        ui.painter().line_segment(
                            [
                                egui::pos2(div_x, avail_rect.top()),
                                egui::pos2(div_x, avail_rect.top() + avail_h),
                            ],
                            egui::Stroke::new(
                                1.5_f32,
                                egui::Color32::from_rgba_unmultiplied(120, 130, 148, 120),
                            ),
                        );
                    }

                    ui.horizontal_top(|ui| {
                        ui.set_max_width(avail_w);
                        ui.spacing_mut().item_spacing.x = *gap;
                        for (idx, pane_w) in [(0usize, pane_a_w), (1usize, pane_b_w)] {
                            if let Some(child) = children.get(idx) {
                                let pane_min = ui.cursor().min;
                                ui.allocate_ui_with_layout(
                                    egui::vec2(pane_w, 0.0),
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.set_width(pane_w);
                                        ui.set_max_width(pane_w);
                                        let clip = egui::Rect::from_min_max(
                                            pane_min,
                                            egui::pos2(
                                                (pane_min.x + pane_w).min(avail_rect.right()),
                                                avail_rect.bottom(),
                                            ),
                                        );
                                        ui.set_clip_rect(ui.clip_rect().intersect(clip));
                                        Self::render_preview_node(
                                            child,
                                            ui,
                                            bus,
                                            assets,
                                            textures,
                                            log,
                                            selected_id,
                                            edit_mode,
                                            rects,
                                        );
                                    },
                                );
                            }
                        }
                    });
                } else {
                    let pane_a_h = ((avail_h - *gap) * r).max(80.0);
                    let pane_b_h = (avail_h - *gap - pane_a_h).max(80.0);

                    if edit_mode && *show_guides {
                        let rect_a = egui::Rect::from_min_size(
                            avail_rect.min,
                            egui::vec2(avail_w, pane_a_h),
                        );
                        let rect_b = egui::Rect::from_min_size(
                            egui::pos2(avail_rect.left(), avail_rect.top() + pane_a_h + *gap),
                            egui::vec2(avail_w, pane_b_h),
                        );
                        draw_pane_12_guides(ui.painter(), rect_a, 8.0);
                        draw_pane_12_guides(ui.painter(), rect_b, 8.0);
                    }

                    ui.vertical(|ui| {
                        ui.set_max_width(avail_w);
                        if let Some(first) = children.first() {
                            ui.allocate_ui_with_layout(
                                egui::vec2(avail_w, pane_a_h),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_width(avail_w);
                                    ui.set_max_width(avail_w);
                                    Self::render_preview_node(
                                        first,
                                        ui,
                                        bus,
                                        assets,
                                        textures,
                                        log,
                                        selected_id,
                                        edit_mode,
                                        rects,
                                    );
                                },
                            );
                        }
                        ui.add_space(*gap * 0.5);
                        ui.separator();
                        ui.add_space(*gap * 0.5);
                        if let Some(second) = children.get(1) {
                            ui.allocate_ui_with_layout(
                                egui::vec2(avail_w, pane_b_h),
                                egui::Layout::top_down(egui::Align::LEFT),
                                |ui| {
                                    ui.set_width(avail_w);
                                    ui.set_max_width(avail_w);
                                    Self::render_preview_node(
                                        second,
                                        ui,
                                        bus,
                                        assets,
                                        textures,
                                        log,
                                        selected_id,
                                        edit_mode,
                                        rects,
                                    );
                                },
                            );
                        }
                    });
                }
            }
            WidgetNode::CollapsingHeader {
                title,
                default_open,
                children,
            } => {
                egui::CollapsingHeader::new(title)
                    .id_salt(format!("preview_collapse_{}", node.id))
                    .default_open(*default_open)
                    .show(ui, |ui| {
                        for child in children {
                            Self::render_preview_node(
                                child,
                                ui,
                                bus,
                                assets,
                                textures,
                                log,
                                selected_id,
                                edit_mode,
                                rects,
                            );
                        }
                    });
            }
            WidgetNode::Heading { text } => {
                if node.text_style.is_custom() {
                    let wrap_w = ui.available_width().max(40.0);
                    let job = Self::build_styled_layout_job(
                        ui,
                        text,
                        &node.text_style,
                        18.0,
                        false,
                        wrap_w,
                    );
                    let layout = match node.text_style.align {
                        TextAlign::Left => egui::Layout::top_down(egui::Align::LEFT),
                        TextAlign::Center => egui::Layout::top_down(egui::Align::Center),
                        TextAlign::Right => egui::Layout::top_down(egui::Align::RIGHT),
                        TextAlign::Justify => egui::Layout::top_down_justified(egui::Align::LEFT),
                    };
                    ui.with_layout(layout, |ui| {
                        ui.add(egui::Label::new(job).wrap());
                    });
                } else {
                    ui.heading(text);
                }
            }
            WidgetNode::Button { label, action_fn } => {
                let mut btn = if node.text_style.is_custom() {
                    let job = Self::build_styled_layout_job(
                        ui,
                        label,
                        &node.text_style,
                        14.0,
                        false,
                        f32::INFINITY,
                    );
                    egui::Button::new(job)
                } else {
                    egui::Button::new(label)
                };
                if node.free_pos && node.width > 1.0 {
                    btn = btn.min_size(egui::vec2(node.width, node.height.max(0.0)));
                }
                if ui.add(btn).clicked() {
                    bus.emit(action_fn);
                    *log = format!("Preview: bus.emit({:?})", action_fn);
                }
            }
            WidgetNode::Switch { label, state_var } => {
                let val = bus.bools.entry(state_var.clone()).or_insert(false);
                if ui.checkbox(val, label).changed() {
                    *log = format!("Preview: bus.bools[{:?}] = {}", state_var, *val);
                }
            }
            WidgetNode::TextInput {
                label,
                state_var,
                hint,
                multiline,
                code_editor,
            } => {
                let style_spec = node.text_style.clone();
                let custom_style = style_spec.is_custom();
                let is_mono = *code_editor;
                let node_h = node.height;
                let mut draw_edit = |ui: &mut egui::Ui| {
                    let val = bus.strings.entry(state_var.clone()).or_default();
                    let avail = ui.available_width();
                    let edit_w = if *multiline {
                        (avail - 4.0).max(50.0)
                    } else if node.free_pos {
                        (avail - 4.0).max(48.0)
                    } else {
                        (avail - 38.0).clamp(48.0, 180.0)
                    };
                    let mut layouter = |ui: &egui::Ui, string: &str, wrap_width: f32| {
                        let job = Self::build_styled_layout_job(
                            ui,
                            string,
                            &style_spec,
                            14.0,
                            is_mono,
                            wrap_width,
                        );
                        ui.fonts(|f| f.layout_job(job))
                    };
                    let mut edit = if *multiline {
                        let mut te = egui::TextEdit::multiline(val).desired_width(edit_w);
                        if node_h > 24.0 {
                            let h = if label.is_empty() {
                                node_h
                            } else {
                                (node_h - 22.0).max(28.0)
                            };
                            te = te.min_size(egui::vec2(edit_w, h));
                        }
                        te
                    } else {
                        egui::TextEdit::singleline(val).desired_width(edit_w)
                    };
                    if *code_editor {
                        edit = edit.code_editor();
                    }
                    if !hint.is_empty() {
                        edit = edit.hint_text(hint);
                    }
                    let halign = match style_spec.align {
                        TextAlign::Left | TextAlign::Justify => egui::Align::LEFT,
                        TextAlign::Center => egui::Align::Center,
                        TextAlign::Right => egui::Align::RIGHT,
                    };
                    edit = edit.horizontal_align(halign);
                    if custom_style {
                        edit = edit.layouter(&mut layouter);
                    }
                    // Disable text interaction in Arrange mode so dragging moves the widget;
                    // in Test mode left-drag selects text and right-click opens Cut/Copy/Paste/Select All.
                    edit = edit.interactive(!edit_mode);
                    let out = edit.show(ui);
                    if !edit_mode {
                        crate::ai_assistant::attach_text_context_menu(ui, &out, val, true);
                    }
                    if out.response.changed() {
                        *log = format!("Preview: bus.strings[{:?}] = {:?}", state_var, val);
                    }
                };
                if *multiline {
                    if !label.is_empty() {
                        ui.label(label);
                    }
                    draw_edit(ui);
                } else {
                    ui.horizontal(|ui| {
                        if !label.is_empty() {
                            ui.label(label);
                        }
                        draw_edit(ui);
                    });
                }
            }
            WidgetNode::Slider {
                label,
                state_var,
                min,
                max,
            } => {
                let (lo, hi) = if min <= max { (*min, *max) } else { (*max, *min) };
                let val = bus.floats.entry(state_var.clone()).or_insert(lo);
                let slider = if label.is_empty() {
                    egui::Slider::new(val, lo..=hi)
                } else {
                    egui::Slider::new(val, lo..=hi).text(label)
                };
                if ui.add(slider).changed() {
                    *log = format!("Preview: bus.floats[{:?}] = {:.2}", state_var, *val);
                }
            }
            WidgetNode::ComboBox {
                label,
                state_var,
                options,
            } => {
                let selected_idx = bus.usizes.entry(state_var.clone()).or_insert(0);
                if !options.is_empty() && *selected_idx >= options.len() {
                    *selected_idx = 0;
                }
                let selected_text = options
                    .get(*selected_idx)
                    .map(|s| s.as_str())
                    .unwrap_or("(empty)");
                egui::ComboBox::from_id_salt(format!("preview_combo_{}", node.id))
                    .selected_text(selected_text)
                    .show_ui(ui, |ui| {
                        for (idx, opt) in options.iter().enumerate() {
                            if ui.selectable_value(selected_idx, idx, opt).clicked() {
                                *log = format!(
                                    "Preview: bus.usizes[{:?}] = {} ({:?})",
                                    state_var, idx, opt
                                );
                            }
                        }
                    });
                if !label.is_empty() {
                    ui.label(label);
                }
            }
            WidgetNode::Image {
                asset_id,
                max_width,
                max_height,
                rounding,
            } => {
                if let Some(asset) = assets.iter().find(|a| &a.id == asset_id) {
                    if let Some(tex_id) = Self::load_preview_texture(ui.ctx(), asset, textures) {
                        let size = textures
                            .get(&asset.source_path)
                            .map(|t| t.size_vec2())
                            .unwrap_or(egui::vec2(160.0, 100.0));
                        let mut img = egui::Image::new((tex_id, size));
                        if *max_width > 0.0 {
                            img = img.max_width(*max_width);
                        }
                        if *max_height > 0.0 {
                            img = img.max_height(*max_height);
                        }
                        if *rounding > 0.0 {
                            img = img.rounding(egui::Rounding::same(*rounding));
                        }
                        ui.add(img);
                    } else {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.label(format!("🖼 {} ({})", asset.id, asset.file_name));
                        });
                    }
                } else {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "🖼 Image placeholder (assign an asset in Inspector: {:?})",
                                asset_id
                            ))
                            .small()
                            .italics(),
                        );
                    });
                }
            }
            WidgetNode::ListView {
                label,
                items_var,
                selected_var,
                on_select_event,
                max_height,
            } => {
                if !label.is_empty() {
                    ui.strong(label);
                }
                let raw_items = bus.strings.get(items_var).cloned().unwrap_or_default();
                let current_sel = bus.strings.get(selected_var).cloned().unwrap_or_default();
                let mut clicked_item: Option<String> = None;
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(format!("preview_listview_{}", node.id))
                        .max_height((*max_height).max(80.0))
                        .show(ui, |ui| {
                            let lines: Vec<&str> = raw_items
                                .lines()
                                .filter(|l| !l.trim().is_empty())
                                .collect();
                            if lines.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "(Empty list — bound to {:?})",
                                        items_var
                                    ))
                                    .small()
                                    .italics(),
                                );
                            } else {
                                for line in lines {
                                    if ui.selectable_label(current_sel == line, line).clicked() {
                                        clicked_item = Some(line.to_owned());
                                    }
                                }
                            }
                        });
                });
                if let Some(item) = clicked_item {
                    bus.strings.insert(selected_var.clone(), item.clone());
                    if !on_select_event.trim().is_empty() {
                        bus.emit(on_select_event);
                    }
                    *log = format!("Preview: selected {:?} (emit {:?})", item, on_select_event);
                }
            }
            WidgetNode::Canvas {
                commands_var,
                click_event,
                height,
                show_grid,
                ..
            } => {
                let (response, painter) = ui.allocate_painter(
                    egui::vec2(ui.available_width().max(220.0), (*height).max(120.0)),
                    egui::Sense::click_and_drag(),
                );
                let rect = response.rect;
                painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(16, 18, 24));
                if *show_grid {
                    let grid_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(32, 36, 48));
                    let mut gx = rect.left();
                    while gx < rect.right() {
                        painter.line_segment(
                            [egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())],
                            grid_stroke,
                        );
                        gx += 24.0;
                    }
                    let mut gy = rect.top();
                    while gy < rect.bottom() {
                        painter.line_segment(
                            [egui::pos2(rect.left(), gy), egui::pos2(rect.right(), gy)],
                            grid_stroke,
                        );
                        gy += 24.0;
                    }
                }
                let cmds = bus.strings.get(commands_var).cloned().unwrap_or_default();
                for line in cmds.lines() {
                    let p: Vec<&str> = line.split_whitespace().collect();
                    if p.is_empty() {
                        continue;
                    }
                    match p[0] {
                        "rect" if p.len() >= 8 => {
                            if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(r), Ok(g), Ok(b)) = (
                                p[1].parse::<f32>(),
                                p[2].parse::<f32>(),
                                p[3].parse::<f32>(),
                                p[4].parse::<f32>(),
                                p[5].parse::<u8>(),
                                p[6].parse::<u8>(),
                                p[7].parse::<u8>(),
                            ) {
                                painter.rect_filled(
                                    egui::Rect::from_min_size(
                                        rect.min + egui::vec2(x, y),
                                        egui::vec2(w, h),
                                    ),
                                    3.0,
                                    egui::Color32::from_rgb(r, g, b),
                                );
                            }
                        }
                        "circle" if p.len() >= 7 => {
                            if let (Ok(x), Ok(y), Ok(rad), Ok(r), Ok(g), Ok(b)) = (
                                p[1].parse::<f32>(),
                                p[2].parse::<f32>(),
                                p[3].parse::<f32>(),
                                p[4].parse::<u8>(),
                                p[5].parse::<u8>(),
                                p[6].parse::<u8>(),
                            ) {
                                painter.circle_filled(
                                    rect.min + egui::vec2(x, y),
                                    rad,
                                    egui::Color32::from_rgb(r, g, b),
                                );
                            }
                        }
                        "line" if p.len() >= 8 => {
                            if let (Ok(x1), Ok(y1), Ok(x2), Ok(y2), Ok(r), Ok(g), Ok(b)) = (
                                p[1].parse::<f32>(),
                                p[2].parse::<f32>(),
                                p[3].parse::<f32>(),
                                p[4].parse::<f32>(),
                                p[5].parse::<u8>(),
                                p[6].parse::<u8>(),
                                p[7].parse::<u8>(),
                            ) {
                                painter.line_segment(
                                    [
                                        rect.min + egui::vec2(x1, y1),
                                        rect.min + egui::vec2(x2, y2),
                                    ],
                                    egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(r, g, b)),
                                );
                            }
                        }
                        "text" if p.len() >= 4 => {
                            if let (Ok(x), Ok(y)) = (p[1].parse::<f32>(), p[2].parse::<f32>()) {
                                painter.text(
                                    rect.min + egui::vec2(x, y),
                                    egui::Align2::LEFT_TOP,
                                    p[3..].join(" "),
                                    egui::FontId::proportional(14.0),
                                    egui::Color32::WHITE,
                                );
                            }
                        }
                        "ctext" if p.len() >= 7 => {
                            if let (Ok(x), Ok(y), Ok(r), Ok(g), Ok(b)) = (
                                p[1].parse::<f32>(),
                                p[2].parse::<f32>(),
                                p[3].parse::<u8>(),
                                p[4].parse::<u8>(),
                                p[5].parse::<u8>(),
                            ) {
                                painter.text(
                                    rect.min + egui::vec2(x, y),
                                    egui::Align2::LEFT_TOP,
                                    p[6..].join(" "),
                                    egui::FontId::proportional(15.0),
                                    egui::Color32::from_rgb(r, g, b),
                                );
                            }
                        }
                        _ => {}
                    }
                }
                if response.clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let lx = pos.x - rect.left();
                        let ly = pos.y - rect.top();
                        bus.floats.insert("canvas.mouse_x".to_owned(), lx);
                        bus.floats.insert("canvas.mouse_y".to_owned(), ly);
                        if !click_event.trim().is_empty() {
                            bus.emit(click_event);
                        }
                        *log = format!(
                            "Preview: Canvas click ({:.0}, {:.0}) -> {:?}",
                            lx, ly, click_event
                        );
                    }
                }
            }
            WidgetNode::AnalogClock {
                tz_var,
                diameter,
                show_tz_control,
            } => {
                ui.vertical_centered(|ui| {
                    let dial_size = diameter.clamp(80.0, 480.0);
                    let (response, painter) =
                        ui.allocate_painter(egui::vec2(dial_size, dial_size), egui::Sense::hover());
                    let center = response.rect.center();
                    let radius = (dial_size * 0.445).max(24.0);
                    let scale = radius / 98.0;

                    let brass_dark = egui::Color32::from_rgb(92, 68, 34);
                    let brass_light = egui::Color32::from_rgb(196, 158, 86);
                    let dial_cream = egui::Color32::from_rgb(245, 235, 210);
                    let ink = egui::Color32::from_rgb(38, 28, 20);
                    let second_red = egui::Color32::from_rgb(168, 36, 32);

                    painter.circle_filled(center, radius + 9.0 * scale, brass_dark);
                    painter.circle_stroke(
                        center,
                        radius + 9.0 * scale,
                        egui::Stroke::new(2.0_f32, brass_light),
                    );
                    painter.circle_filled(center, radius + 3.0 * scale, brass_light);
                    painter.circle_filled(center, radius, dial_cream);
                    painter.circle_stroke(
                        center,
                        radius - 3.0 * scale,
                        egui::Stroke::new(1.0_f32, ink),
                    );
                    painter.circle_stroke(
                        center,
                        radius - 11.0 * scale,
                        egui::Stroke::new(0.8_f32, ink),
                    );

                    for i in 0..60 {
                        let angle = (i as f32 / 60.0) * std::f32::consts::TAU;
                        let dir = egui::vec2(angle.sin(), -angle.cos());
                        let is_major = i % 5 == 0;
                        let inner_r = if is_major {
                            radius - 11.0 * scale
                        } else {
                            radius - 7.5 * scale
                        };
                        let outer_r = radius - 3.5 * scale;
                        let stroke_w = if is_major { 2.0_f32 } else { 0.9_f32 };
                        painter.line_segment(
                            [center + dir * inner_r, center + dir * outer_r],
                            egui::Stroke::new(stroke_w, ink),
                        );
                    }

                    let numerals = [
                        "XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI",
                    ];
                    for (i, &num) in numerals.iter().enumerate() {
                        let angle = (i as f32 / 12.0) * std::f32::consts::TAU;
                        let dir = egui::vec2(angle.sin(), -angle.cos());
                        let pos = center + dir * (radius - 24.0 * scale);
                        painter.text(
                            pos,
                            egui::Align2::CENTER_CENTER,
                            num,
                            egui::FontId::proportional((13.0 * scale).max(8.0)),
                            ink,
                        );
                    }

                    let now_secs = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs_f64())
                        .unwrap_or(0.0);
                    let tz_hours = *bus.floats.entry(tz_var.clone()).or_insert(0.0) as f64;
                    let local_secs = (now_secs + tz_hours * 3600.0).rem_euclid(43200.0);
                    let secs = local_secs % 60.0;
                    let mins = (local_secs / 60.0) % 60.0;
                    let hours = (local_secs / 3600.0) % 12.0;

                    let sec_angle = (secs / 60.0) as f32 * std::f32::consts::TAU;
                    let min_angle = (mins / 60.0) as f32 * std::f32::consts::TAU;
                    let hour_angle = (hours / 12.0) as f32 * std::f32::consts::TAU;

                    let draw_tapered_hand = |angle: f32,
                                             length: f32,
                                             tail: f32,
                                             half_width: f32,
                                             color: egui::Color32| {
                        let dir = egui::vec2(angle.sin(), -angle.cos());
                        let perp = egui::vec2(angle.cos(), angle.sin());
                        let pts = vec![
                            center - dir * tail,
                            center + dir * (length * 0.18) + perp * half_width,
                            center + dir * length,
                            center + dir * (length * 0.18) - perp * half_width,
                        ];
                        painter.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
                    };

                    draw_tapered_hand(hour_angle, radius * 0.52, 12.0 * scale, 4.2 * scale, ink);
                    draw_tapered_hand(min_angle, radius * 0.76, 15.0 * scale, 2.8 * scale, ink);

                    let sec_dir = egui::vec2(sec_angle.sin(), -sec_angle.cos());
                    painter.line_segment(
                        [
                            center - sec_dir * (18.0 * scale),
                            center + sec_dir * (radius * 0.84),
                        ],
                        egui::Stroke::new(1.4_f32, second_red),
                    );
                    painter.circle_filled(center - sec_dir * (14.0 * scale), 3.0 * scale, second_red);
                    painter.circle_filled(center, 5.0 * scale, brass_dark);
                    painter.circle_filled(center, 2.5 * scale, brass_light);

                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(50));

                    if *show_tz_control {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("UTC Offset (h):");
                            let tz = bus.floats.entry(tz_var.clone()).or_insert(0.0);
                            ui.add(egui::DragValue::new(tz).range(-12.0..=14.0).speed(0.5));
                        });
                    }
                });
            }
            WidgetNode::TopMenuBar { .. }
            | WidgetNode::BottomBar { .. }
            | WidgetNode::SidePanel { .. }
            | WidgetNode::Window { .. } => {}
        }
    }

    // --- Hierarchy Tree & Inspector ---

}
