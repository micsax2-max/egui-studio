use crate::ast_import::import_from_rust_source;
use crate::codegen::generate_rust_code;
use crate::external_modules::{
    import_external_module, load_external_modules, ExternalModuleSpec,
};
use crate::model::{
    reassign_ids, sanitize_ident, AssetEntry, AssetKind, CanvasNode, CargoDependency, MenuItemSpec,
    MenuSpec, PrefabFile, ProjectFile, WidgetNode,
};
use crate::module_catalog::{
    collect_suggested_keys, create_live_module, ModuleCategory, MODULE_CATALOG,
};
use crate::modules::{DataBus, MiniModule};
use crate::prefabs::{delete_prefab_file, load_all_prefabs, save_prefab};
use crate::scaffold::{scaffold_project, RunnerConsole};
use crate::theme_editor::ThemeConfig;
use eframe::egui;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LeftTab {
    Palette,
    Prefabs,
    Modules,
    Assets,
}

enum TreeAction {
    Delete(usize),
    MoveUp(usize),
    MoveDown(usize),
    SaveAsPrefab(usize),
}

struct PrefabModalState {
    node: CanvasNode,
    name: String,
    description: String,
    deps_text: String,
}

pub struct VisualBuilderApp {
    next_id: usize,
    nodes: Vec<CanvasNode>,
    selected_id: Option<usize>,

    // Undo / Redo history
    undo_stack: Vec<Vec<CanvasNode>>,
    redo_stack: Vec<Vec<CanvasNode>>,

    // Preview runtime state (live DataBus + active MiniModules)
    preview_bus: DataBus,
    enabled_modules: Vec<String>,
    live_modules: Vec<Box<dyn MiniModule>>,
    external_modules: Vec<ExternalModuleSpec>,
    show_module_manager: bool,
    preview_log: String,

    // Tabs
    left_tab: LeftTab,

    // Prefabs, Assets & Extra Cargo.toml Dependencies
    prefabs: Vec<PrefabFile>,
    assets: Vec<AssetEntry>,
    preview_textures: HashMap<String, egui::TextureHandle>,
    extra_deps: Vec<CargoDependency>,
    prefab_modal: Option<PrefabModalState>,

    // Code Preview / Export / Scaffold / Runner
    show_export_window: bool,
    exported_code: String,
    last_export_dir: Option<PathBuf>,
    app_name: String,
    last_project_dir: Option<PathBuf>,
    console: RunnerConsole,
    pending_ai_error: Option<String>,
}

impl Default for VisualBuilderApp {
    fn default() -> Self {
        let mut app = Self {
            next_id: 1,
            nodes: Vec::new(),
            selected_id: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            preview_bus: DataBus::default(),
            enabled_modules: vec![
                "file_picker".to_owned(),
                "config_saver".to_owned(),
                "file_io".to_owned(),
                "clipboard".to_owned(),
                "open_external".to_owned(),
                "timer_ticker".to_owned(),
            ],
            live_modules: Vec::new(),
            external_modules: load_external_modules(),
            show_module_manager: false,
            preview_log: "Click widgets in the live preview to test them.".to_owned(),
            left_tab: LeftTab::Palette,
            prefabs: load_all_prefabs(),
            assets: Vec::new(),
            preview_textures: HashMap::new(),
            extra_deps: Vec::new(),
            prefab_modal: None,
            show_export_window: false,
            exported_code: String::new(),
            last_export_dir: None,
            app_name: "my_egui_app".to_owned(),
            last_project_dir: None,
            console: RunnerConsole::default(),
            pending_ai_error: None,
        };

        // Starter layout demonstrating a menu bar, window, inputs, slider, combo, and button row
        let menu_id = app.alloc_id();
        app.nodes.push(CanvasNode {
            id: menu_id,
            widget: WidgetNode::TopMenuBar {
                menus: vec![MenuSpec {
                    title: "File".to_owned(),
                    items: vec![
                        MenuItemSpec {
                            label: "New Project".to_owned(),
                            action_fn: "on_new_project".to_owned(),
                        },
                        MenuItemSpec {
                            label: "Save".to_owned(),
                            action_fn: "on_save".to_owned(),
                        },
                    ],
                }],
            },
        });

        let heading_id = app.alloc_id();
        let switch_id = app.alloc_id();
        let input_id = app.alloc_id();
        let slider_id = app.alloc_id();
        let combo_id = app.alloc_id();
        let apply_btn_id = app.alloc_id();
        let reset_btn_id = app.alloc_id();
        let row_id = app.alloc_id();
        let win_id = app.alloc_id();

        app.nodes.push(CanvasNode {
            id: win_id,
            widget: WidgetNode::Window {
                title: "Settings".to_owned(),
                open_var: "show_settings".to_owned(),
                children: vec![
                    CanvasNode {
                        id: heading_id,
                        widget: WidgetNode::Heading {
                            text: "Preferences".to_owned(),
                        },
                    },
                    CanvasNode {
                        id: switch_id,
                        widget: WidgetNode::Switch {
                            label: "Enable Dark Mode".to_owned(),
                            state_var: "dark_mode".to_owned(),
                        },
                    },
                    CanvasNode {
                        id: input_id,
                        widget: WidgetNode::TextInput {
                            label: "Username".to_owned(),
                            state_var: "username".to_owned(),
                            hint: "Enter name...".to_owned(),
                            multiline: false,
                            code_editor: false,
                        },
                    },
                    CanvasNode {
                        id: slider_id,
                        widget: WidgetNode::Slider {
                            label: "UI Scale".to_owned(),
                            state_var: "ui_scale".to_owned(),
                            min: 0.5,
                            max: 2.0,
                        },
                    },
                    CanvasNode {
                        id: combo_id,
                        widget: WidgetNode::ComboBox {
                            label: "Quality".to_owned(),
                            state_var: "quality_preset".to_owned(),
                            options: vec![
                                "Low".to_owned(),
                                "Medium".to_owned(),
                                "High".to_owned(),
                                "Ultra".to_owned(),
                            ],
                        },
                    },
                    CanvasNode {
                        id: row_id,
                        widget: WidgetNode::Horizontal {
                            children: vec![
                                CanvasNode {
                                    id: apply_btn_id,
                                    widget: WidgetNode::Button {
                                        label: "Apply".to_owned(),
                                        action_fn: "on_apply_settings".to_owned(),
                                    },
                                },
                                CanvasNode {
                                    id: reset_btn_id,
                                    widget: WidgetNode::Button {
                                        label: "Reset".to_owned(),
                                        action_fn: "on_reset_settings".to_owned(),
                                    },
                                },
                            ],
                        },
                    },
                ],
            },
        });

        app.preview_bus.bools.insert("show_settings".to_owned(), true);
        app.preview_bus.bools.insert("dark_mode".to_owned(), true);
        app.preview_bus.floats.insert("ui_scale".to_owned(), 1.0);
        app.preview_bus.usizes.insert("quality_preset".to_owned(), 2);
        app.rebuild_live_modules();
        app.selected_id = Some(win_id);
        app
    }
}

