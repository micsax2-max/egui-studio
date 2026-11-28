use crate::scanner::{CodeScanner, ColorEntry, ColorGroup, FileDiff, MetricEntry, TextEntry};
use eframe::egui;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Colors,
    Metrics,
    Texts,
}

pub struct ThemeInjectorApp {
    target_dir: String,
    active_tab: ActiveTab,
    scanner: CodeScanner,
    entries: Vec<ColorEntry>,
    groups: Vec<ColorGroup>,
    metrics: Vec<MetricEntry>,
    texts: Vec<TextEntry>,
    group_by_role: bool,
    status_msg: String,
    show_diff_modal: bool,
    pending_diffs: Vec<FileDiff>,
}

impl Default for ThemeInjectorApp {
    fn default() -> Self {
        Self {
            target_dir: "./src".to_owned(),
            active_tab: ActiveTab::Colors,
            scanner: CodeScanner::default(),
            entries: Vec::new(),
            groups: Vec::new(),
            metrics: Vec::new(),
            texts: Vec::new(),
            group_by_role: true,
            status_msg: "Enter a path to a Rust 'src' folder or click Browse.".to_owned(),
            show_diff_modal: false,
            pending_diffs: Vec::new(),
        }
    }
}

impl ThemeInjectorApp {
    /// Sets the target directory and immediately scans it (used by StudioApp after direct export).
    pub fn scan_path(&mut self, dir: &Path) {
        self.target_dir = dir.display().to_string();
        self.scan_directory();
    }

    fn scan_directory(&mut self) {
        let result = self.scanner.scan_directory(&self.target_dir);
        self.entries = result.entries;
        self.groups = result.groups;
        self.metrics = result.metrics;
        self.texts = result.texts;

        self.status_msg = format!(
            "Scanned {} Rust file(s). Found {} color(s) ({} group(s)), {} metric(s), and {} UI text string(s).",
            result.file_count,
            self.entries.len(),
            self.groups.len(),
            self.metrics.len(),
            self.texts.len()
        );
    }

    fn open_diff_modal(&mut self) {
        self.pending_diffs =
            CodeScanner::build_diff_preview(&self.entries, &self.metrics, &self.texts);
        if !self.pending_diffs.is_empty() {
            self.show_diff_modal = true;
        }
    }

    fn apply_changes(&mut self) {
        let result = CodeScanner::apply_changes(&self.entries, &self.metrics, &self.texts);
        self.show_diff_modal = false;
        self.pending_diffs.clear();

        // Re-scan to refresh byte offsets, then restore the injection summary
        self.scan_directory();
        self.status_msg = if result.failed_files == 0 {
            format!(
                "Successfully injected changes into {} file(s).",
                result.modified_files
            )
        } else {
            format!(
                "Injected into {} file(s), but {} file(s) failed to write.",
                result.modified_files, result.failed_files
            )
        };
    }

    fn unsaved_count(&self) -> usize {
        let color_edits = self
            .entries
            .iter()
            .filter(|e| e.original_color != e.current_color)
            .count();
        let metric_edits = self.metrics.iter().filter(|m| m.is_modified()).count();
        let text_edits = self.texts.iter().filter(|t| t.is_modified()).count();
        color_edits + metric_edits + text_edits
    }

    fn reset_all(&mut self) {
        for entry in &mut self.entries {
            entry.current_color = entry.original_color;
        }
        for group in &mut self.groups {
            group.current_color = group.original_color;
        }
        for metric in &mut self.metrics {
            metric.current_value = metric.original_value;
        }
        for text in &mut self.texts {
            text.current_text = text.original_text.clone();
        }
        self.show_diff_modal = false;
        self.pending_diffs.clear();
        self.status_msg = "Reverted all unsaved color, metric, and text changes.".to_owned();
    }

    fn color_picker(ui: &mut egui::Ui, color: &mut egui::Color32, has_alpha: bool) -> bool {
        if has_alpha {
            ui.color_edit_button_srgba(color).changed()
        } else {
            let mut rgb = [color.r(), color.g(), color.b()];
            let changed = ui.color_edit_button_srgb(&mut rgb).changed();
            if changed {
                *color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            }
            changed
        }
    }

