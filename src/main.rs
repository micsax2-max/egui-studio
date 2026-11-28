mod ai_assistant;
mod ast_import;
mod builder;
mod codegen;
mod external_modules;
mod injector;
mod model;
mod module_catalog;
mod modules;
mod prefabs;
mod scaffold;
mod scanner;
mod theme_editor;

use ai_assistant::AiAction;
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StudioMode {
    Design,
    ThemeStudio,
    ThemeInspector,
}

struct StudioApp {
    mode: StudioMode,
    project_name: String,
    studio_status: String,
    builder: builder::VisualBuilderApp,
    theme_editor: theme_editor::ThemeEditorApp,
    injector: injector::ThemeInjectorApp,
    ai: ai_assistant::AiAssistantPanel,
}

impl Default for StudioApp {
    fn default() -> Self {
        Self {
            mode: StudioMode::Design,
            project_name: "my_egui_app".to_owned(),
            studio_status: String::new(),
            builder: builder::VisualBuilderApp::default(),
            theme_editor: theme_editor::ThemeEditorApp::default(),
            injector: injector::ThemeInjectorApp::default(),
            ai: ai_assistant::AiAssistantPanel::default(),
        }
    }
}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply global theme & custom font live across all modes when enabled
        self.theme_editor.apply_if_enabled(ctx);

        egui::TopBottomPanel::top("studio_mode_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("egui Studio");
                ui.separator();

                ui.selectable_value(&mut self.mode, StudioMode::Design, "🧩 Design Mode");
                ui.selectable_value(&mut self.mode, StudioMode::ThemeStudio, "🖌 Global Theme");
                ui.selectable_value(
                    &mut self.mode,
                    StudioMode::ThemeInspector,
                    "🔍 Code Inspector",
                );

                ui.separator();
                ui.label("Project:");
                ui.add(egui::TextEdit::singleline(&mut self.project_name).desired_width(130.0));

                if ui
                    .button("🚀 Export Project...")
                    .on_hover_text(
                        "Scaffold a complete runnable Cargo project (Cargo.toml, main.rs, ui_layout.rs, theme.rs, assets/, and enabled MiniModules)",
                    )
                    .clicked()
                {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        match self.builder.scaffold_into_folder(
                            &folder,
                            &self.project_name,
                            &self.theme_editor.config,
                        ) {
                            Ok(src_dir) => {
                                self.injector.scan_path(&src_dir);
                                self.studio_status = format!(
                                    "Exported '{}' to {}",
                                    self.project_name,
                                    folder.display()
                                );
                            }
                            Err(e) => {
                                self.studio_status = format!("Export failed: {}", e);
                            }
                        }
                    }
                }

                if ui
                    .selectable_label(self.ai.open, "✨ AI Assistant")
                    .on_hover_text("Generate MiniModules or fix compiler errors with Ollama, OpenAI, or Gemini")
                    .clicked()
                {
                    self.ai.open = !self.ai.open;
                }

                if !self.studio_status.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new(&self.studio_status).italics());
                }
            });
        });

        match self.mode {
            StudioMode::Design => {
                if let Some(exported_dir) = self.builder.show(ctx, &mut self.theme_editor.config) {
                    self.injector.scan_path(&exported_dir);
                    self.mode = StudioMode::ThemeInspector;
                }
            }
            StudioMode::ThemeStudio => self.theme_editor.show(ctx),
            StudioMode::ThemeInspector => {
                if let Some(rs_file) = self.injector.show(ctx) {
                    self.builder.import_rust_file(&rs_file);
                    self.mode = StudioMode::Design;
                }
            }
        }

        // Feed compiler errors from the Build & Run Console straight into the AI Assistant
        if let Some(err_log) = self.builder.take_ai_fix_request() {
            self.ai.prefill_compiler_error(&err_log);
        }

        // Show floating AI Code Assistant with live ui_layout.rs context
        let context_code = self.builder.generate_rust_code();
        if let Some(AiAction::SavedMiniModule(mod_id)) = self.ai.show(ctx, &context_code) {
            self.builder.reload_external_modules(Some(mod_id.clone()));
            self.studio_status = format!("Saved & enabled AI MiniModule '{}'", mod_id);
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1240.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "egui Studio",
        options,
        Box::new(|_cc| Ok(Box::new(StudioApp::default()))),
    )
}