impl VisualBuilderApp {
    pub fn generate_rust_code(&self) -> String {
        generate_rust_code(&self.nodes, &self.assets)
    }

    pub fn reload_external_modules(&mut self, enable_id: Option<String>) {
        self.external_modules = load_external_modules();
        if let Some(id) = enable_id {
            if !self.enabled_modules.contains(&id) {
                self.enabled_modules.push(id.clone());
            }
            self.preview_log = format!("Registered AI-generated MiniModule '{}'.", id);
        }
    }

    pub fn take_ai_fix_request(&mut self) -> Option<String> {
        self.pending_ai_error.take()
    }

    fn rebuild_live_modules(&mut self) {
        self.live_modules = self
            .enabled_modules
            .iter()
            .filter_map(|id| create_live_module(id))
            .collect();
    }
    fn alloc_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    // --- Undo / Redo ---

    fn push_undo(&mut self) {
        self.undo_stack.push(self.nodes.clone());
        if self.undo_stack.len() > 64 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.nodes.clone());
            self.nodes = prev;
            self.preview_log = "Undid last layout change.".to_owned();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.nodes.clone());
            self.nodes = next;
            self.preview_log = "Redid layout change.".to_owned();
        }
    }

    // --- Tree Operations ---

    /// Adds a widget inside the selected container or at root.
    fn add_widget(&mut self, widget: WidgetNode) {
        self.push_undo();
        let id = self.alloc_id();
        let new_node = CanvasNode { id, widget };

        if !new_node.widget.is_root_only() {
            if let Some(sel_id) = self.selected_id {
                if let Some(target) = Self::find_node_mut(&mut self.nodes, sel_id) {
                    if let Some(children) = target.widget.children_mut() {
                        children.push(new_node);
                        self.selected_id = Some(id);
                        return;
                    }
                }
            }
        }

        self.nodes.push(new_node);
        self.selected_id = Some(id);
    }

    fn drop_prefab(&mut self, prefab: &PrefabFile) {
        self.push_undo();
        let mut cloned = prefab.root.clone();
        reassign_ids(&mut cloned, &mut self.next_id);
        let new_id = cloned.id;

        // Merge any bundled Cargo.toml dependencies
        let mut added_deps = Vec::new();
        for dep in &prefab.dependencies {
            if !self
                .extra_deps
                .iter()
                .any(|d| d.crate_name == dep.crate_name)
            {
                self.extra_deps.push(dep.clone());
                added_deps.push(dep.crate_name.clone());
            }
        }

        self.init_preview_defaults(std::slice::from_ref(&cloned));

        let mut inserted = false;
        if !cloned.widget.is_root_only() {
            if let Some(sel_id) = self.selected_id {
                if let Some(target) = Self::find_node_mut(&mut self.nodes, sel_id) {
                    if let Some(children) = target.widget.children_mut() {
                        children.push(cloned.clone());
                        inserted = true;
                    }
                }
            }
        }
        if !inserted {
            self.nodes.push(cloned);
        }

        self.selected_id = Some(new_id);
        self.preview_log = if added_deps.is_empty() {
            format!("Dropped prefab '{}'.", prefab.name)
        } else {
            format!(
                "Dropped prefab '{}' (added Cargo deps: {}).",
                prefab.name,
                added_deps.join(", ")
            )
        };
    }

    fn find_node_clone(nodes: &[CanvasNode], id: usize) -> Option<CanvasNode> {
        for node in nodes {
            if node.id == id {
                return Some(node.clone());
            }
            if let Some(children) = node.widget.children() {
                if let Some(found) = Self::find_node_clone(children, id) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn find_node_mut(nodes: &mut [CanvasNode], id: usize) -> Option<&mut CanvasNode> {
        for node in nodes {
            if node.id == id {
                return Some(node);
            }
            if let Some(children) = node.widget.children_mut() {
                if let Some(found) = Self::find_node_mut(children, id) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn remove_node(nodes: &mut Vec<CanvasNode>, id: usize) -> bool {
        if let Some(pos) = nodes.iter().position(|n| n.id == id) {
            nodes.remove(pos);
            return true;
        }
        for node in nodes.iter_mut() {
            if let Some(children) = node.widget.children_mut() {
                if Self::remove_node(children, id) {
                    return true;
                }
            }
        }
        false
    }

    fn move_node(nodes: &mut Vec<CanvasNode>, id: usize, delta: isize) -> bool {
        if let Some(pos) = nodes.iter().position(|n| n.id == id) {
            let new_pos = pos as isize + delta;
            if new_pos >= 0 && (new_pos as usize) < nodes.len() {
                nodes.swap(pos, new_pos as usize);
            }
            return true;
        }
        for node in nodes.iter_mut() {
            if let Some(children) = node.widget.children_mut() {
                if Self::move_node(children, id, delta) {
                    return true;
                }
            }
        }
        false
    }

    fn init_preview_defaults(&mut self, nodes: &[CanvasNode]) {
        for node in nodes {
            match &node.widget {
                WidgetNode::Window {
                    open_var, children, ..
                } => {
                    self.preview_bus
                        .bools
                        .entry(open_var.clone())
                        .or_insert(true);
                    self.init_preview_defaults(children);
                }
                WidgetNode::SidePanel { children, .. }
                | WidgetNode::Horizontal { children }
                | WidgetNode::Vertical { children }
                | WidgetNode::ScrollArea { children, .. }
                | WidgetNode::Grid { children, .. }
                | WidgetNode::CollapsingHeader { children, .. } => {
                    self.init_preview_defaults(children);
                }
                WidgetNode::Slider { state_var, min, .. } => {
                    self.preview_bus
                        .floats
                        .entry(state_var.clone())
                        .or_insert(*min);
                }
                WidgetNode::ComboBox { state_var, .. } => {
                    self.preview_bus
                        .usizes
                        .entry(state_var.clone())
                        .or_insert(0);
                }
                _ => {}
            }
        }
    }

    // --- Project Save / Load, AST Import, Export & Scaffold ---

    fn save_project_json(&mut self, theme: &ThemeConfig) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("layout.json")
            .add_filter("egui Studio Project", &["json"])
            .save_file()
        else {
            return;
        };

        let project = ProjectFile {
            next_id: self.next_id,
            nodes: self.nodes.clone(),
            extra_deps: self.extra_deps.clone(),
            theme: theme.clone(),
            enabled_modules: self.enabled_modules.clone(),
            assets: self.assets.clone(),
        };

        match serde_json::to_string_pretty(&project) {
            Ok(json) => match fs::write(&path, json) {
                Ok(_) => self.preview_log = format!("Saved project to {}", path.display()),
                Err(err) => self.preview_log = format!("Failed to save project: {}", err),
            },
            Err(err) => self.preview_log = format!("Failed to serialize project: {}", err),
        }
    }

    fn load_project_json(&mut self, theme: &mut ThemeConfig) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("egui Studio Project", &["json"])
            .pick_file()
        else {
            return;
        };

        match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<ProjectFile>(&raw) {
                Ok(project) => {
                    self.push_undo();
                    self.next_id = project.next_id.max(1);
                    self.nodes = project.nodes;
                    self.extra_deps = project.extra_deps;
                    self.enabled_modules = project.enabled_modules;
                    self.assets = project.assets;
                    self.preview_textures.clear();
                    self.rebuild_live_modules();
                    *theme = project.theme;
                    self.selected_id = self.nodes.first().map(|n| n.id);
                    self.preview_bus = DataBus::default();
                    let snapshot = self.nodes.clone();
                    self.init_preview_defaults(&snapshot);
                    self.preview_log = format!("Loaded project from {}", path.display());
                }
                Err(err) => self.preview_log = format!("Invalid project JSON: {}", err),
            },
            Err(err) => self.preview_log = format!("Failed to read project file: {}", err),
        }
    }

    /// Parses a Rust source file with `syn` and loads its reconstructed egui widget tree.
    pub fn import_rust_file(&mut self, path: &Path) {
        match fs::read_to_string(path) {
            Ok(source) => match import_from_rust_source(&source, 1) {
                Ok((nodes, next_id)) => {
                    if nodes.is_empty() {
                        self.preview_log = format!(
                            "Parsed {} with syn, but no supported egui widgets were found.",
                            path.display()
                        );
                        return;
                    }
                    self.push_undo();
                    let count = nodes.len();
                    self.nodes = nodes;
                    self.next_id = next_id;
                    self.selected_id = self.nodes.first().map(|n| n.id);
                    self.preview_bus = DataBus::default();
                    let snapshot = self.nodes.clone();
                    self.init_preview_defaults(&snapshot);
                    self.preview_log = format!(
                        "Imported {} top-level node(s) from {} via syn AST.",
                        count,
                        path.display()
                    );
                }
                Err(err) => {
                    self.preview_log = format!("AST import error: {}", err);
                }
            },
            Err(err) => {
                self.preview_log = format!("Failed to read {}: {}", path.display(), err);
            }
        }
    }

    fn import_rust_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Rust Source", &["rs"])
            .pick_file()
        {
            self.import_rust_file(&path);
        }
    }

    fn export_to_ui_layout_file(&mut self) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new()
            .set_file_name("ui_layout.rs")
            .add_filter("Rust Source", &["rs"]);

        if let Some(dir) = &self.last_export_dir {
            if dir.exists() {
                dialog = dialog.set_directory(dir);
            }
        } else {
            let default_src = Path::new("./src");
            if default_src.exists() {
                dialog = dialog.set_directory(default_src);
            }
        }

        let path = dialog.save_file()?;
        let code = generate_rust_code(&self.nodes, &self.assets);
        match fs::write(&path, &code) {
            Ok(_) => {
                self.exported_code = code;
                let parent_dir = path
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."));
                self.last_export_dir = Some(parent_dir.clone());
                self.preview_log = format!(
                    "Exported to {} and scanned in Theme Inspector.",
                    path.display()
                );
                Some(parent_dir)
            }
            Err(err) => {
                self.preview_log = format!("Failed to export {}: {}", path.display(), err);
                None
            }
        }
    }

    fn scaffold_project_dialog(&mut self, theme: &ThemeConfig) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = &self.last_project_dir {
            if dir.exists() {
                dialog = dialog.set_directory(dir);
            }
        }
        let folder = dialog.pick_folder()?;
        self.scaffold_into_dir(&folder, theme)
    }

    /// Exports a complete runnable Cargo project (Cargo.toml, src/main.rs, src/ui_layout.rs,
    /// src/theme.rs, and all enabled built-in + external MiniModules) into `folder`.
    pub fn scaffold_into_folder(
        &mut self,
        folder: &Path,
        project_name: &str,
        theme: &ThemeConfig,
    ) -> Result<PathBuf, String> {
        let name = if project_name.trim().is_empty() {
            folder
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("my_egui_app")
        } else {
            project_name.trim()
        };
        self.app_name = name.to_owned();

        let report = scaffold_project(
            folder,
            name,
            &self.nodes,
            theme,
            &self.extra_deps,
            &self.enabled_modules,
            &self.external_modules,
            &self.assets,
        )?;
        self.last_project_dir = Some(report.project_dir.clone());
        self.last_export_dir = Some(report.src_dir.clone());
        self.preview_log = format!(
            "Scaffolded '{}' at {} with {} MiniModule(s).",
            name,
            report.project_dir.display(),
            report.module_count
        );
        Ok(report.src_dir)
    }

    fn scaffold_into_dir(&mut self, folder: &Path, theme: &ThemeConfig) -> Option<PathBuf> {
        let app_name = folder
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.app_name)
            .to_owned();

        match self.scaffold_into_folder(folder, &app_name, theme) {
            Ok(src_dir) => Some(src_dir),
            Err(err) => {
                self.preview_log = format!("Scaffold failed: {}", err);
                None
            }
        }
    }

    fn run_generated_app(&mut self, theme: &ThemeConfig) {
        let target_dir = if let Some(dir) = self.last_project_dir.clone() {
            // Re-sync ui_layout.rs, theme.rs, Cargo.toml before running (app_logic.rs is preserved)
            let _ = self.scaffold_into_dir(&dir, theme);
            dir
        } else if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            if self.scaffold_into_dir(&folder, theme).is_none() {
                return;
            }
            folder
        } else {
            return;
        };

        self.console.start_cargo_run(target_dir);
    }

    // --- Live Preview Rendering ---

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

    fn render_preview_node(
        node: &CanvasNode,
        ui: &mut egui::Ui,
        bus: &mut DataBus,
        assets: &[AssetEntry],
        textures: &mut HashMap<String, egui::TextureHandle>,
        log: &mut String,
    ) {
        match &node.widget {
            WidgetNode::Horizontal { children } => {
                ui.horizontal(|ui| {
                    for child in children {
                        Self::render_preview_node(child, ui, bus, assets, textures, log);
                    }
                });
            }
            WidgetNode::Vertical { children } => {
                ui.vertical(|ui| {
                    for child in children {
                        Self::render_preview_node(child, ui, bus, assets, textures, log);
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
                        Self::render_preview_node(child, ui, bus, assets, textures, log);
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
                            Self::render_preview_node(child, ui, bus, assets, textures, log);
                            if (idx + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                        if !children.is_empty() && children.len() % cols != 0 {
                            ui.end_row();
                        }
                    });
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
                            Self::render_preview_node(child, ui, bus, assets, textures, log);
                        }
                    });
            }
            WidgetNode::Heading { text } => {
                ui.heading(text);
            }
            WidgetNode::Button { label, action_fn } => {
                if ui.button(label).clicked() {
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
                let mut draw_edit = |ui: &mut egui::Ui| {
                    let val = bus.strings.entry(state_var.clone()).or_default();
                    let mut edit = if *multiline {
                        egui::TextEdit::multiline(val).desired_width(f32::INFINITY)
                    } else {
                        egui::TextEdit::singleline(val)
                    };
                    if *code_editor {
                        edit = edit.code_editor();
                    }
                    if !hint.is_empty() {
                        edit = edit.hint_text(hint);
                    }
                    if ui.add(edit).changed() {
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
            WidgetNode::TopMenuBar { .. }
            | WidgetNode::SidePanel { .. }
            | WidgetNode::Window { .. } => {}
        }
    }

    // --- Hierarchy Tree & Inspector ---

    fn render_tree_item(
        &mut self,
        ui: &mut egui::Ui,
        node: &CanvasNode,
        idx: usize,
        sibling_count: usize,
        action: &mut Option<TreeAction>,
    ) {
        let is_selected = self.selected_id == Some(node.id);
        ui.horizontal(|ui| {
            let resp = ui.selectable_label(is_selected, node.display_name());
            if resp.clicked() {
                self.selected_id = Some(node.id);
            }
            resp.context_menu(|ui| {
                if ui.button("📦 Save Subtree as Prefab...").clicked() {
                    *action = Some(TreeAction::SaveAsPrefab(node.id));
                    ui.close_menu();
                }
                if ui.button("🗑 Delete").clicked() {
                    *action = Some(TreeAction::Delete(node.id));
                    ui.close_menu();
                }
            });

            if ui
                .add_enabled(idx > 0, egui::Button::new("▲").small())
                .clicked()
            {
                *action = Some(TreeAction::MoveUp(node.id));
            }
            if ui
                .add_enabled(idx + 1 < sibling_count, egui::Button::new("▼").small())
                .clicked()
            {
                *action = Some(TreeAction::MoveDown(node.id));
            }
            if ui.small_button("✕").clicked() {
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

    fn render_inspector(&mut self, ui: &mut egui::Ui) {
        ui.heading("Inspector");
        ui.separator();

        let suggestions = collect_suggested_keys(&self.enabled_modules, &self.external_modules);

        let Some(sel_id) = self.selected_id else {
            ui.label("Select a widget from the hierarchy to edit its properties.");
            return;
        };

        let Some(node) = Self::find_node_mut(&mut self.nodes, sel_id) else {
            ui.label("Selected widget not found.");
            return;
        };

        match &mut node.widget {
            WidgetNode::TopMenuBar { menus } => {
                ui.strong("Top Menu Bar");
                if ui.button("+ Add Menu").clicked() {
                    menus.push(MenuSpec {
                        title: "Menu".to_owned(),
                        items: vec![MenuItemSpec {
                            label: "Action".to_owned(),
                            action_fn: "menu.action".to_owned(),
                        }],
                    });
                }
                ui.add_space(6.0);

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
                        for (i_idx, item) in menu.items.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label("Item:");
                                ui.text_edit_singleline(&mut item.label);
                            });
                            ui.label("Event Key:");
                            Self::key_picker_ui(
                                ui,
                                &mut item.action_fn,
                                &suggestions.events,
                                &format!("menu_ev_{}_{}", m_idx, i_idx),
                            );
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
                ui.text_edit_singleline(text);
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
        }
    }

    fn render_palette(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Select a container to nest widgets inside it.")
                .small()
                .italics(),
        );
        ui.add_space(4.0);

        ui.strong("Root Containers");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Menu Bar").clicked() {
                self.add_widget(WidgetNode::TopMenuBar {
                    menus: vec![MenuSpec {
                        title: "File".to_owned(),
                        items: vec![MenuItemSpec {
                            label: "Open".to_owned(),
                            action_fn: "on_open".to_owned(),
                        }],
                    }],
                });
            }
            if ui.button("+ SidePanel").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::SidePanel {
                    id: format!("side_panel_{}", n),
                    is_left: true,
                    default_width: 200.0,
                    children: Vec::new(),
                });
            }
            if ui.button("+ Window").clicked() {
                let n = self.next_id;
                let open_var = format!("show_window_{}", n);
                self.preview_bus.bools.insert(open_var.clone(), true);
                self.add_widget(WidgetNode::Window {
                    title: format!("Window {}", n),
                    open_var,
                    children: Vec::new(),
                });
            }
        });

        ui.add_space(4.0);
        ui.strong("Layout");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Horizontal").clicked() {
                self.add_widget(WidgetNode::Horizontal {
                    children: Vec::new(),
                });
            }
            if ui.button("+ Vertical").clicked() {
                self.add_widget(WidgetNode::Vertical {
                    children: Vec::new(),
                });
            }
            if ui.button("+ ScrollArea").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::ScrollArea {
                    id: format!("scroll_{}", n),
                    vertical: true,
                    horizontal: false,
                    max_height: 240.0,
                    children: Vec::new(),
                });
            }
            if ui.button("+ Grid").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Grid {
                    id: format!("grid_{}", n),
                    num_columns: 2,
                    striped: true,
                    children: Vec::new(),
                });
            }
            if ui.button("+ Collapsing").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::CollapsingHeader {
                    title: format!("Section {}", n),
                    default_open: true,
                    children: Vec::new(),
                });
            }
        });

        ui.add_space(4.0);
        ui.strong("Widgets");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Heading").clicked() {
                self.add_widget(WidgetNode::Heading {
                    text: "Section Title".to_owned(),
                });
            }
            if ui.button("+ Button").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Button {
                    label: format!("Button {}", n),
                    action_fn: format!("on_button_{}", n),
                });
            }
            if ui.button("+ Switch").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Switch {
                    label: format!("Option {}", n),
                    state_var: format!("option_{}", n),
                });
            }
            if ui.button("+ Text Input").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::TextInput {
                    label: format!("Field {}", n),
                    state_var: format!("input_{}", n),
                    hint: "Type here...".to_owned(),
                    multiline: false,
                    code_editor: false,
                });
            }
            if ui.button("+ Code Editor").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::TextInput {
                    label: String::new(),
                    state_var: format!("code_{}", n),
                    hint: "// Write code here...".to_owned(),
                    multiline: true,
                    code_editor: true,
                });
            }
            if ui.button("+ Slider").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Slider {
                    label: format!("Value {}", n),
                    state_var: format!("slider_{}", n),
                    min: 0.0,
                    max: 100.0,
                });
            }
            if ui.button("+ ComboBox").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::ComboBox {
                    label: format!("Choice {}", n),
                    state_var: format!("choice_{}", n),
                    options: vec!["Option A".to_owned(), "Option B".to_owned()],
                });
            }
            if ui.button("+ Image").clicked() {
                let default_id = self
                    .assets
                    .iter()
                    .find(|a| a.kind == AssetKind::Image)
                    .map(|a| a.id.clone())
                    .unwrap_or_default();
                self.add_widget(WidgetNode::Image {
                    asset_id: default_id,
                    max_width: 240.0,
                    max_height: 0.0,
                    rounding: 6.0,
                });
            }
            if ui.button("+ ListView").clicked() {
                self.add_widget(WidgetNode::ListView {
                    label: "Items".to_owned(),
                    items_var: "list.items".to_owned(),
                    selected_var: "list.selected".to_owned(),
                    on_select_event: "list.item_clicked".to_owned(),
                    max_height: 180.0,
                });
            }
            if ui.button("+ Canvas").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Canvas {
                    id: format!("canvas_{}", n),
                    commands_var: "canvas.commands".to_owned(),
                    click_event: "canvas.clicked".to_owned(),
                    height: 240.0,
                    show_grid: true,
                });
            }
        });
    }

    fn import_asset_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Assets (Images, Fonts, Audio)",
                &["png", "jpg", "jpeg", "webp", "svg", "ttf", "otf", "wav", "ogg", "mp3"],
            )
            .pick_file()
        {
            let file_name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("asset");
            let mut id = sanitize_ident(stem);
            let mut suffix = 2usize;
            while self.assets.iter().any(|a| a.id == id) {
                id = format!("{}_{}", sanitize_ident(stem), suffix);
                suffix += 1;
            }
            let kind = AssetKind::from_extension(ext);
            self.assets.push(AssetEntry {
                id: id.clone(),
                kind,
                source_path: path.display().to_string(),
                file_name: file_name.clone(),
            });
            self.preview_log = format!("Imported asset '{}' ({}).", id, file_name);
        }
    }

    fn render_assets_panel(&mut self, ui: &mut egui::Ui, theme: &mut ThemeConfig) {
        ui.horizontal(|ui| {
            if ui.button("+ Import Asset...").clicked() {
                self.import_asset_dialog();
            }
        });
        ui.label(
            egui::RichText::new("PNG/JPG/WebP/SVG, TTF/OTF fonts, WAV/OGG/MP3 audio.")
                .small()
                .italics(),
        );
        ui.add_space(4.0);

        let mut remove_idx = None;
        let mut add_image_id: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("assets_list_scroll")
            .max_height(250.0)
            .show(ui, |ui| {
                for (idx, asset) in self.assets.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(asset.kind.badge());
                            ui.text_edit_singleline(&mut asset.id);
                            if ui.small_button("✕").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                        ui.label(egui::RichText::new(&asset.file_name).small().monospace());
                        ui.horizontal(|ui| match asset.kind {
                            AssetKind::Image => {
                                if ui.small_button("+ Add to Canvas").clicked() {
                                    add_image_id = Some(asset.id.clone());
                                }
                            }
                            AssetKind::Font => {
                                if ui.small_button("Apply to Theme").clicked() {
                                    theme.custom_font_path = Some(asset.source_path.clone());
                                    theme.custom_font_file = Some(asset.file_name.clone());
                                }
                            }
                            AssetKind::Audio => {
                                ui.label(
                                    egui::RichText::new(format!("assets/{}", asset.file_name))
                                        .small()
                                        .italics(),
                                );
                            }
                        });
                    });
                }
            });

        if let Some(id) = add_image_id {
            self.add_widget(WidgetNode::Image {
                asset_id: id,
                max_width: 240.0,
                max_height: 0.0,
                rounding: 6.0,
            });
        }
        if let Some(idx) = remove_idx {
            let removed = self.assets.remove(idx);
            self.preview_textures.remove(&removed.source_path);
        }
    }

    fn render_prefabs_library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Right-click any node below to save it as a prefab.")
                    .small()
                    .italics(),
            );
            if ui.small_button("🔄").on_hover_text("Reload prefabs/").clicked() {
                self.prefabs = load_all_prefabs();
            }
        });
        ui.add_space(4.0);

        let mut drop_idx = None;
        let mut delete_name: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("prefabs_list_scroll")
            .max_height(210.0)
            .show(ui, |ui| {
                for (idx, prefab) in self.prefabs.iter().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&prefab.name);
                            if ui.small_button("+ Drop").clicked() {
                                drop_idx = Some(idx);
                            }
                            if ui.small_button("✕").on_hover_text("Delete prefab file").clicked() {
                                delete_name = Some(prefab.name.clone());
                            }
                        });
                        if !prefab.description.is_empty() {
                            ui.label(egui::RichText::new(&prefab.description).small());
                        }
                        if !prefab.dependencies.is_empty() {
                            let deps: Vec<String> = prefab
                                .dependencies
                                .iter()
                                .map(|d| format!("{}={}", d.crate_name, d.version))
                                .collect();
                            ui.label(
                                egui::RichText::new(format!("Cargo: {}", deps.join(", ")))
                                    .small()
                                    .monospace(),
                            );
                        }
                    });
                }
            });

        if let Some(idx) = drop_idx {
            let prefab = self.prefabs[idx].clone();
            self.drop_prefab(&prefab);
        }
        if let Some(name) = delete_name {
            delete_prefab_file(&name);
            self.prefabs = load_all_prefabs();
        }

        if !self.extra_deps.is_empty() {
            ui.add_space(4.0);
            ui.strong("Bundled Cargo.toml Crates");
            let mut remove_dep = None;
            for (idx, dep) in self.extra_deps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{} = \"{}\"", dep.crate_name, dep.version));
                    if ui.small_button("✕").clicked() {
                        remove_dep = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove_dep {
                self.extra_deps.remove(idx);
            }
        }
    }

    fn import_external_module_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Rust Source", &["rs"])
            .pick_file()
        {
            match import_external_module(&path) {
                Ok(spec) => {
                    if !self.enabled_modules.contains(&spec.id) {
                        self.enabled_modules.push(spec.id.clone());
                    }
                    self.external_modules = load_external_modules();
                    self.preview_log = format!(
                        "Imported external module '{}' into modules_lib/ ({} event(s), {} string key(s)).",
                        spec.display_name,
                        spec.event_keys.len(),
                        spec.string_keys.len()
                    );
                }
                Err(err) => {
                    self.preview_log = format!("External module import failed: {}", err);
                }
            }
        }
    }

    fn render_modules_manager(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .small_button("📥 Import .rs Module")
                .on_hover_text("Import any .rs snippet into modules_lib/ as a reusable external MiniModule")
                .clicked()
            {
                self.import_external_module_dialog();
            }
            if ui
                .small_button("🔄")
                .on_hover_text("Reload modules_lib/")
                .clicked()
            {
                self.external_modules = load_external_modules();
            }
        });
        ui.add_space(4.0);

        let mut changed = false;
        egui::ScrollArea::vertical()
            .id_salt("modules_manager_scroll")
            .max_height(260.0)
            .show(ui, |ui| {
                for category in ModuleCategory::ALL {
                    ui.add_space(4.0);
                    ui.strong(category.label());
                    for spec in MODULE_CATALOG.iter().filter(|m| m.category == category) {
                        let mut is_enabled = self.enabled_modules.iter().any(|id| id == spec.id);
                        ui.group(|ui| {
                            if ui
                                .checkbox(
                                    &mut is_enabled,
                                    egui::RichText::new(spec.display_name).strong(),
                                )
                                .changed()
                            {
                                if is_enabled {
                                    self.enabled_modules.push(spec.id.to_owned());
                                } else {
                                    self.enabled_modules.retain(|id| id != spec.id);
                                }
                                changed = true;
                            }
                            ui.label(egui::RichText::new(spec.description).small());
                            if !spec.dependencies.is_empty() {
                                let crates: Vec<&str> =
                                    spec.dependencies.iter().map(|(k, _)| *k).collect();
                                ui.label(
                                    egui::RichText::new(format!("Cargo: {}", crates.join(", ")))
                                        .small()
                                        .monospace(),
                                );
                            }
                            if !spec.event_keys.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Events: {}",
                                        spec.event_keys.join(", ")
                                    ))
                                    .small()
                                    .monospace(),
                                );
                            }
                            let mut data_keys = Vec::new();
                            data_keys.extend_from_slice(spec.string_keys);
                            data_keys.extend_from_slice(spec.float_keys);
                            data_keys.extend_from_slice(spec.bool_keys);
                            if !data_keys.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("Keys: {}", data_keys.join(", ")))
                                        .small()
                                        .monospace(),
                                );
                            }
                        });
                    }
                }
            });

        if changed {
            self.rebuild_live_modules();
            self.preview_log = format!(
                "Active MiniModules: {} enabled.",
                self.enabled_modules.len()
            );
        }
    }

    fn render_module_manager_window(&mut self, ctx: &egui::Context) {
        if !self.show_module_manager {
            return;
        }

        let mut open = self.show_module_manager;
        let mut changed = false;

        egui::Window::new("MiniModule Manager")
            .open(&mut open)
            .default_width(440.0)
            .default_height(500.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(
                            "Enable built-in engines or import custom .rs snippets into modules_lib/:",
                        )
                        .italics(),
                    );
                    if ui.button("📥 Import .rs Snippet").clicked() {
                        self.import_external_module_dialog();
                    }
                });
                ui.separator();

                let externals_snapshot = self.external_modules.clone();
                egui::ScrollArea::vertical()
                    .id_salt("module_manager_window_scroll")
                    .show(ui, |ui| {
                        for category in ModuleCategory::ALL {
                            ui.add_space(4.0);
                            ui.strong(category.label());
                            for spec in MODULE_CATALOG.iter().filter(|m| m.category == category) {
                                let mut enabled = self.enabled_modules.iter().any(|id| id == spec.id);
                                ui.group(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut enabled,
                                            egui::RichText::new(spec.display_name).strong(),
                                        )
                                        .changed()
                                    {
                                        if enabled {
                                            self.enabled_modules.push(spec.id.to_owned());
                                        } else {
                                            self.enabled_modules.retain(|id| id != spec.id);
                                        }
                                        changed = true;
                                    }
                                    ui.label(egui::RichText::new(spec.description).small());

                                    if enabled {
                                        let mut all_keys = Vec::new();
                                        all_keys.extend(spec.event_keys.iter().copied());
                                        all_keys.extend(spec.bool_keys.iter().copied());
                                        all_keys.extend(spec.float_keys.iter().copied());
                                        all_keys.extend(spec.string_keys.iter().copied());
                                        all_keys.extend(spec.usize_keys.iter().copied());

                                        if !all_keys.is_empty() {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Keys: {}",
                                                    all_keys.join(", ")
                                                ))
                                                .monospace()
                                                .small(),
                                            );
                                        }
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        }

                        if !externals_snapshot.is_empty() {
                            ui.add_space(6.0);
                            ui.strong("6. Imported External Modules (modules_lib/)");
                            for ext in &externals_snapshot {
                                let mut enabled = self.enabled_modules.iter().any(|id| id == &ext.id);
                                ui.group(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut enabled,
                                            egui::RichText::new(&ext.display_name).strong(),
                                        )
                                        .changed()
                                    {
                                        if enabled {
                                            self.enabled_modules.push(ext.id.clone());
                                        } else {
                                            self.enabled_modules.retain(|id| id != &ext.id);
                                        }
                                        changed = true;
                                    }
                                    ui.label(
                                        egui::RichText::new(ext.source_path.display().to_string())
                                            .small()
                                            .italics(),
                                    );
                                    if enabled {
                                        let mut all_keys = Vec::new();
                                        all_keys.extend(ext.event_keys.iter().cloned());
                                        all_keys.extend(ext.bool_keys.iter().cloned());
                                        all_keys.extend(ext.float_keys.iter().cloned());
                                        all_keys.extend(ext.string_keys.iter().cloned());
                                        all_keys.extend(ext.usize_keys.iter().cloned());
                                        if !all_keys.is_empty() {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Keys: {}",
                                                    all_keys.join(", ")
                                                ))
                                                .monospace()
                                                .small(),
                                            );
                                        }
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        }
                    });
            });

        self.show_module_manager = open;
        if changed {
            self.rebuild_live_modules();
            self.preview_log = format!(
                "Active MiniModules: {} enabled.",
                self.enabled_modules.len()
            );
        }
    }

    fn render_prefab_save_modal(&mut self, ctx: &egui::Context) {
        let Some(modal) = &mut self.prefab_modal else {
            return;
        };

        let mut do_save = false;
        let mut do_cancel = false;

        egui::Window::new("Save Subtree as Prefab")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Prefab Name:");
                ui.text_edit_singleline(&mut modal.name);
                ui.label("Description:");
                ui.text_edit_singleline(&mut modal.description);
                ui.label("Optional Cargo.toml Dependencies (one per line, e.g. `rfd = 0.15`):");
                ui.text_edit_multiline(&mut modal.deps_text);

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        do_cancel = true;
                    }
                    if ui.button("💾 Save to prefabs/").clicked() {
                        do_save = true;
                    }
                });
            });

        if do_save {
            if let Some(modal) = self.prefab_modal.take() {
                let mut dependencies = Vec::new();
                for line in modal.deps_text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        let crate_name = k.trim().to_owned();
                        let version = v.trim().trim_matches('"').to_owned();
                        if !crate_name.is_empty() && !version.is_empty() {
                            dependencies.push(CargoDependency {
                                crate_name,
                                version,
                            });
                        }
                    }
                }
                let prefab = PrefabFile {
                    name: if modal.name.trim().is_empty() {
                        "Custom Prefab".to_owned()
                    } else {
                        modal.name.trim().to_owned()
                    },
                    description: modal.description.trim().to_owned(),
                    dependencies,
                    root: modal.node,
                };
                match save_prefab(&prefab) {
                    Ok(path) => {
                        self.prefabs = load_all_prefabs();
                        self.left_tab = LeftTab::Prefabs;
                        self.preview_log = format!("Saved prefab to {}", path.display());
                    }
                    Err(err) => {
                        self.preview_log = err;
                    }
                }
            }
        } else if do_cancel {
            self.prefab_modal = None;
        }
    }

    /// Renders Design Mode. Returns `Some(dir)` if the user exported/scaffolded a project
    /// so `StudioApp` can auto-scan that directory in Theme Inspector Mode.
    pub fn show(&mut self, ctx: &egui::Context, theme: &mut ThemeConfig) -> Option<PathBuf> {
        let mut exported_dir: Option<PathBuf> = None;

        // Keyboard shortcuts: Ctrl/Cmd+Z for Undo, Ctrl/Cmd+Y or Ctrl/Cmd+Shift+Z for Redo
        if !ctx.wants_keyboard_input() {
            let (undo_pressed, redo_pressed) = ctx.input(|i| {
                let undo = i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z);
                let redo = (i.modifiers.command && i.key_pressed(egui::Key::Y))
                    || (i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z));
                (undo, redo)
            });
            if undo_pressed {
                self.undo();
            } else if redo_pressed {
                self.redo();
            }
        }

        // Top Builder Toolbar
        egui::TopBottomPanel::top("builder_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!self.undo_stack.is_empty(), egui::Button::new("↩ Undo"))
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(!self.redo_stack.is_empty(), egui::Button::new("↪ Redo"))
                    .clicked()
                {
                    self.redo();
                }

                ui.separator();

                if ui.button("💾 Save JSON").clicked() {
                    self.save_project_json(theme);
                }
                if ui.button("📂 Load JSON").clicked() {
                    self.load_project_json(theme);
                }
                if ui
                    .button("📥 Import .rs (AST)")
                    .on_hover_text("Parse an existing Rust egui file with syn into Design Mode")
                    .clicked()
                {
                    self.import_rust_dialog();
                }

                ui.separator();

                let mod_label = format!("🔌 Modules ({})", self.enabled_modules.len());
                if ui
                    .selectable_label(self.show_module_manager, mod_label)
                    .on_hover_text("Open the floating MiniModule Manager window")
                    .clicked()
                {
                    self.show_module_manager = !self.show_module_manager;
                }

                if ui.button("⚙ Code").clicked() {
                    self.exported_code = generate_rust_code(&self.nodes, &self.assets);
                    self.show_export_window = true;
                }
                if ui
                    .button("🚀 Export ui_layout.rs")
                    .on_hover_text("Write ui_layout.rs and auto-scan it in Theme Inspector")
                    .clicked()
                {
                    exported_dir = self.export_to_ui_layout_file();
                }
                if ui
                    .button("📦 Scaffold Project")
                    .on_hover_text(
                        "Generate full Cargo.toml, src/main.rs, src/ui_layout.rs, src/theme.rs, and starter src/app_logic.rs",
                    )
                    .clicked()
                {
                    if let Some(src_dir) = self.scaffold_project_dialog(theme) {
                        exported_dir = Some(src_dir);
                    }
                }

                if self.console.is_running() {
                    if ui.button("⏹ Stop App").clicked() {
                        self.console.stop();
                    }
                } else if ui
                    .button("▶ Run App")
                    .on_hover_text("Sync and run `cargo run` in the scaffolded project")
                    .clicked()
                {
                    self.run_generated_app(theme);
                }

                if ui.selectable_label(self.console.open, "🖥 Console").clicked() {
                    self.console.open = !self.console.open;
                }

                ui.separator();
                ui.label(egui::RichText::new(&self.preview_log).italics());
            });
        });

        // Bottom Collapsible Build & Run Console (must be declared before CentralPanel)
        if let Some(err_log) = self.console.show_panel(ctx) {
            self.pending_ai_error = Some(err_log);
        }

        // Left Panel: Palette / Prefabs / Modules / Assets + Hierarchy Tree
        egui::SidePanel::left("palette_panel")
            .default_width(305.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.left_tab, LeftTab::Palette, "🧩 Palette");
                    ui.selectable_value(
                        &mut self.left_tab,
                        LeftTab::Prefabs,
                        format!("📦 Prefabs ({})", self.prefabs.len()),
                    );
                    ui.selectable_value(
                        &mut self.left_tab,
                        LeftTab::Modules,
                        format!("⚡ Modules ({})", self.enabled_modules.len()),
                    );
                    ui.selectable_value(
                        &mut self.left_tab,
                        LeftTab::Assets,
                        format!("🖼 Assets ({})", self.assets.len()),
                    );
                });
                ui.separator();

                match self.left_tab {
                    LeftTab::Palette => self.render_palette(ui),
                    LeftTab::Prefabs => self.render_prefabs_library(ui),
                    LeftTab::Modules => self.render_modules_manager(ui),
                    LeftTab::Assets => self.render_assets_panel(ui, theme),
                }

                ui.separator();
                ui.heading("Hierarchy");

                let mut tree_action = None;
                let snapshot = self.nodes.clone();
                let root_count = snapshot.len();
                egui::ScrollArea::vertical()
                    .id_salt("hierarchy_tree_scroll")
                    .show(ui, |ui| {
                        for (idx, node) in snapshot.iter().enumerate() {
                            self.render_tree_item(ui, node, idx, root_count, &mut tree_action);
                        }
                    });

                if let Some(action) = tree_action {
                    match action {
                        TreeAction::Delete(del_id) => {
                            self.push_undo();
                            Self::remove_node(&mut self.nodes, del_id);
                            if self.selected_id == Some(del_id) {
                                self.selected_id = None;
                            }
                        }
                        TreeAction::MoveUp(id) => {
                            self.push_undo();
                            Self::move_node(&mut self.nodes, id, -1);
                        }
                        TreeAction::MoveDown(id) => {
                            self.push_undo();
                            Self::move_node(&mut self.nodes, id, 1);
                        }
                        TreeAction::SaveAsPrefab(id) => {
                            if let Some(node) = Self::find_node_clone(&self.nodes, id) {
                                let default_name = node.display_name();
                                self.prefab_modal = Some(PrefabModalState {
                                    node,
                                    name: default_name,
                                    description: String::new(),
                                    deps_text: String::new(),
                                });
                            }
                        }
                    }
                }
            });

        // Right Panel: Property Inspector
        egui::SidePanel::right("inspector_panel")
            .default_width(265.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("right_panel_scroll")
                    .show(ui, |ui| {
                        self.render_inspector(ui);
                    });
            });

        // Center Panel: Live Preview Canvas (inherits Global Theme directly from ctx)
        egui::CentralPanel::default().show(ctx, |ui| {
            // Render any TopMenuBars at the top of the preview canvas
            for node in &self.nodes {
                if let WidgetNode::TopMenuBar { menus } = &node.widget {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        egui::menu::bar(ui, |ui| {
                            for menu in menus {
                                ui.menu_button(&menu.title, |ui| {
                                    for item in &menu.items {
                                        if ui.button(&item.label).clicked() {
                                            self.preview_bus.emit(&item.action_fn);
                                            self.preview_log = format!(
                                                "Preview: bus.emit({:?})",
                                                item.action_fn
                                            );
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
            }

            // Render preview SidePanels trapped inside the center canvas using show_inside()
            for node in &self.nodes {
                if let WidgetNode::SidePanel {
                    id,
                    is_left,
                    default_width,
                    children,
                } = &node.widget
                {
                    let panel = if *is_left {
                        egui::SidePanel::left(format!("preview_{}_{}", node.id, id))
                    } else {
                        egui::SidePanel::right(format!("preview_{}_{}", node.id, id))
                    };
                    panel.default_width(*default_width).show_inside(ui, |ui| {
                        for child in children {
                            Self::render_preview_node(
                                child,
                                ui,
                                &mut self.preview_bus,
                                &self.assets,
                                &mut self.preview_textures,
                                &mut self.preview_log,
                            );
                        }
                    });
                }
            }

            // Render root-level widgets and layout containers
            for node in &self.nodes {
                if !node.widget.is_root_only() {
                    Self::render_preview_node(
                        node,
                        ui,
                        &mut self.preview_bus,
                        &self.assets,
                        &mut self.preview_textures,
                        &mut self.preview_log,
                    );
                }
            }
        });

        // Render floating preview Windows (inherits Global Theme directly from ctx)
        for node in &self.nodes {
            if let WidgetNode::Window {
                title,
                open_var,
                children,
            } = &node.widget
            {
                let mut open = *self
                    .preview_bus
                    .bools
                    .entry(open_var.clone())
                    .or_insert(true);
                egui::Window::new(title).open(&mut open).show(ctx, |ui| {
                    for child in children {
                        Self::render_preview_node(
                            child,
                            ui,
                            &mut self.preview_bus,
                            &self.assets,
                            &mut self.preview_textures,
                            &mut self.preview_log,
                        );
                    }
                });
                self.preview_bus.bools.insert(open_var.clone(), open);
            }
        }

        // Run all enabled MiniModules live every frame (supports timers, filters, async HTTP, and events)
        for module in &mut self.live_modules {
            module.update(&mut self.preview_bus);
        }
        self.preview_bus.events.clear();

        if self
            .preview_bus
            .bools
            .get("timer.running")
            .copied()
            .unwrap_or(false)
            || self
                .preview_bus
                .bools
                .get("shell.running")
                .copied()
                .unwrap_or(false)
            || self
                .preview_bus
                .strings
                .get("http.status")
                .is_some_and(|s| s == "Fetching...")
        {
            ctx.request_repaint();
        }

        // Floating MiniModule Manager Window
        self.render_module_manager_window(ctx);

        // Save-as-Prefab Modal
        self.render_prefab_save_modal(ctx);

        // Export Rust Code Modal
        if self.show_export_window {
            let mut open = self.show_export_window;
            egui::Window::new("Exported Rust Code (src/ui_layout.rs)")
                .open(&mut open)
                .default_width(640.0)
                .default_height(460.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("📋 Copy to Clipboard").clicked() {
                            ctx.copy_text(self.exported_code.clone());
                            self.preview_log = "Copied generated Rust code to clipboard.".to_owned();
                        }
                        if ui.button("🚀 Save to ui_layout.rs & Inspect").clicked() {
                            if let Some(dir) = self.export_to_ui_layout_file() {
                                exported_dir = Some(dir);
                            }
                        }
                        if ui.button("🔄 Refresh").clicked() {
                            self.exported_code = generate_rust_code(&self.nodes, &self.assets);
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::both().show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.exported_code)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
            self.show_export_window = open;
        }

        exported_dir
    }
}
