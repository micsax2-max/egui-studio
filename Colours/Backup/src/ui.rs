use crate::scanner::{CodeScanner, ColorEntry, ColorGroup, MetricEntry, TextEntry};
use eframe::egui;
use std::path::Path;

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
        }
    }
}

impl ThemeInjectorApp {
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

    fn apply_changes(&mut self) {
        let result = CodeScanner::apply_changes(&self.entries, &self.metrics, &self.texts);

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
}

impl eframe::App for ThemeInjectorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("egui Code Theme & Layout Injector");
            ui.add_space(6.0);

            let unsaved = self.unsaved_count();

            // Top Control Bar
            ui.horizontal(|ui| {
                ui.label("Target Folder:");
                ui.text_edit_singleline(&mut self.target_dir);

                if ui.button("📁 Browse...").clicked() {
                    let mut dialog = rfd::FileDialog