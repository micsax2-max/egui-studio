mod ai_assistant;
mod aiep_engine;
mod ast_import;
mod builder;
mod codegen;
mod demo_projects;
mod external_modules;
mod icon_slicer;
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
    IconSlicer,
}

struct StudioApp {
    mode: StudioMode,
    project_name: String,
    studio_status: String,
    app_icon_tex: Option<egui::TextureHandle>,
    builder: builder::VisualBuilderApp,
    theme_editor: theme_editor::ThemeEditorApp,
    injector: injector::ThemeInjectorApp,
    icon_slicer: icon_slicer::IconSlicerApp,
    ai: ai_assistant::AiAssistantPanel,
}

impl Default for StudioApp {
    fn default() -> Self {
        Self {
            mode: StudioMode::Design,
            project_name: "my_egui_app".to_owned(),
            studio_status: String::new(),
            app_icon_tex: None,
            builder: builder::VisualBuilderApp::default(),
            theme_editor: theme_editor::ThemeEditorApp::default(),
            injector: injector::ThemeInjectorApp::default(),
            icon_slicer: icon_slicer::IconSlicerApp::default(),
            ai: ai_assistant::AiAssistantPanel::default(),
        }
    }
}

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon_256.png");

fn load_app_icon_data() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn load_app_icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("studio_app_icon", color_image, egui::TextureOptions::LINEAR))
}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Apply global theme & custom font live across all modes when enabled
        self.theme_editor.apply_if_enabled(ctx);

        if self.app_icon_tex.is_none() {
            self.app_icon_tex = load_app_icon_texture(ctx);
        }

        egui::TopBottomPanel::top("studio_mode_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(ref tex) = self.app_icon_tex {
                    ui.add(
                        egui::Image::new(tex)
                            .fit_to_exact_size(egui::vec2(20.0, 20.0))
                            .rounding(4.0),
                    );
                }
                ui.strong("egui Studio");
                ui.separator();

                ui.selectable_value(&mut self.mode, StudioMode::Design, "Design Mode");
                ui.selectable_value(&mut self.mode, StudioMode::ThemeStudio, "Global Theme");
                ui.selectable_value(
                    &mut self.mode,
                    StudioMode::ThemeInspector,
                    "Code Inspector",
                );
                ui.selectable_value(&mut self.mode, StudioMode::IconSlicer, "Icon Slicer");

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
            StudioMode::IconSlicer => {
                if self.icon_slicer.show(ctx) {
                    self.builder.reload_studio_icons();
                }
            }
        }

        // Feed compiler errors from the Build & Run Console straight into the AI Assistant
        if let Some(err_log) = self.builder.take_ai_fix_request() {
            self.ai.prefill_compiler_error(&err_log);
        }

        // Show floating AI Code Assistant with live ui_layout.rs + AIEP snapshot context
        let context_code = self.builder.generate_rust_code();
        let aiep_snapshot = self.builder.aiep_snapshot(&self.theme_editor.config);
        if let Some(action) = self.ai.show(ctx, &context_code, &aiep_snapshot) {
            match action {
                AiAction::SavedMiniModule(mod_id) => {
                    self.builder.reload_external_modules(Some(mod_id.clone()));
                    self.studio_status = format!("Saved & enabled AI MiniModule '{}'", mod_id);
                }
                AiAction::ApplyUiLayout(code) => {
                    let msg = self.builder.apply_ai_ui_layout(
                        &code,
                        &self.project_name,
                        &self.theme_editor.config,
                    );
                    self.studio_status = msg;
                }
                AiAction::ApplyAiepState { engine, summary } => {
                    self.builder.apply_aiep_engine_state(
                        engine,
                        &mut self.theme_editor.config,
                        &summary,
                    );
                    self.studio_status = format!("AIEP updated canvas ({})", summary);
                }
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    // If invoked with AIEP CLI arguments (info, schema, render, pipe, mcp, --help),
    // dispatch straight to aiep-core's standard CLI without opening a GUI window.
    if std::env::args().nth(1).is_some() {
        aiep_core::run_cli(aiep_engine::StudioAiepEngine::default());
    }

    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1240.0, 760.0]);
    if let Some(icon) = load_app_icon_data() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "egui Studio",
        options,
        Box::new(|_cc| Ok(Box::new(StudioApp::default()))),
    )
}
