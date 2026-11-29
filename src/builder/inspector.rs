use super::*;

impl VisualBuilderApp {
    fn hierarchy_icon_button(
        ui: &mut egui::Ui,
        enabled: bool,
        tex: Option<&egui::TextureHandle>,
        fallback: &str,
        tooltip: &str,
        is_danger: bool,
    ) -> bool {
        let Some(tex) = tex else {
            return ui
                .add_enabled(enabled, egui::Button::new(fallback).small())
                .on_hover_text(tooltip)
                .clicked();
        };
        let size = egui::vec2(18.0, 18.0);
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, resp) = ui.allocate_exact_size(size, sense);
        let hovered = enabled && resp.hovered();
        let active = enabled && resp.is_pointer_button_down_on();
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let (bg, border) = if is_danger {
                (
                    egui::Color32::from_rgba_unmultiplied(248, 81, 73, if active { 95 } else { 55 }),
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(248, 81, 73, 180)),
                )
            } else {
                (
                    egui::Color32::from_rgba_unmultiplied(88, 166, 255, if active { 90 } else { 50 }),
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(88, 166, 255, 160)),
                )
            };
            ui.painter().rect(rect, 4.0, bg, border);
        }
        let tint = if !enabled {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 65)
        } else if hovered && is_danger {
            egui::Color32::from_rgb(255, 130, 122)
        } else if hovered {
            egui::Color32::WHITE
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 205)
        };
        let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(13.0, 13.0));
        egui::Image::new(tex).tint(tint).paint_at(ui, icon_rect);
        let resp = resp.on_hover_text(tooltip);
        enabled && resp.clicked()
    }

    pub(super) fn toggle_multi_select(&mut self, id: usize) {
        if self.multi_selected.is_empty() {
            if let Some(prev) = self.selected_id {
                if prev != id {
                    self.multi_selected.push(prev);
                }
            }
            self.multi_selected.push(id);
            self.selected_id = Some(id);
        } else if let Some(pos) = self.multi_selected.iter().position(|&x| x == id) {
            self.multi_selected.remove(pos);
            if self.selected_id == Some(id) {
                self.selected_id = self.multi_selected.last().copied();
            }
            if self.multi_selected.len() <= 1 {
                self.multi_selected.clear();
            }
        } else {
            self.multi_selected.push(id);
            self.selected_id = Some(id);
        }
    }

    fn node_visual_size(&self, node: &CanvasNode) -> (f32, f32) {
        let measured = self
            .canvas_rects
            .iter()
            .find(|(id, _, _)| *id == node.id)
            .map(|(_, r, _)| (r.width(), r.height()));
        let w = if node.width > 1.0 {
            node.width
        } else {
            measured.map(|m| m.0).unwrap_or(100.0)
        };
        let h = if node.height > 1.0 {
            node.height
        } else {
            measured.map(|m| m.1).unwrap_or(28.0)
        };
        (w.max(16.0), h.max(16.0))
    }

    fn align_multi_selected(&mut self, mode: AlignMode) {
        let ids: Vec<usize> = self
            .multi_selected
            .iter()
            .copied()
            .filter(|id| {
                self.nodes
                    .iter()
                    .any(|n| n.id == *id && !n.widget.is_root_only() && n.free_pos)
            })
            .collect();
        if ids.len() < 2 {
            self.preview_log =
                "Select 2+ freeform widgets (Shift+Click) to align or distribute.".to_owned();
            return;
        }

        // Snapshot geometry before mutating
        let items: Vec<(usize, f32, f32, f32, f32)> = ids
            .iter()
            .filter_map(|&id| {
                self.nodes.iter().find(|n| n.id == id).map(|n| {
                    let (w, h) = self.node_visual_size(n);
                    (id, n.offset_x, n.offset_y, w, h)
                })
            })
            .collect();

        if items.len() < 2 {
            return;
        }

        self.push_undo();

        let min_x = items.iter().map(|i| i.1).fold(f32::INFINITY, f32::min);
        let min_y = items.iter().map(|i| i.2).fold(f32::INFINITY, f32::min);
        let max_r = items
            .iter()
            .map(|i| i.1 + i.3)
            .fold(f32::NEG_INFINITY, f32::max);
        let max_b = items
            .iter()
            .map(|i| i.2 + i.4)
            .fold(f32::NEG_INFINITY, f32::max);
        let mid_x = (min_x + max_r) * 0.5;
        let mid_y = (min_y + max_b) * 0.5;

        match mode {
            AlignMode::Left => {
                for (id, _, _, _, _) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == *id) {
                        n.offset_x = min_x.max(0.0).round();
                    }
                }
                self.preview_log = format!("Aligned {} widgets to Left ({:.0}px).", items.len(), min_x);
            }
            AlignMode::Right => {
                for &(id, _, _, w, _) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        n.offset_x = (max_r - w).max(0.0).round();
                    }
                }
                self.preview_log = format!("Aligned {} widgets to Right.", items.len());
            }
            AlignMode::Top => {
                for (id, _, _, _, _) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == *id) {
                        n.offset_y = min_y.max(0.0).round();
                    }
                }
                self.preview_log = format!("Aligned {} widgets to Top ({:.0}px).", items.len(), min_y);
            }
            AlignMode::Bottom => {
                for &(id, _, _, _, h) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        n.offset_y = (max_b - h).max(0.0).round();
                    }
                }
                self.preview_log = format!("Aligned {} widgets to Bottom.", items.len());
            }
            AlignMode::CenterH => {
                for &(id, _, _, w, _) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        n.offset_x = (mid_x - w * 0.5).max(0.0).round();
                    }
                }
                self.preview_log = format!("Centered {} widgets horizontally.", items.len());
            }
            AlignMode::CenterV => {
                for &(id, _, _, _, h) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        n.offset_y = (mid_y - h * 0.5).max(0.0).round();
                    }
                }
                self.preview_log = format!("Centered {} widgets vertically.", items.len());
            }
            AlignMode::DistributeH => {
                let mut sorted = items.clone();
                sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                let total_w: f32 = sorted.iter().map(|i| i.3).sum();
                let span = (max_r - min_x).max(total_w);
                let gap = if sorted.len() == 2 {
                    8.0
                } else {
                    ((span - total_w) / (sorted.len() - 1) as f32).max(4.0)
                };
                let mut cur_x = min_x;
                for (id, _, _, w, _) in sorted {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        n.offset_x = cur_x.max(0.0).round();
                    }
                    cur_x += w + gap;
                }
                self.preview_log = format!("Distributed {} widgets horizontally.", items.len());
            }
            AlignMode::DistributeV => {
                let mut sorted = items.clone();
                sorted.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
                let total_h: f32 = sorted.iter().map(|i| i.4).sum();
                let span = (max_b - min_y).max(total_h);
                let gap = if sorted.len() == 2 {
                    8.0
                } else {
                    ((span - total_h) / (sorted.len() - 1) as f32).max(4.0)
                };
                let mut cur_y = min_y;
                for (id, _, _, _, h) in sorted {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                        n.offset_y = cur_y.max(0.0).round();
                    }
                    cur_y += h + gap;
                }
                self.preview_log = format!("Distributed {} widgets vertically.", items.len());
            }
            AlignMode::SameWidth => {
                let primary_w = self
                    .selected_id
                    .and_then(|sid| items.iter().find(|i| i.0 == sid).map(|i| i.3))
                    .unwrap_or(items[0].3);
                for (id, _, _, _, _) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == *id) {
                        n.width = primary_w.round();
                    }
                }
                self.preview_log =
                    format!("Matched width of {} widgets to {:.0}px.", items.len(), primary_w);
            }
            AlignMode::SameHeight => {
                let primary_h = self
                    .selected_id
                    .and_then(|sid| items.iter().find(|i| i.0 == sid).map(|i| i.4))
                    .unwrap_or(items[0].4);
                for (id, _, _, _, _) in &items {
                    if let Some(n) = self.nodes.iter_mut().find(|n| n.id == *id) {
                        n.height = primary_h.round();
                    }
                }
                self.preview_log =
                    format!("Matched height of {} widgets to {:.0}px.", items.len(), primary_h);
            }
        }
    }

    pub(super) fn render_tree_item(
        &mut self,
        ui: &mut egui::Ui,
        node: &CanvasNode,
        idx: usize,
        sibling_count: usize,
        action: &mut Option<TreeAction>,
    ) {
        let is_selected =
            self.selected_id == Some(node.id) || self.multi_selected.contains(&node.id);
        let is_container = node.widget.children().is_some();
        let icon_key = Self::widget_icon_key(&node.widget);
        ui.horizontal(|ui| {
            if let Some(tex) = self.studio_icons.get(icon_key) {
                ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(14.0, 14.0)));
            }
            let resp = ui
                .selectable_label(is_selected, node.display_name())
                .interact(egui::Sense::click_and_drag());
            if resp.clicked() {
                if ui.input(|i| i.modifiers.shift) {
                    self.toggle_multi_select(node.id);
                } else {
                    self.multi_selected.clear();
                    self.selected_id = Some(node.id);
                }
            }
            if resp.drag_started() {
                self.drag_node_id = Some(node.id);
                self.selected_id = Some(node.id);
            }
            if let Some(dragged_id) = self.drag_node_id {
                if dragged_id != node.id && resp.hovered() {
                    let rect = resp.rect;
                    let painter = ui.painter();
                    if is_container {
                        painter.rect_stroke(
                            rect.expand(1.0),
                            3.0,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                        );
                    } else {
                        let y = rect.bottom();
                        painter.line_segment(
                            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                            egui::Stroke::new(2.5_f32, egui::Color32::from_rgb(88, 166, 255)),
                        );
                    }
                    if ui.input(|i| i.pointer.any_released()) {
                        *action = Some(TreeAction::DropOnto {
                            dragged_id,
                            target_id: node.id,
                            into_container: is_container,
                            after: true,
                        });
                    }
                }
            }
            resp.context_menu(|ui| {
                if ui.button("📋 Duplicate").clicked() {
                    *action = Some(TreeAction::Duplicate(node.id));
                    ui.close_menu();
                }
                if ui.button("📦 Save Subtree as Prefab...").clicked() {
                    *action = Some(TreeAction::SaveAsPrefab(node.id));
                    ui.close_menu();
                }
                if ui.button("🗑 Delete").clicked() {
                    *action = Some(TreeAction::Delete(node.id));
                    ui.close_menu();
                }
            });

            if Self::hierarchy_icon_button(
                ui,
                idx > 0,
                self.studio_icons.get("move_up"),
                "^",
                "Move Up",
                false,
            ) {
                *action = Some(TreeAction::MoveUp(node.id));
            }

            if Self::hierarchy_icon_button(
                ui,
                idx + 1 < sibling_count,
                self.studio_icons.get("move_down"),
                "v",
                "Move Down",
                false,
            ) {
                *action = Some(TreeAction::MoveDown(node.id));
            }

            if Self::hierarchy_icon_button(
                ui,
                true,
                self.studio_icons.get("delete"),
                "x",
                "Delete",
                true,
            ) {
                *action = Some(TreeAction::Delete(node.id));
            }
        });

        if let Some(children) = node.widget.children() {
            ui.indent(node.id, |ui| {
                let count = children.len();
                for (child_idx, child) in children.iter().enumerate() {
                    self.render_tree_item(ui, child, child_idx, count, action);
                }
            });
        }
    }

    /// Renders a text input paired with a `▾ Keys` dropdown of DataBus keys from enabled modules.
    fn key_picker_ui(
        ui: &mut egui::Ui,
        value: &mut String,
        suggestions: &[String],
        id_salt: &str,
    ) {
        ui.horizontal(|ui| {
            ui.text_edit_singleline(value);
            if !suggestions.is_empty() {
                egui::ComboBox::from_id_salt(id_salt)
                    .selected_text("▾ Keys")
                    .width(90.0)
                    .show_ui(ui, |ui| {
                        for key in suggestions {
                            if ui.selectable_label(value == key, key).clicked() {
                                *value = key.clone();
                            }
                        }
                    });
            }
        });
    }

    pub(super) fn render_inspector(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Inspector");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.inspector_floating
                    && ui
                        .small_button("x")
                        .on_hover_text("Close Inspector (re-open from top bar)")
                        .clicked()
                {
                    self.show_inspector = false;
                }
                let float_lbl = if self.inspector_floating {
                    "Dock"
                } else {
                    "Float"
                };
                if ui
                    .small_button(float_lbl)
                    .on_hover_text("Switch between docked right panel and free-floating window")
                    .clicked()
                {
                    self.inspector_floating = !self.inspector_floating;
                }
            });
        });
        ui.separator();

        // Multi-Select Align & Distribute Toolbar (shown whenever 2+ widgets are Shift-selected)
        if self.multi_selected.len() >= 2 {
            let mut align_req: Option<AlignMode> = None;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(format!("Multi-Select ({})", self.multi_selected.len()));
                    if ui.small_button("Clear").clicked() {
                        self.multi_selected.clear();
                    }
                });
                ui.label(
                    egui::RichText::new("Shift+Click to add/remove • Drag any selected widget to move all")
                        .small()
                        .weak(),
                );
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Align Left").clicked() {
                        align_req = Some(AlignMode::Left);
                    }
                    if ui.small_button("Align Right").clicked() {
                        align_req = Some(AlignMode::Right);
                    }
                    if ui.small_button("Align Top").clicked() {
                        align_req = Some(AlignMode::Top);
                    }
                    if ui.small_button("Align Bottom").clicked() {
                        align_req = Some(AlignMode::Bottom);
                    }
                    if ui.small_button("Center H").clicked() {
                        align_req = Some(AlignMode::CenterH);
                    }
                    if ui.small_button("Center V").clicked() {
                        align_req = Some(AlignMode::CenterV);
                    }
                    if ui.small_button("Space H").clicked() {
                        align_req = Some(AlignMode::DistributeH);
                    }
                    if ui.small_button("Space V").clicked() {
                        align_req = Some(AlignMode::DistributeV);
                    }
                    if ui.small_button("Same W").clicked() {
                        align_req = Some(AlignMode::SameWidth);
                    }
                    if ui.small_button("Same H").clicked() {
                        align_req = Some(AlignMode::SameHeight);
                    }
                });
            });
            if let Some(mode) = align_req {
                self.align_multi_selected(mode);
            }
            ui.separator();
        }

        let suggestions = collect_suggested_keys(&self.enabled_modules, &self.external_modules);

        let Some(sel_id) = self.selected_id else {
            ui.label("Select a widget from the hierarchy to edit its properties.");
            return;
        };

        let mut placement_action: Option<PlacementAction> = None;

        let Some(node) = Self::find_node_mut(&mut self.nodes, sel_id) else {
            ui.label("Selected widget not found.");
            return;
        };

        let is_root_only = node.widget.is_root_only();
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("📋 Duplicate").clicked() {
                placement_action = Some(PlacementAction::Duplicate(sel_id));
            }
            if !is_root_only {
                if ui
                    .small_button("⬅ Left Panel")
                    .on_hover_text("Dock into Left SidePanel")
                    .clicked()
                {
                    placement_action = Some(PlacementAction::MoveToSidePanel {
                        node_id: sel_id,
                        is_left: true,
                    });
                }
                if ui
                    .small_button("➡ Right Panel")
                    .on_hover_text("Dock into Right SidePanel")
                    .clicked()
                {
                    placement_action = Some(PlacementAction::MoveToSidePanel {
                        node_id: sel_id,
                        is_left: false,
                    });
                }
                if ui
                    .small_button("⬜ Main Canvas")
                    .on_hover_text("Move to main CentralPanel root")
                    .clicked()
                {
                    placement_action = Some(PlacementAction::MoveToRoot(sel_id));
                }
                if ui
                    .small_button("↔ Put in Row")
                    .on_hover_text(
                        "Wrap in a Horizontal Row so you can place buttons/widgets side-by-side",
                    )
                    .clicked()
                {
                    placement_action = Some(PlacementAction::WrapInHorizontal(sel_id));
                }
                if ui
                    .small_button("🪟 Pop Out")
                    .on_hover_text("Pop out into a floating Window")
                    .clicked()
                {
                    placement_action = Some(PlacementAction::PopOutWindow(sel_id));
                }
            }
        });

        // Freeform Position (X, Y) & Size (W, H) controls in px with Snap-to-Grid
        if !is_root_only {
            let snap_enabled = self.snap_to_grid;
            let snap_step = self.snap_step.max(1.0);
            let snap_fn = |v: f32| -> f32 {
                if snap_enabled {
                    (v / snap_step).round() * snap_step
                } else {
                    v.round()
                }
            };

            ui.add_space(4.0);
            ui.strong("Position & Size (px)");
            ui.checkbox(&mut node.free_pos, "Freeform (X, Y) Drag Positioning");
            ui.horizontal(|ui| {
                ui.label("X:");
                if ui.small_button("−").clicked() {
                    node.offset_x = (node.offset_x - snap_step).max(0.0);
                }
                let rx = ui.add(
                    egui::DragValue::new(&mut node.offset_x)
                        .range(0.0..=2000.0)
                        .speed(1.0)
                        .suffix(" px"),
                );
                if rx.changed() && snap_enabled {
                    node.offset_x = snap_fn(node.offset_x).max(0.0);
                }
                if ui.small_button("+").clicked() {
                    node.offset_x = snap_fn(node.offset_x + snap_step).max(0.0);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Y:");
                if ui.small_button("−").clicked() {
                    node.offset_y = (node.offset_y - snap_step).max(0.0);
                }
                let ry = ui.add(
                    egui::DragValue::new(&mut node.offset_y)
                        .range(0.0..=2000.0)
                        .speed(1.0)
                        .suffix(" px"),
                );
                if ry.changed() && snap_enabled {
                    node.offset_y = snap_fn(node.offset_y).max(0.0);
                }
                if ui.small_button("+").clicked() {
                    node.offset_y = snap_fn(node.offset_y + snap_step).max(0.0);
                }
            });
            ui.horizontal(|ui| {
                ui.label("W:");
                let rw = ui.add(
                    egui::DragValue::new(&mut node.width)
                        .range(0.0..=1600.0)
                        .speed(2.0)
                        .suffix(" px"),
                );
                if rw.changed() && snap_enabled && node.width > 0.0 {
                    node.width = snap_fn(node.width).max(24.0);
                }
                ui.label("H:");
                let rh = ui.add(
                    egui::DragValue::new(&mut node.height)
                        .range(0.0..=1200.0)
                        .speed(2.0)
                        .suffix(" px"),
                );
                if rh.changed() && snap_enabled && node.height > 0.0 {
                    node.height = snap_fn(node.height).max(24.0);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button("🧲 Snap to Grid")
                    .on_hover_text("Snap X/Y/W/H to the current grid step")
                    .clicked()
                {
                    node.offset_x = ((node.offset_x / snap_step).round() * snap_step).max(0.0);
                    node.offset_y = ((node.offset_y / snap_step).round() * snap_step).max(0.0);
                    if node.width > 0.0 {
                        node.width = ((node.width / snap_step).round() * snap_step).max(24.0);
                    }
                    if node.height > 0.0 {
                        node.height = ((node.height / snap_step).round() * snap_step).max(24.0);
                    }
                }
                if ui.small_button("Auto Size").clicked() {
                    node.width = 0.0;
                    node.height = 0.0;
                }
                if ui.small_button("↺ Reset (0, 0)").clicked() {
                    node.offset_x = 0.0;
                    node.offset_y = 0.0;
                }
            });
        }

        // Independent per-widget font color override (overrides Global Theme text color)
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut has_custom = node.text_color.is_some();
            if ui
                .checkbox(&mut has_custom, "Custom Font Color")
                .on_hover_text("Override the Global Theme font color for just this element")
                .changed()
            {
                node.text_color = if has_custom {
                    Some([255, 196, 88])
                } else {
                    None
                };
            }
            if let Some(ref mut rgb) = node.text_color {
                ui.color_edit_button_srgb(rgb);
            }
        });
        ui.horizontal(|ui| {
            let mut has_bg = node.bg_color.is_some();
            if ui
                .checkbox(&mut has_bg, "Custom Background Color")
                .on_hover_text("Override the Global Theme widget fill color for just this element")
                .changed()
            {
                node.bg_color = if has_bg { Some([37, 99, 235]) } else { None };
            }
            if let Some(ref mut rgb) = node.bg_color {
                ui.color_edit_button_srgb(rgb);
            }
        });

        // Rich Text Formatting (Alignment + Bold / Italic / Underline / Sup / Sub / Size)
        if matches!(
            node.widget,
            WidgetNode::Heading { .. } | WidgetNode::TextInput { .. } | WidgetNode::Button { .. }
        ) {
            ui.add_space(4.0);
            ui.strong("Text Formatting");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut node.text_style.align, TextAlign::Left, "Left");
                ui.selectable_value(&mut node.text_style.align, TextAlign::Center, "Center");
                ui.selectable_value(&mut node.text_style.align, TextAlign::Right, "Right");
                ui.selectable_value(&mut node.text_style.align, TextAlign::Justify, "Justify");
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(node.text_style.bold, egui::RichText::new("B").strong())
                    .on_hover_text("Bold")
                    .clicked()
                {
                    node.text_style.bold = !node.text_style.bold;
                }
                if ui
                    .selectable_label(node.text_style.italic, egui::RichText::new("I").italics())
                    .on_hover_text("Italic")
                    .clicked()
                {
                    node.text_style.italic = !node.text_style.italic;
                }
                if ui
                    .selectable_label(
                        node.text_style.underline,
                        egui::RichText::new("U").underline(),
                    )
                    .on_hover_text("Underline")
                    .clicked()
                {
                    node.text_style.underline = !node.text_style.underline;
                }
                if ui
                    .selectable_label(
                        node.text_style.script == TextScript::Superscript,
                        "Sup",
                    )
                    .on_hover_text("Superscript")
                    .clicked()
                {
                    node.text_style.script = if node.text_style.script == TextScript::Superscript {
                        TextScript::Normal
                    } else {
                        TextScript::Superscript
                    };
                }
                if ui
                    .selectable_label(
                        node.text_style.script == TextScript::Subscript,
                        "Sub",
                    )
                    .on_hover_text("Subscript")
                    .clicked()
                {
                    node.text_style.script = if node.text_style.script == TextScript::Subscript {
                        TextScript::Normal
                    } else {
                        TextScript::Subscript
                    };
                }
            });
            ui.horizontal(|ui| {
                ui.label("Font Size (0=auto):");
                ui.add(
                    egui::DragValue::new(&mut node.text_style.font_size)
                        .range(0.0..=72.0)
                        .speed(0.5)
                        .suffix(" px"),
                );
            });
        }
        ui.separator();

        match &mut node.widget {
            WidgetNode::TopMenuBar {
                brand,
                menus,
                quick_actions,
                right_actions,
            } => {
                ui.strong("Program Top Nav Bar");
                ui.label("Brand / App Title:");
                ui.text_edit_singleline(brand);
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.strong("Dropdown Menus");
                    if ui.small_button("+ Menu").clicked() {
                        menus.push(MenuSpec {
                            title: "Menu".to_owned(),
                            items: vec![MenuItemSpec {
                                label: "Action".to_owned(),
                                action_fn: "menu.action".to_owned(),
                            }],
                        });
                    }
                });

                let mut remove_menu = None;
                for (m_idx, menu) in menus.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Title:");
                            ui.text_edit_singleline(&mut menu.title);
                            if ui.small_button("✕").clicked() {
                                remove_menu = Some(m_idx);
                            }
                        });
                        let mut remove_item = None;
                        for (i_idx, item) in menu.items.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label("Item:");
                                ui.text_edit_singleline(&mut item.label);
                                if ui.small_button("✕").clicked() {
                                    remove_item = Some(i_idx);
                                }
                            });
                            ui.label("Action Event:");
                            Self::key_picker_ui(
                                ui,
                                &mut item.action_fn,
                                &suggestions.events,
                                &format!("menu_ev_{}_{}", m_idx, i_idx),
                            );
                        }
                        if let Some(i_idx) = remove_item {
                            menu.items.remove(i_idx);
                        }
                        if ui.small_button("+ Add Item").clicked() {
                            menu.items.push(MenuItemSpec {
                                label: "New Item".to_owned(),
                                action_fn: "menu.new_item".to_owned(),
                            });
                        }
                    });
                }
                if let Some(idx) = remove_menu {
                    menus.remove(idx);
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong("Direct Nav Buttons");
                    if ui.small_button("+ Action").clicked() {
                        quick_actions.push(MenuItemSpec {
                            label: "▶ Run".to_owned(),
                            action_fn: "shell.run".to_owned(),
                        });
                    }
                });
                let mut remove_qa = None;
                for (q_idx, qa) in quick_actions.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Button:");
                            ui.text_edit_singleline(&mut qa.label);
                            if ui.small_button("✕").clicked() {
                                remove_qa = Some(q_idx);
                            }
                        });
                        Self::key_picker_ui(
                            ui,
                            &mut qa.action_fn,
                            &suggestions.events,
                            &format!("qa_ev_{}", q_idx),
                        );
                    });
                }
                if let Some(idx) = remove_qa {
                    quick_actions.remove(idx);
                }

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong("Right-Aligned Buttons");
                    if ui.small_button("+ Right Action").clicked() {
                        right_actions.push(MenuItemSpec {
                            label: "⚙ Settings".to_owned(),
                            action_fn: "settings.toggle".to_owned(),
                        });
                    }
                });
                let mut remove_ra = None;
                for (r_idx, ra) in right_actions.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Button:");
                            ui.text_edit_singleline(&mut ra.label);
                            if ui.small_button("✕").clicked() {
                                remove_ra = Some(r_idx);
                            }
                        });
                        Self::key_picker_ui(
                            ui,
                            &mut ra.action_fn,
                            &suggestions.events,
                            &format!("ra_ev_{}", r_idx),
                        );
                    });
                }
                if let Some(idx) = remove_ra {
                    right_actions.remove(idx);
                }
            }
            WidgetNode::BottomBar {
                left_text,
                status_var,
                right_text,
                actions,
            } => {
                ui.strong("Program Footer / Status Bar");
                ui.label("Left Label:");
                ui.text_edit_singleline(left_text);
                ui.label("Live Status DataBus Key (String):");
                Self::key_picker_ui(ui, status_var, &suggestions.strings, "footer_st_key");
                ui.label("Right Info Text:");
                ui.text_edit_singleline(right_text);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong("Footer Buttons");
                    if ui.small_button("+ Action").clicked() {
                        actions.push(MenuItemSpec {
                            label: "💾 Save".to_owned(),
                            action_fn: "config.save".to_owned(),
                        });
                    }
                });
                let mut remove_act = None;
                for (a_idx, act) in actions.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Button:");
                            ui.text_edit_singleline(&mut act.label);
                            if ui.small_button("✕").clicked() {
                                remove_act = Some(a_idx);
                            }
                        });
                        Self::key_picker_ui(
                            ui,
                            &mut act.action_fn,
                            &suggestions.events,
                            &format!("footer_ev_{}", a_idx),
                        );
                    });
                }
                if let Some(idx) = remove_act {
                    actions.remove(idx);
                }
            }
            WidgetNode::SidePanel {
                id,
                is_left,
                default_width,
                children,
            } => {
                ui.strong("Side Panel");
                ui.label("Panel ID:");
                ui.text_edit_singleline(id);
                ui.horizontal(|ui| {
                    ui.selectable_value(is_left, true, "Left");
                    ui.selectable_value(is_left, false, "Right");
                });
                ui.add(
                    egui::Slider::new(default_width, 100.0..=500.0)
                        .text("Width")
                        .suffix(" px"),
                );
                ui.label(format!("Contains {} child widget(s).", children.len()));
            }
            WidgetNode::Window {
                title, open_var, ..
            } => {
                ui.strong("Window");
                ui.label("Title:");
                ui.text_edit_singleline(title);
                ui.label("Open DataBus Key (bool):");
                Self::key_picker_ui(ui, open_var, &suggestions.bools, "win_open_key");
                ui.add_space(6.0);
                let open = self
                    .preview_bus
                    .bools
                    .entry(open_var.clone())
                    .or_insert(true);
                ui.checkbox(open, "Visible in Preview");
            }
            WidgetNode::Horizontal { children } => {
                ui.strong("Horizontal Row");
                ui.label(format!("Contains {} child widget(s).", children.len()));
                ui.label(
                    egui::RichText::new("Keep this selected to add widgets side-by-side.")
                        .small()
                        .italics(),
                );
            }
            WidgetNode::Vertical { children } => {
                ui.strong("Vertical Column");
                ui.label(format!("Contains {} child widget(s).", children.len()));
                ui.label(
                    egui::RichText::new("Keep this selected to stack widgets vertically.")
                        .small()
                        .italics(),
                );
            }
            WidgetNode::ScrollArea {
                id,
                vertical,
                horizontal,
                max_height,
                children,
            } => {
                ui.strong("Scroll Area");
                ui.label("Scroll ID:");
                ui.text_edit_singleline(id);
                ui.checkbox(vertical, "Vertical Scroll");
                ui.checkbox(horizontal, "Horizontal Scroll");
                ui.add(
                    egui::Slider::new(max_height, 0.0..=800.0)
                        .text("Max Height (0 = auto)")
                        .suffix(" px"),
                );
                ui.label(format!("Contains {} child widget(s).", children.len()));
            }
            WidgetNode::Grid {
                id,
                num_columns,
                striped,
                children,
            } => {
                ui.strong("Grid Layout");
                ui.label("Grid ID:");
                ui.text_edit_singleline(id);
                ui.add(egui::Slider::new(num_columns, 1..=6).text("Columns"));
                ui.checkbox(striped, "Striped Rows");
                ui.label(format!("Contains {} child widget(s).", children.len()));
            }
            WidgetNode::GridRow12 {
                gap,
                show_guides,
                children,
            } => {
                ui.strong("12-Column Responsive Grid");
                ui.add(
                    egui::Slider::new(gap, 0.0..=24.0)
                        .text("Column Gap")
                        .suffix(" px"),
                );
                ui.checkbox(show_guides, "Show 12-Col Guides (Arrange Mode)");
                ui.label(format!("Contains {} child widget(s).", children.len()));
                ui.label(
                    egui::RichText::new(
                        "Select any child widget to adjust its 12-Col Span (1–12). Rows wrap automatically at 12 columns.",
                    )
                    .small()
                    .italics(),
                );
            }
            WidgetNode::SplitView {
                id,
                vertical_split,
                ratio,
                gap,
                show_guides,
                children,
            } => {
                ui.strong("Split Workspace (Dual 12-Col Grids)");
                ui.label("Split ID:");
                ui.text_edit_singleline(id);
                ui.horizontal(|ui| {
                    ui.selectable_value(vertical_split, true, "◫ Left | Right");
                    ui.selectable_value(vertical_split, false, "⬓ Top / Bottom");
                });
                ui.add(egui::Slider::new(ratio, 0.15..=0.85).text("Split Ratio"));
                ui.horizontal(|ui| {
                    for &(r, lbl) in &[(0.3, "30/70"), (0.5, "50/50"), (0.7, "70/30")] {
                        if ui.small_button(lbl).clicked() {
                            *ratio = r;
                        }
                    }
                });
                ui.add(
                    egui::Slider::new(gap, 0.0..=24.0)
                        .text("Divider Gap")
                        .suffix(" px"),
                );
                ui.checkbox(show_guides, "Show 12-Col Guides per Pane");
                ui.label(format!("Contains {} pane(s).", children.len()));
            }
            WidgetNode::CollapsingHeader {
                title,
                default_open,
                children,
            } => {
                ui.strong("Collapsing Header");
                ui.label("Title:");
                ui.text_edit_singleline(title);
                ui.checkbox(default_open, "Default Open");
                ui.label(format!("Contains {} child widget(s).", children.len()));
            }
            WidgetNode::Heading { text } => {
                ui.strong("Heading");
                ui.label("Text:");
                let out = egui::TextEdit::multiline(text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                crate::ai_assistant::attach_text_context_menu(ui, &out, text, true);
            }
            WidgetNode::Button { label, action_fn } => {
                ui.strong("Button");
                ui.label("Label:");
                ui.text_edit_singleline(label);
                ui.label("Event Key (bus.emit):");
                Self::key_picker_ui(ui, action_fn, &suggestions.events, "btn_ev_key");
            }
            WidgetNode::Switch { label, state_var } => {
                ui.strong("Switch (Checkbox)");
                ui.label("Label:");
                ui.text_edit_singleline(label);
                ui.label("DataBus Key (bool):");
                Self::key_picker_ui(ui, state_var, &suggestions.bools, "sw_bool_key");
            }
            WidgetNode::TextInput {
                label,
                state_var,
                hint,
                multiline,
                code_editor,
            } => {
                ui.strong("Text Input");
                ui.label("Label:");
                ui.text_edit_singleline(label);
                ui.label("DataBus Key (String):");
                Self::key_picker_ui(ui, state_var, &suggestions.strings, "txt_str_key");
                ui.label("Placeholder Hint:");
                ui.text_edit_singleline(hint);
                ui.checkbox(multiline, "Multiline");
                ui.checkbox(code_editor, "Code Editor (Monospace)");
                ui.add_space(4.0);
                ui.label("Text Content (switch to ▶ Test to type directly on canvas):");
                let val = self.preview_bus.strings.entry(state_var.clone()).or_default();
                let out = egui::TextEdit::multiline(val)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                crate::ai_assistant::attach_text_context_menu(ui, &out, val, true);
            }
            WidgetNode::Slider {
                label,
                state_var,
                min,
                max,
            } => {
                ui.strong("Slider");
                ui.label("Label:");
                ui.text_edit_singleline(label);
                ui.label("DataBus Key (f32):");
                Self::key_picker_ui(ui, state_var, &suggestions.floats, "sld_f32_key");
                ui.horizontal(|ui| {
                    ui.label("Min:");
                    ui.add(egui::DragValue::new(min).speed(0.5));
                    ui.label("Max:");
                    ui.add(egui::DragValue::new(max).speed(0.5));
                });
            }
            WidgetNode::ComboBox {
                label,
                state_var,
                options,
            } => {
                ui.strong("ComboBox (Dropdown)");
                ui.label("Label:");
                ui.text_edit_singleline(label);
                ui.label("DataBus Key (usize):");
                Self::key_picker_ui(ui, state_var, &suggestions.usizes, "cmb_idx_key");
                ui.add_space(4.0);
                ui.label("Options:");
                let mut remove_idx = None;
                for (idx, opt) in options.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(opt);
                        if ui.small_button("✕").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                }
                if let Some(idx) = remove_idx {
                    options.remove(idx);
                }
                if ui.small_button("+ Add Option").clicked() {
                    options.push(format!("Option {}", options.len() + 1));
                }
            }
            WidgetNode::Image {
                asset_id,
                max_width,
                max_height,
                rounding,
            } => {
                ui.strong("Image / Icon");
                let image_assets: Vec<String> = self
                    .assets
                    .iter()
                    .filter(|a| a.kind == AssetKind::Image)
                    .map(|a| a.id.clone())
                    .collect();
                ui.label("Asset ID:");
                Self::key_picker_ui(ui, asset_id, &image_assets, "img_asset_picker");
                ui.add(
                    egui::Slider::new(max_width, 0.0..=800.0)
                        .text("Max Width (0 = auto)")
                        .suffix(" px"),
                );
                ui.add(
                    egui::Slider::new(max_height, 0.0..=600.0)
                        .text("Max Height (0 = auto)")
                        .suffix(" px"),
                );
                ui.add(
                    egui::Slider::new(rounding, 0.0..=48.0)
                        .text("Rounding")
                        .suffix(" px"),
                );
            }
            WidgetNode::ListView {
                label,
                items_var,
                selected_var,
                on_select_event,
                max_height,
            } => {
                ui.strong("Dynamic ListView");
                ui.label("Label:");
                ui.text_edit_singleline(label);
                ui.label("Items DataBus Key (String):");
                Self::key_picker_ui(ui, items_var, &suggestions.strings, "lv_items_key");
                ui.label("Selected Item Key (String):");
                Self::key_picker_ui(ui, selected_var, &suggestions.strings, "lv_sel_key");
                ui.label("On Click Event:");
                Self::key_picker_ui(ui, on_select_event, &suggestions.events, "lv_ev_key");
                ui.add(
                    egui::Slider::new(max_height, 80.0..=600.0)
                        .text("Max Height")
                        .suffix(" px"),
                );
            }
            WidgetNode::Canvas {
                id,
                commands_var,
                click_event,
                height,
                show_grid,
            } => {
                ui.strong("2D Painter Canvas");
                ui.label("Canvas ID:");
                ui.text_edit_singleline(id);
                ui.label("Draw Commands Key (String):");
                Self::key_picker_ui(ui, commands_var, &suggestions.strings, "cv_cmd_key");
                ui.label("Click Event Key:");
                Self::key_picker_ui(ui, click_event, &suggestions.events, "cv_ev_key");
                ui.add(
                    egui::Slider::new(height, 120.0..=600.0)
                        .text("Height")
                        .suffix(" px"),
                );
                ui.checkbox(show_grid, "Show Grid");
            }
            WidgetNode::AnalogClock {
                tz_var,
                diameter,
                show_tz_control,
            } => {
                ui.strong("Analog Clock");
                ui.label("UTC Offset Key (Float):");
                Self::key_picker_ui(ui, tz_var, &suggestions.floats, "clock_tz_key");
                ui.add(
                    egui::Slider::new(diameter, 80.0..=400.0)
                        .text("Diameter")
                        .suffix(" px"),
                );
                ui.checkbox(show_tz_control, "Show UTC Offset Control");
            }
        }

        if let Some(action) = placement_action {
            self.apply_placement_action(action);
        }
    }

}
