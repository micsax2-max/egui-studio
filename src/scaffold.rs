use crate::codegen::{generate_rust_code, has_image_widget};
use crate::external_modules::ExternalModuleSpec;
use crate::model::{sanitize_ident, AssetEntry, CanvasNode, CargoDependency};
use crate::module_catalog::{find_module_spec, generate_modules_mod_rs};
use crate::theme_editor::ThemeConfig;
use eframe::egui;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub struct ScaffoldReport {
    pub project_dir: PathBuf,
    pub src_dir: PathBuf,
    pub module_count: usize,
}

pub fn scaffold_project(
    project_dir: &Path,
    app_name: &str,
    nodes: &[CanvasNode],
    theme: &ThemeConfig,
    extra_deps: &[CargoDependency],
    enabled_modules: &[String],
    external_modules: &[ExternalModuleSpec],
    assets: &[AssetEntry],
) -> Result<ScaffoldReport, String> {
    let src_dir = project_dir.join("src");
    let modules_dir = src_dir.join("modules");
    fs::create_dir_all(&modules_dir).map_err(|e| format!("Failed to create src/modules/: {}", e))?;

    let pkg_name = sanitize_ident(app_name);
    let uses_images = has_image_widget(nodes);

    // Copy referenced assets & custom font into exported_project/assets/
    if !assets.is_empty() || theme.custom_font_path.is_some() {
        let assets_dir = project_dir.join("assets");
        fs::create_dir_all(&assets_dir)
            .map_err(|e| format!("Failed to create assets/: {}", e))?;
        for asset in assets {
            let src = Path::new(&asset.source_path);
            if src.is_file() {
                let dest = assets_dir.join(&asset.file_name);
                let _ = fs::copy(src, dest);
            }
        }
        if let (Some(font_src), Some(font_file)) =
            (&theme.custom_font_path, &theme.custom_font_file)
        {
            let src = Path::new(font_src);
            if src.is_file() {
                let dest = assets_dir.join(font_file);
                let _ = fs::copy(src, dest);
            }
        }
    }

    // 1. Cargo.toml (eframe + image loaders if needed + prefab deps + enabled MiniModule deps)
    let mut deps: BTreeMap<String, String> = BTreeMap::new();
    deps.insert("eframe".to_owned(), "\"0.29\"".to_owned());
    if uses_images {
        deps.insert(
            "egui_extras".to_owned(),
            "{ version = \"0.29\", features = [\"image\", \"svg\"] }".to_owned(),
        );
        deps.insert(
            "image".to_owned(),
            "{ version = \"0.25\", default-features = false, features = [\"png\", \"jpeg\", \"webp\"] }"
                .to_owned(),
        );
    }
    for dep in extra_deps {
        let name = dep.crate_name.trim();
        let ver = dep.version.trim();
        if !name.is_empty() && !ver.is_empty() {
            let formatted = if ver.starts_with('{') || ver.starts_with('"') {
                ver.to_owned()
            } else {
                format!("{:?}", ver)
            };
            deps.insert(name.to_owned(), formatted);
        }
    }
    for mod_id in enabled_modules {
        if let Some(spec) = find_module_spec(mod_id) {
            for &(crate_name, dep_spec) in spec.dependencies {
                deps.insert(crate_name.to_owned(), dep_spec.to_owned());
            }
        }
    }

    let mut cargo_toml = format!(
        "[package]\nname = {:?}\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
        pkg_name
    );
    for (k, v) in &deps {
        cargo_toml.push_str(&format!("{} = {}\n", k, v));
    }
    fs::write(project_dir.join("Cargo.toml"), cargo_toml)
        .map_err(|e| format!("Failed to write Cargo.toml: {}", e))?;

    // 2. src/ui_layout.rs (HTML layer — always refreshed)
    let layout_code = generate_rust_code(nodes, assets);
    fs::write(src_dir.join("ui_layout.rs"), layout_code)
        .map_err(|e| format!("Failed to write src/ui_layout.rs: {}", e))?;

    // 3. src/theme.rs (CSS layer — always refreshed)
    let theme_code = theme.generate_rust_code();
    fs::write(src_dir.join("theme.rs"), theme_code)
        .map_err(|e| format!("Failed to write src/theme.rs: {}", e))?;

    // 4. src/modules/mod.rs + src/modules/<id>.rs (JS / MiniModule layer)
    fs::write(
        modules_dir.join("mod.rs"),
        generate_modules_mod_rs(enabled_modules, external_modules),
    )
    .map_err(|e| format!("Failed to write src/modules/mod.rs: {}", e))?;

    let mut module_inits = String::new();
    let mut module_count = 0usize;
    for mod_id in enabled_modules {
        if let Some(spec) = find_module_spec(mod_id) {
            fs::write(modules_dir.join(format!("{}.rs", spec.id)), spec.source_code)
                .map_err(|e| format!("Failed to write src/modules/{}.rs: {}", spec.id, e))?;
            module_inits.push_str(&format!(
                "                Box::new(modules::{}::{}),\n",
                spec.id, spec.init_expr
            ));
            module_count += 1;
        } else if let Some(ext) = external_modules.iter().find(|e| &e.id == mod_id) {
            fs::write(modules_dir.join(format!("{}.rs", ext.id)), &ext.source_code)
                .map_err(|e| format!("Failed to write src/modules/{}.rs: {}", ext.id, e))?;
            module_inits.push_str(&format!(
                "                Box::new(modules::{}::{}),\n",
                ext.id, ext.struct_name
            ));
            module_count += 1;
        }
    }

    // 5. src/main.rs (wires ui_layout, theme, image loaders if needed, and active MiniModules)
    let image_loader_line = if uses_images {
        "            egui_extras::install_image_loaders(&cc.egui_ctx);\n"
    } else {
        ""
    };
    let main_rs = format!(
        r#"mod modules;
mod theme;
mod ui_layout;

use eframe::egui;
use modules::{{DataBus, MiniModule}};

struct GeneratedApp {{
    bus: DataBus,
    modules: Vec<Box<dyn MiniModule>>,
}}

impl Default for GeneratedApp {{
    fn default() -> Self {{
        Self {{
            bus: DataBus::default(),
            modules: vec![
{module_inits}            ],
        }}
    }}
}}

impl eframe::App for GeneratedApp {{
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {{
        // 1. Render UI (reads/writes DataBus values, pushes click events)
        ui_layout::render_ui(ctx, &mut self.bus);

        // 2. Run all active mini-modules against the emitted values/events
        for module in &mut self.modules {{
            module.update(&mut self.bus);
        }}

        // 3. Clear one-shot click events for the next frame
        self.bus.events.clear();
    }}
}}

fn main() -> eframe::Result<()> {{
    let options = eframe::NativeOptions {{
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 680.0])
            .with_min_inner_size([480.0, 360.0]),
        ..Default::default()
    }};
    eframe::run_native(
        {app_name:?},
        options,
        Box::new(|cc| {{
{image_loader_line}            theme::apply_theme(&cc.egui_ctx);
            Ok(Box::new(GeneratedApp::default()))
        }}),
    )
}}
"#
    );
    fs::write(src_dir.join("main.rs"), main_rs)
        .map_err(|e| format!("Failed to write src/main.rs: {}", e))?;

    Ok(ScaffoldReport {
        project_dir: project_dir.to_path_buf(),
        src_dir,
        module_count,
    })
}