    fn render_diff_modal(&mut self, ctx: &egui::Context) {
        if !self.show_diff_modal {
            return;
        }

        let mut should_confirm = false;
        let mut should_cancel = false;

        let total_edits: usize = self.pending_diffs.iter().map(|f| f.lines.len()).sum();
        let file_count = self.pending_diffs.len();

        egui::Window::new("Confirm Code Changes")
            .collapsible(false)
            .resizable(true)
            .default_width(620.0)
            .max_height(460.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "Review {} pending edit(s) across {} file(s) before writing to disk:",
                    total_edits, file_count
                ));
                ui.separator();

                egui::ScrollArea::vertical()
                    .max_height(340.0)
                    .show(ui, |ui| {
                        for file_diff in &self.pending_diffs {
                            let file_label = file_diff.file_path.display().to_string();
                            ui.strong(file_label);
                            ui.add_space(2.0);

                            for line in &file_diff.lines {
                                ui.horizontal(|ui| {
                                    ui.monospace(format!("L{:>4}", line.line_num));
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("- {}", line.before))
                                                .monospace()
                                                .color(egui::Color32::from_rgb(235, 95, 95)),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("+ {}", line.after))
                                                .monospace()
                                                .color(egui::Color32::from_rgb(100, 210, 120)),
                                        );
                                    });
                                });
                                ui.add_space(4.0);
                            }

                            ui.separator();
                        }
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        should_cancel = true;
                    }
                    if ui.button("✅ Confirm & Write to Disk").clicked() {
                        should_confirm = true;
                    }
                });
            });

        if should_confirm {
            self.apply_changes();
        } else if should_cancel {
            self.show_diff_modal = false;
            self.pending_diffs.clear();
        }
    }

    fn render_colors_tab(&mut self, ui: &mut egui::Ui) {
        if self.group_by_role {
            egui::Grid::new("grouped_color_grid")
                .num_columns(4)
                .spacing([16.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.strong("Color");
                    ui.strong("Action / Role");
                    ui.strong("Matches");
                    ui.strong("Locations");
                    ui.end_row();

                    for (group_idx, group) in self.groups.iter_mut().enumerate() {
                        if Self::color_picker(ui, &mut group.current_color, group.has_alpha) {
                            for &entry_idx in &group.entry_indices {
                                let entry = &mut self.entries[entry_idx];
                                entry.current_color = if entry.constructor.has_alpha() {
                                    group.current_color
                                } else {
                                    egui::Color32::from_rgb(
                                        group.current_color.r(),
                                        group.current_color.g(),
                                        group.current_color.b(),
                                    )
                                };
                            }
                        }

                        ui.label(&group.inferred_use);
                        ui.label(format!("{}x", group.entry_indices.len()));

                        ui.push_id(group_idx, |ui| {
                            egui::CollapsingHeader::new("View occurrences").show(ui, |ui| {
                                for &entry_idx in &group.entry_indices {
                                    let entry = &self.entries[entry_idx];
                                    let file_name = entry
                                        .file_path
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy();
                                    ui.horizontal(|ui| {
                                        ui.strong(format!("{}:{}", file_name, entry.line_num));
                                        ui.monospace(&entry.code_snippet);
                                    });
                                }
                            });
                        });
                        ui.end_row();
                    }
                });
        } else {
            egui::Grid::new("individual_color_grid")
                .num_columns(4)
                .spacing([16.0, 8.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.strong("Color");
                    ui.strong("Action / Role");
                    ui.strong("Location");
                    ui.strong("Code Context");
                    ui.end_row();

                    for entry in &mut self.entries {
                        Self::color_picker(
                            ui,
                            &mut entry.current_color,
                            entry.constructor.has_alpha(),
                        );
                        ui.label(&entry.inferred_use);

                        let file_name = entry
                            .file_path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();
                        ui.label(format!("{}:{}", file_name, entry.line_num));
                        ui.monospace(&entry.code_snippet);
                        ui.end_row();
                    }
                });
        }
    }

    fn render_metrics_tab(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("metrics_grid")
            .num_columns(4)
            .spacing([16.0, 8.0])
            .striped(true)
            .show(ui, |ui| {
                ui.strong("Property");
                ui.strong("Value");
                ui.strong("Location");
                ui.strong("Code Context");
                ui.end_row();

                for metric in &mut self.metrics {
                    ui.label(metric.kind.label());

                    ui.add(
                        egui::Slider::new(
                            &mut metric.current_value,
                            metric.kind.slider_range(),
                        )
                        .step_by(0.5)
                        .suffix(" px"),
                    );

                    let file_name = metric
                        .file_path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.label(format!("{}:{}", file_name, metric.line_num));
                    ui.monospace(&metric.code_snippet);
                    ui.end_row();
                }
            });
    }

    fn render_texts_tab(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("texts_grid")
            .num_columns(4)
            .spacing([16.0, 8.0])
            .striped(true)
            .show(ui, |ui| {
                ui.strong("Widget");
                ui.strong("Text");
                ui.strong("Location");
                ui.strong("Code Context");
                ui.end_row();

                for text in &mut self.texts {
                    ui.label(text.kind.label());
                    ui.text_edit_singleline(&mut text.current_text);

                    let file_name = text
                        .file_path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.label(format!("{}:{}", file_name, text.line_num));
                    ui.monospace(&text.code_snippet);
                    ui.end_row();
                }
            });
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        let mut open_in_design: Option<PathBuf> = None;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("egui Code Theme & Layout Injector");
            ui.add_space(6.0);

            let unsaved = self.unsaved_count();

            // Top Control Bar
            ui.horizontal_wrapped(|ui| {
                ui.label("Target Folder:");
                ui.text_edit_singleline(&mut self.target_dir);

                if ui.button("📁 Browse...").clicked() {
                    let mut dialog = rfd::FileDialog::new();
                    let current_path = Path::new(&self.target_dir);
                    if current_path.exists() {
                        dialog = dialog.set_directory(current_path);
                    }
                    if let Some(folder) = dialog.pick_folder() {
                        self.target_dir = folder.display().to_string();
                        self.scan_directory();
                    }
                }

                if ui.button("🔍 Scan Code").clicked() {
                    self.scan_directory();
                }

                if ui
                    .button("🧩 Open .rs in Design Mode")
                    .on_hover_text("Parse a Rust file with syn AST and edit it visually in Design Mode")
                    .clicked()
                {
                    let mut dialog = rfd::FileDialog::new().add_filter("Rust Source", &["rs"]);
                    let current_path = Path::new(&self.target_dir);
                    if current_path.exists() {
                        dialog = dialog.set_directory(current_path);
                    }
                    if let Some(file) = dialog.pick_file() {
                        open_in_design = Some(file);
                    }
                }

                let inject_label = if unsaved > 0 {
                    format!("💾 Inject Changes ({})", unsaved)
                } else {
                    "💾 Inject Changes".to_owned()
                };

                if ui
                    .add_enabled(unsaved > 0, egui::Button::new(inject_label))
                    .clicked()
                {
                    self.open_diff_modal();
                }

                if ui
                    .add_enabled(unsaved > 0, egui::Button::new("↩ Reset"))
                    .clicked()
                {
                    self.reset_all();
                }
            });

            ui.label(egui::RichText::new(&self.status_msg).italics());
            ui.add_space(4.0);

            // Tab Bar
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::Colors,
                    format!("🎨 Colors ({})", self.entries.len()),
                );
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::Metrics,
                    format!("📐 Spacing, Rounding & Fonts ({})", self.metrics.len()),
                );
                ui.selectable_value(
                    &mut self.active_tab,
                    ActiveTab::Texts,
                    format!("📝 UI Copy ({})", self.texts.len()),
                );

                if self.active_tab == ActiveTab::Colors {
                    ui.separator();
                    ui.checkbox(&mut self.group_by_role, "Group by Color + Action");
                }
            });

            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                ActiveTab::Colors => self.render_colors_tab(ui),
                ActiveTab::Metrics => self.render_metrics_tab(ui),
                ActiveTab::Texts => self.render_texts_tab(ui),
            });
        });

        // Render confirmation modal on top of the main panel when active
        self.render_diff_modal(ctx);

        open_in_design
    }
}