pub struct RunnerConsole {
    pub open: bool,
    logs: Arc<Mutex<Vec<String>>>,
    running: Arc<AtomicBool>,
    child_pid: Arc<Mutex<Option<u32>>>,
}

impl Default for RunnerConsole {
    fn default() -> Self {
        Self {
            open: false,
            logs: Arc::new(Mutex::new(Vec::new())),
            running: Arc::new(AtomicBool::new(false)),
            child_pid: Arc::new(Mutex::new(None)),
        }
    }
}

impl RunnerConsole {
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn push_line(&self, line: String) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.push(line);
        }
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.logs.lock() {
            guard.clear();
        }
    }

    pub fn stop(&self) {
        if let Ok(mut guard) = self.child_pid.lock() {
            if let Some(pid) = guard.take() {
                #[cfg(unix)]
                let _ = Command::new("kill").arg("-TERM").arg(pid.to_string()).status();
                #[cfg(windows)]
                let _ = Command::new("taskkill")
                    .args(["/PID", &pid.to_string(), "/F"])
                    .status();
                self.push_line(format!("[studio] Sent stop signal to process {}", pid));
            }
        }
    }

    pub fn start_cargo_run(&mut self, project_dir: PathBuf) {
        if self.is_running() {
            self.push_line("[studio] A process is already running. Stop it first.".to_owned());
            return;
        }

        self.open = true;
        self.clear();
        self.push_line(format!(
            "[studio] Running `cargo run` in {} ...",
            project_dir.display()
        ));
        self.running.store(true, Ordering::SeqCst);

        let logs = Arc::clone(&self.logs);
        let running = Arc::clone(&self.running);
        let child_pid = Arc::clone(&self.child_pid);

        thread::spawn(move || {
            let spawn_result: std::io::Result<Child> = Command::new("cargo")
                .args(["--config", "build.rustc-wrapper=\"\"", "run"])
                .current_dir(&project_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();

            match spawn_result {
                Ok(mut child) => {
                    if let Ok(mut pid_guard) = child_pid.lock() {
                        *pid_guard = Some(child.id());
                    }

                    let stdout = child.stdout.take();
                    let stderr = child.stderr.take();

                    let logs_out = Arc::clone(&logs);
                    let out_handle = stdout.map(|out| {
                        thread::spawn(move || {
                            for line in BufReader::new(out).lines().map_while(Result::ok) {
                                if let Ok(mut g) = logs_out.lock() {
                                    g.push(line);
                                }
                            }
                        })
                    });

                    let logs_err = Arc::clone(&logs);
                    let err_handle = stderr.map(|err| {
                        thread::spawn(move || {
                            for line in BufReader::new(err).lines().map_while(Result::ok) {
                                if let Ok(mut g) = logs_err.lock() {
                                    g.push(line);
                                }
                            }
                        })
                    });

                    let status = child.wait();
                    if let Some(h) = out_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = err_handle {
                        let _ = h.join();
                    }

                    if let Ok(mut pid_guard) = child_pid.lock() {
                        *pid_guard = None;
                    }

                    if let Ok(mut g) = logs.lock() {
                        match status {
                            Ok(s) => g.push(format!("[studio] Process exited with: {}", s)),
                            Err(e) => g.push(format!("[studio] Failed waiting on process: {}", e)),
                        }
                    }
                }
                Err(err) => {
                    if let Ok(mut g) = logs.lock() {
                        g.push(format!("[studio] Failed to launch cargo: {}", err));
                    }
                }
            }

            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn recent_error_log(&self) -> Option<String> {
        let guard = self.logs.lock().ok()?;
        let has_err = guard
            .iter()
            .any(|l| l.contains("error[") || l.contains("error:") || l.contains("Error"));
        if !has_err {
            return None;
        }
        let start = guard.len().saturating_sub(45);
        Some(guard[start..].join("\n"))
    }

    /// Shows the collapsible Build & Run Console. Returns `Some(error_log)` if the user clicked
    /// "✨ Fix Errors with AI".
    pub fn show_panel(&mut self, ctx: &egui::Context) -> Option<String> {
        if self.is_running() {
            ctx.request_repaint();
        }
        if !self.open {
            return None;
        }

        let mut send_to_ai: Option<String> = None;
        let error_snippet = self.recent_error_log();

        egui::TopBottomPanel::bottom("runner_console_panel")
            .resizable(true)
            .default_height(170.0)
            .min_height(90.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("🖥 Build & Run Console");
                    if self.is_running() {
                        ui.spinner();
                        if ui.small_button("⏹ Stop").clicked() {
                            self.stop();
                        }
                    }
                    if let Some(ref err_log) = error_snippet {
                        if ui
                            .small_button("✨ Fix Errors with AI")
                            .on_hover_text("Send these compiler errors to the AI Code Assistant")
                            .clicked()
                        {
                            send_to_ai = Some(err_log.clone());
                        }
                    }
                    if ui.small_button("Clear").clicked() {
                        self.clear();
                    }
                    if ui.small_button("✕ Hide").clicked() {
                        self.open = false;
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if let Ok(guard) = self.logs.lock() {
                            for line in guard.iter() {
                                let color = if line.contains("error") || line.contains("Error") {
                                    egui::Color32::from_rgb(240, 100, 100)
                                } else if line.contains("warning") {
                                    egui::Color32::from_rgb(240, 195, 90)
                                } else if line.starts_with("[studio]") {
                                    egui::Color32::from_rgb(120, 195, 255)
                                } else {
                                    ui.visuals().text_color()
                                };
                                ui.label(egui::RichText::new(line).monospace().color(color));
                            }
                        }
                    });
            });

        send_to_ai
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MenuItemSpec, MenuSpec, ProjectFile, WidgetNode};

    #[test]
    fn scaffold_code_text_editor_app() {
        let nodes = vec![
            CanvasNode {
                id: 1,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::TopMenuBar {
                    brand: "Code Editor".to_owned(),
                    menus: vec![
                        MenuSpec {
                            title: "File".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Pick File...".to_owned(),
                                    action_fn: "file.pick_file".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Open".to_owned(),
                                    action_fn: "io.read".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Save".to_owned(),
                                    action_fn: "io.write".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Save Config".to_owned(),
                                    action_fn: "config.save".to_owned(),
                                },
                            ],
                        },
                        MenuSpec {
                            title: "Edit".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Copy".to_owned(),
                                    action_fn: "clip.copy".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Paste".to_owned(),
                                    action_fn: "clip.paste".to_owned(),
                                },
                            ],
                        },
                        MenuSpec {
                            title: "Run".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Run Shell Command".to_owned(),
                                    action_fn: "shell.run".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Clear Output".to_owned(),
                                    action_fn: "shell.clear".to_owned(),
                                },
                            ],
                        },
                    ],
                    quick_actions: Vec::new(),
                    right_actions: Vec::new(),
                },
            },
            CanvasNode {
                id: 2,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::SidePanel {
                    id: "explorer_panel".to_owned(),
                    is_left: true,
                    default_width: 280.0,
                    children: vec![
                        CanvasNode {
                            id: 3,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Heading {
                                text: "Code Explorer".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 4,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::TextInput {
                                label: "File:".to_owned(),
                                state_var: "io.path".to_owned(),
                                hint: "Path to .rs / .txt file...".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                        CanvasNode {
                            id: 5,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Horizontal {
                                children: vec![
                                    CanvasNode {
                                        id: 6,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "Pick...".to_owned(),
                                            action_fn: "file.pick_file".to_owned(),
                                        },
                                    },
                                    CanvasNode {
                                        id: 7,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "Open".to_owned(),
                                            action_fn: "io.read".to_owned(),
                                        },
                                    },
                                    CanvasNode {
                                        id: 8,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "Save".to_owned(),
                                            action_fn: "io.write".to_owned(),
                                        },
                                    },
                                ],
                            },
                        },
                        CanvasNode {
                            id: 9,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::CollapsingHeader {
                                title: "Terminal".to_owned(),
                                default_open: true,
                                children: vec![
                                    CanvasNode {
                                        id: 10,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::TextInput {
                                            label: "Cmd:".to_owned(),
                                            state_var: "shell.command".to_owned(),
                                            hint: "cargo check".to_owned(),
                                            multiline: false,
                                            code_editor: true,
                                        },
                                    },
                                    CanvasNode {
                                        id: 11,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Horizontal {
                                            children: vec![
                                                CanvasNode {
                                                    id: 12,
                                                    col_span: 4,
                                                    offset_x: 0.0,
                                                    offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                                    widget: WidgetNode::Button {
                                                        label: "Run".to_owned(),
                                                        action_fn: "shell.run".to_owned(),
                                                    },
                                                },
                                                CanvasNode {
                                                    id: 13,
                                                    col_span: 4,
                                                    offset_x: 0.0,
                                                    offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                                    widget: WidgetNode::Button {
                                                        label: "Clear".to_owned(),
                                                        action_fn: "shell.clear".to_owned(),
                                                    },
                                                },
                                            ],
                                        },
                                    },
                                    CanvasNode {
                                        id: 14,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::ScrollArea {
                                            id: "term_scroll".to_owned(),
                                            vertical: true,
                                            horizontal: true,
                                            max_height: 180.0,
                                            children: vec![CanvasNode {
                                                id: 15,
                                                col_span: 4,
                                                offset_x: 0.0,
                                                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                                widget: WidgetNode::TextInput {
                                                    label: String::new(),
                                                    state_var: "shell.output".to_owned(),
                                                    hint: "Command output...".to_owned(),
                                                    multiline: true,
                                                    code_editor: true,
                                                },
                                            }],
                                        },
                                    },
                                ],
                            },
                        },
                        CanvasNode {
                            id: 16,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::CollapsingHeader {
                                title: "Activity Log".to_owned(),
                                default_open: false,
                                children: vec![CanvasNode {
                                    id: 17,
                                    col_span: 4,
                                    offset_x: 0.0,
                                    offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                    widget: WidgetNode::TextInput {
                                        label: String::new(),
                                        state_var: "log.output".to_owned(),
                                        hint: "Events...".to_owned(),
                                        multiline: true,
                                        code_editor: true,
                                    },
                                }],
                            },
                        },
                    ],
                },
            },
            CanvasNode {
                id: 18,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::Horizontal {
                    children: vec![
                        CanvasNode {
                            id: 19,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::TextInput {
                                label: "Status:".to_owned(),
                                state_var: "io.status".to_owned(),
                                hint: "Ready".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                        CanvasNode {
                            id: 20,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::TextInput {
                                label: "Shell:".to_owned(),
                                state_var: "shell.status".to_owned(),
                                hint: "Idle".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                    ],
                },
            },
            CanvasNode {
                id: 21,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::ScrollArea {
                    id: "editor_scroll".to_owned(),
                    vertical: true,
                    horizontal: true,
                    max_height: 0.0,
                    children: vec![CanvasNode {
                        id: 22,
                        col_span: 4,
                        offset_x: 0.0,
                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                        widget: WidgetNode::TextInput {
                            label: String::new(),
                            state_var: "io.content".to_owned(),
                            hint: "// Open a file or start typing code...".to_owned(),
                            multiline: true,
                            code_editor: true,
                        },
                    }],
                },
            },
        ];

        let enabled_modules = vec![
            "file_picker".to_owned(),
            "file_io".to_owned(),
            "clipboard".to_owned(),
            "shell_runner".to_owned(),
            "config_saver".to_owned(),
            "activity_logger".to_owned(),
        ];
        let theme = ThemeConfig::midnight_dark();

        // Save the editable egui Studio project JSON
        let projects_dir = Path::new("projects");
        let _ = fs::create_dir_all(projects_dir);
        let project = ProjectFile {
            next_id: 23,
            nodes: nodes.clone(),
            extra_deps: Vec::new(),
            theme: theme.clone(),
            enabled_modules: enabled_modules.clone(),
            assets: Vec::new(),
        };
        let json = serde_json::to_string_pretty(&project).expect("serialize project");
        fs::write(projects_dir.join("code_editor.json"), json).expect("write project json");

        // Scaffold the complete runnable standalone Cargo project
        let out_dir = Path::new("/Users/annesaxon/.gemini/antigravity/scratch/code_editor_demo");
        let report = scaffold_project(
            out_dir,
            "code_editor_demo",
            &nodes,
            &theme,
            &[],
            &enabled_modules,
            &[],
            &[],
        )
        .expect("scaffold should succeed");
        assert_eq!(report.module_count, 6);
        assert!(out_dir.join("Cargo.toml").is_file());
        assert!(out_dir.join("src/main.rs").is_file());
        assert!(out_dir.join("src/ui_layout.rs").is_file());
        assert!(out_dir.join("src/theme.rs").is_file());
        assert!(out_dir.join("src/modules/shell_runner.rs").is_file());
    }

    #[test]
    fn scaffold_file_manager_and_canvas_app() {
        let nodes = vec![
            CanvasNode {
                id: 1,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::TopMenuBar {
                    brand: "Code Editor".to_owned(),
                    menus: vec![
                        MenuSpec {
                            title: "Files".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Pick Folder...".to_owned(),
                                    action_fn: "file.pick_folder".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Reveal in Finder".to_owned(),
                                    action_fn: "open.reveal_path".to_owned(),
                                },
                            ],
                        },
                        MenuSpec {
                            title: "List".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Sort A-Z".to_owned(),
                                    action_fn: "list.sort".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Remove Selected".to_owned(),
                                    action_fn: "list.remove_selected".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Clear List".to_owned(),
                                    action_fn: "list.clear".to_owned(),
                                },
                            ],
                        },
                        MenuSpec {
                            title: "Canvas".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Load Demo Scene".to_owned(),
                                    action_fn: "canvas.demo_scene".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Clear Canvas".to_owned(),
                                    action_fn: "canvas.clear".to_owned(),
                                },
                            ],
                        },
                    ],
                    quick_actions: Vec::new(),
                    right_actions: Vec::new(),
                },
            },
            CanvasNode {
                id: 2,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::SidePanel {
                    id: "file_list_panel".to_owned(),
                    is_left: true,
                    default_width: 280.0,
                    children: vec![
                        CanvasNode {
                            id: 3,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Heading {
                                text: "File & Item Manager".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 4,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Horizontal {
                                children: vec![
                                    CanvasNode {
                                        id: 5,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::TextInput {
                                            label: String::new(),
                                            state_var: "list.new_item".to_owned(),
                                            hint: "Add item or path...".to_owned(),
                                            multiline: false,
                                            code_editor: false,
                                        },
                                    },
                                    CanvasNode {
                                        id: 6,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "+ Add".to_owned(),
                                            action_fn: "list.add".to_owned(),
                                        },
                                    },
                                ],
                            },
                        },
                        CanvasNode {
                            id: 7,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::ListView {
                                label: "Dynamic Items".to_owned(),
                                items_var: "list.items".to_owned(),
                                selected_var: "list.selected".to_owned(),
                                on_select_event: "list.item_clicked".to_owned(),
                                max_height: 240.0,
                            },
                        },
                        CanvasNode {
                            id: 8,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Horizontal {
                                children: vec![
                                    CanvasNode {
                                        id: 9,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "Sort".to_owned(),
                                            action_fn: "list.sort".to_owned(),
                                        },
                                    },
                                    CanvasNode {
                                        id: 10,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "Remove".to_owned(),
                                            action_fn: "list.remove_selected".to_owned(),
                                        },
                                    },
                                    CanvasNode {
                                        id: 11,
                                        col_span: 4,
                                        offset_x: 0.0,
                                        offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                                        widget: WidgetNode::Button {
                                            label: "Folder...".to_owned(),
                                            action_fn: "file.pick_folder".to_owned(),
                                        },
                                    },
                                ],
                            },
                        },
                        CanvasNode {
                            id: 12,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::TextInput {
                                label: "Selected:".to_owned(),
                                state_var: "list.selected".to_owned(),
                                hint: "Click an item above".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                    ],
                },
            },
            CanvasNode {
                id: 13,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::Heading {
                    text: "Interactive 2D Canvas".to_owned(),
                },
            },
            CanvasNode {
                id: 14,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::Horizontal {
                    children: vec![
                        CanvasNode {
                            id: 15,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Button {
                                label: "Demo Scene".to_owned(),
                                action_fn: "canvas.demo_scene".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 16,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Button {
                                label: "+ Rect".to_owned(),
                                action_fn: "canvas.add_rect".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 17,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Button {
                                label: "+ Circle".to_owned(),
                                action_fn: "canvas.add_circle".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 18,
                            col_span: 4,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::Button {
                                label: "Clear".to_owned(),
                                action_fn: "canvas.clear".to_owned(),
                            },
                        },
                    ],
                },
            },
            CanvasNode {
                id: 19,
                col_span: 4,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::Canvas {
                    id: "main_canvas".to_owned(),
                    commands_var: "canvas.commands".to_owned(),
                    click_event: "canvas.clicked".to_owned(),
                    height: 300.0,
                    show_grid: true,
                },
            },
            CanvasNode {
                id: 20,
                col_span: 12,
                offset_x: 0.0,
                offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                widget: WidgetNode::GridRow12 {
                    gap: 8.0,
                    show_guides: true,
                    children: vec![
                        CanvasNode {
                            id: 21,
                            col_span: 6,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::TextInput {
                                label: "List:".to_owned(),
                                state_var: "list.status".to_owned(),
                                hint: "Ready".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                        CanvasNode {
                            id: 22,
                            col_span: 6,
                            offset_x: 0.0,
                            offset_y: 0.0,
                width: 0.0,
                height: 0.0,
                free_pos: false,
                text_color: None,
                bg_color: None,
                text_style: crate::model::TextStyleSpec::default(),
                            widget: WidgetNode::TextInput {
                                label: "Canvas:".to_owned(),
                                state_var: "canvas.status".to_owned(),
                                hint: "Click canvas to plot".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                    ],
                },
            },
        ];

        let enabled_modules = vec![
            "file_picker".to_owned(),
            "open_external".to_owned(),
            "list_manager".to_owned(),
            "canvas_engine".to_owned(),
        ];
        let theme = ThemeConfig::warm_slate();

        let projects_dir = Path::new("projects");
        let _ = fs::create_dir_all(projects_dir);
        let project = ProjectFile {
            next_id: 23,
            nodes: nodes.clone(),
            extra_deps: Vec::new(),
            theme: theme.clone(),
            enabled_modules: enabled_modules.clone(),
            assets: Vec::new(),
        };
        let json = serde_json::to_string_pretty(&project).expect("serialize project");
        fs::write(projects_dir.join("file_manager_canvas.json"), json)
            .expect("write project json");

        let out_dir = Path::new("/Users/annesaxon/.gemini/antigravity/scratch/file_manager_demo");
        let report = scaffold_project(
            out_dir,
            "file_manager_demo",
            &nodes,
            &theme,
            &[],
            &enabled_modules,
            &[],
            &[],
        )
        .expect("scaffold should succeed");
        assert_eq!(report.module_count, 4);
        assert!(out_dir.join("src/modules/list_manager.rs").is_file());
        assert!(out_dir.join("src/modules/canvas_engine.rs").is_file());
    }
}
