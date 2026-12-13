mod inspector;
mod palette;
mod preview;

use crate::ast_import::import_from_rust_source;
use crate::codegen::generate_rust_code;
use crate::external_modules::{
    import_external_module, load_external_modules, ExternalModuleSpec,
};
use crate::model::{
    reassign_ids, sanitize_ident, AssetEntry, AssetKind, CanvasNode, CargoDependency, MenuItemSpec,
    MenuSpec, PrefabFile, ProjectFile, TextAlign, TextScript, TextStyleSpec, WidgetNode,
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
    Duplicate(usize),
    SaveAsPrefab(usize),
    DropOnto { dragged_id: usize, target_id: usize, into_container: bool, after: bool },
}

enum PlacementAction {
    MoveToRoot(usize),
    MoveToSidePanel { node_id: usize, is_left: bool },
    PopOutWindow(usize),
    WrapInHorizontal(usize),
    Duplicate(usize),
}

#[derive(Clone, Copy)]
enum AlignMode {
    Left,
    Right,
    Top,
    Bottom,
    CenterH,
    CenterV,
    DistributeH,
    DistributeV,
    SameWidth,
    SameHeight,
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

    // Prefabs, Assets, Studio Icons & Extra Cargo.toml Dependencies
    prefabs: Vec<PrefabFile>,
    assets: Vec<AssetEntry>,
    preview_textures: HashMap<String, egui::TextureHandle>,
    studio_icons: HashMap<String, egui::TextureHandle>,
    studio_icons_dark_mode: Option<bool>,
    extra_deps: Vec<CargoDependency>,
    prefab_modal: Option<PrefabModalState>,

    // Visual canvas selection, freeform (x, y) drag, multi-select & corner resize state
    canvas_edit_mode: bool,
    show_canvas_grid: bool,
    snap_to_grid: bool,
    snap_step: f32,
    show_left_panel: bool,
    show_inspector: bool,
    inspector_floating: bool,
    multi_selected: Vec<usize>,
    drag_node_id: Option<usize>,
    drag_grab_offset: egui::Vec2,
    drag_multi_starts: Vec<(usize, f32, f32)>,
    resize_node_id: Option<usize>,
    drag_undo_pushed: bool,
    canvas_rects: Vec<(usize, egui::Rect, bool)>,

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
                "list_manager".to_owned(),
            ],
            live_modules: Vec::new(),
            external_modules: load_external_modules(),
            show_module_manager: false,
            preview_log: "Starter applet ready — use ✋ Arrange to drag/edit, or ▶ Test to run live!".to_owned(),
            left_tab: LeftTab::Palette,
            prefabs: load_all_prefabs(),
            assets: Vec::new(),
            preview_textures: HashMap::new(),
            studio_icons: HashMap::new(),
            studio_icons_dark_mode: None,
            extra_deps: Vec::new(),
            prefab_modal: None,
            canvas_edit_mode: true,
            show_canvas_grid: true,
            snap_to_grid: true,
            snap_step: 8.0,
            show_left_panel: true,
            show_inspector: true,
            inspector_floating: false,
            multi_selected: Vec::new(),
            drag_node_id: None,
            drag_grab_offset: egui::Vec2::ZERO,
            drag_multi_starts: Vec::new(),
            resize_node_id: None,
            drag_undo_pushed: false,
            canvas_rects: Vec::new(),
            show_export_window: false,
            exported_code: String::new(),
            last_export_dir: None,
            app_name: "my_egui_app".to_owned(),
            last_project_dir: None,
            console: RunnerConsole::default(),
            pending_ai_error: None,
        };

        // Fully populated starter applet ("Quick Desk") joining the Top Nav Bar,
        // Left SidePanel (first 4 of 12 cols: File Open + Tasks), Main Body (remaining 8 cols: Editor + Timer),
        // and closing Bottom Footer Bar.
        let menu_id = app.alloc_id();
        app.nodes.push(CanvasNode::new(
            menu_id,
            WidgetNode::TopMenuBar {
                brand: "Quick Desk".to_owned(),
                menus: vec![
                    MenuSpec {
                        title: "File".to_owned(),
                        items: vec![
                            MenuItemSpec {
                                label: "Open File...".to_owned(),
                                action_fn: "file.pick_file".to_owned(),
                            },
                            MenuItemSpec {
                                label: "Read File".to_owned(),
                                action_fn: "io.read".to_owned(),
                            },
                            MenuItemSpec {
                                label: "Save File".to_owned(),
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
                        title: "Timer".to_owned(),
                        items: vec![
                            MenuItemSpec {
                                label: "Start".to_owned(),
                                action_fn: "timer.start".to_owned(),
                            },
                            MenuItemSpec {
                                label: "Stop".to_owned(),
                                action_fn: "timer.stop".to_owned(),
                            },
                            MenuItemSpec {
                                label: "Reset".to_owned(),
                                action_fn: "timer.reset".to_owned(),
                            },
                        ],
                    },
                ],
                quick_actions: vec![
                    MenuItemSpec {
                        label: "Save".to_owned(),
                        action_fn: "io.write".to_owned(),
                    },
                ],
                right_actions: vec![MenuItemSpec {
                    label: "Reset Timer".to_owned(),
                    action_fn: "timer.reset".to_owned(),
                }],
            },
        ));

        // Left SidePanel (first 4 of 12 columns): File Open + Task List
        let side_panel_id = app.alloc_id();
        let files_heading_id = app.alloc_id();
        let path_input_id = app.alloc_id();
        let file_btns_row_id = app.alloc_id();
        let open_file_btn_id = app.alloc_id();
        let read_file_btn_id = app.alloc_id();
        let save_file_btn_id = app.alloc_id();

        let tasks_heading_id = app.alloc_id();
        let new_task_input_id = app.alloc_id();
        let add_task_btn_id = app.alloc_id();
        let add_task_row_id = app.alloc_id();
        let list_view_id = app.alloc_id();
        let sort_btn_id = app.alloc_id();
        let done_btn_id = app.alloc_id();
        let list_actions_row_id = app.alloc_id();

        app.nodes.push(CanvasNode::new(
            side_panel_id,
            WidgetNode::SidePanel {
                id: "workspace_sidebar".to_owned(),
                is_left: true,
                default_width: 220.0,
                children: vec![
                    CanvasNode::new(
                        files_heading_id,
                        WidgetNode::Heading {
                            text: "Files".to_owned(),
                        },
                    ),
                    CanvasNode::new(
                        path_input_id,
                        WidgetNode::TextInput {
                            label: String::new(),
                            state_var: "io.path".to_owned(),
                            hint: "File path...".to_owned(),
                            multiline: false,
                            code_editor: false,
                        },
                    ),
                    CanvasNode::new(
                        file_btns_row_id,
                        WidgetNode::Horizontal {
                            children: vec![
                                CanvasNode::new(
                                    open_file_btn_id,
                                    WidgetNode::Button {
                                        label: "Open...".to_owned(),
                                        action_fn: "file.pick_file".to_owned(),
                                    },
                                ),
                                CanvasNode::new(
                                    read_file_btn_id,
                                    WidgetNode::Button {
                                        label: "Read".to_owned(),
                                        action_fn: "io.read".to_owned(),
                                    },
                                ),
                                CanvasNode::new(
                                    save_file_btn_id,
                                    WidgetNode::Button {
                                        label: "Save".to_owned(),
                                        action_fn: "io.write".to_owned(),
                                    },
                                ),
                            ],
                        },
                    ),
                    CanvasNode::new(
                        tasks_heading_id,
                        WidgetNode::Heading {
                            text: "Tasks".to_owned(),
                        },
                    ),
                    CanvasNode::new(
                        add_task_row_id,
                        WidgetNode::Horizontal {
                            children: vec![
                                CanvasNode::new(
                                    new_task_input_id,
                                    WidgetNode::TextInput {
                                        label: String::new(),
                                        state_var: "list.new_item".to_owned(),
                                        hint: "New task...".to_owned(),
                                        multiline: false,
                                        code_editor: false,
                                    },
                                ),
                                CanvasNode::new(
                                    add_task_btn_id,
                                    WidgetNode::Button {
                                        label: "+".to_owned(),
                                        action_fn: "list.add".to_owned(),
                                    },
                                ),
                            ],
                        },
                    ),
                    CanvasNode::new(
                        list_view_id,
                        WidgetNode::ListView {
                            label: String::new(),
                            items_var: "list.items".to_owned(),
                            selected_var: "list.selected".to_owned(),
                            on_select_event: "list.item_clicked".to_owned(),
                            max_height: 150.0,
                        },
                    ),
                    CanvasNode::new(
                        list_actions_row_id,
                        WidgetNode::Horizontal {
                            children: vec![
                                CanvasNode::new(
                                    sort_btn_id,
                                    WidgetNode::Button {
                                        label: "Sort".to_owned(),
                                        action_fn: "list.sort".to_owned(),
                                    },
                                ),
                                CanvasNode::new(
                                    done_btn_id,
                                    WidgetNode::Button {
                                        label: "Done".to_owned(),
                                        action_fn: "list.remove_selected".to_owned(),
                                    },
                                ),
                            ],
                        },
                    ),
                ],
            },
        ));

        // Main Freeform Workspace: Drag any widget to exact (x, y) px or resize its bottom-right corner
        let hero_heading_id = app.alloc_id();
        let notes_editor_id = app.alloc_id();
        let timer_heading_id = app.alloc_id();
        let timer_display_id = app.alloc_id();
        let timer_switch_id = app.alloc_id();
        let timer_slider_id = app.alloc_id();
        let timer_start_btn_id = app.alloc_id();
        let timer_stop_btn_id = app.alloc_id();

        app.nodes.push(
            CanvasNode::new(
                hero_heading_id,
                WidgetNode::Heading {
                    text: "Quick Desk".to_owned(),
                },
            )
            .at(16.0, 16.0, 240.0, 0.0),
        );

        app.nodes.push(
            CanvasNode::new(
                notes_editor_id,
                WidgetNode::TextInput {
                    label: "Notes / Code:".to_owned(),
                    state_var: "io.content".to_owned(),
                    hint: "Start typing notes or open a file from the left sidebar...".to_owned(),
                    multiline: true,
                    code_editor: true,
                },
            )
            .at(16.0, 56.0, 384.0, 176.0),
        );

        app.nodes.push(
            CanvasNode::new(
                timer_heading_id,
                WidgetNode::Heading {
                    text: "Focus Timer".to_owned(),
                },
            )
            .at(16.0, 264.0, 180.0, 0.0),
        );

        app.nodes.push(
            CanvasNode::new(
                timer_display_id,
                WidgetNode::TextInput {
                    label: "Elapsed:".to_owned(),
                    state_var: "timer.display".to_owned(),
                    hint: "0.0 s".to_owned(),
                    multiline: false,
                    code_editor: true,
                },
            )
            .at(16.0, 304.0, 168.0, 0.0),
        );

        app.nodes.push(
            CanvasNode::new(
                timer_switch_id,
                WidgetNode::Switch {
                    label: "Active".to_owned(),
                    state_var: "timer.running".to_owned(),
                },
            )
            .at(200.0, 308.0, 104.0, 0.0),
        );

        app.nodes.push(
            CanvasNode::new(
                timer_slider_id,
                WidgetNode::Slider {
                    label: "Tick (s)".to_owned(),
                    state_var: "timer.interval".to_owned(),
                    min: 1.0,
                    max: 60.0,
                },
            )
            .at(16.0, 344.0, 216.0, 0.0),
        );

        app.nodes.push(
            CanvasNode::new(
                timer_start_btn_id,
                WidgetNode::Button {
                    label: "Start".to_owned(),
                    action_fn: "timer.start".to_owned(),
                },
            )
            .at(248.0, 344.0, 64.0, 0.0),
        );

        app.nodes.push(
            CanvasNode::new(
                timer_stop_btn_id,
                WidgetNode::Button {
                    label: "Stop".to_owned(),
                    action_fn: "timer.stop".to_owned(),
                },
            )
            .at(320.0, 344.0, 64.0, 0.0),
        );

        let clock_id = app.alloc_id();
        app.nodes.push(
            CanvasNode::new(
                clock_id,
                WidgetNode::AnalogClock {
                    tz_var: "clock.tz_offset".to_owned(),
                    diameter: 220.0,
                    show_tz_control: true,
                },
            )
            .at(416.0, 56.0, 240.0, 260.0),
        );

        // Closing Footer / Status Bar anchored to the bottom of the program
        let footer_id = app.alloc_id();
        app.nodes.push(CanvasNode::new(
            footer_id,
            WidgetNode::BottomBar {
                left_text: "Quick Desk".to_owned(),
                status_var: "io.status".to_owned(),
                right_text: "UTF-8  |  Freeform Canvas".to_owned(),
                actions: vec![MenuItemSpec {
                    label: "Save Config".to_owned(),
                    action_fn: "config.save".to_owned(),
                }],
            },
        ));

        // Seed live preview DataBus so the starter applet looks & feels alive immediately
        app.preview_bus.strings.insert(
            "list.items".to_owned(),
            "Click any widget to inspect it\nDrag widgets to reorder or dock\nSwitch to ▶ Test to run live\nClick 🚀 Export Project to build"
                .to_owned(),
        );
        app.preview_bus.strings.insert(
            "io.content".to_owned(),
            "// Welcome to egui Studio!\n// 1. In ✋ Arrange mode, click or drag widgets and tweak 12-Col Spans.\n// 2. Switch to ▶ Test to add tasks, run the timer, or open/save real files.\n// 3. Click 🚀 Export Project... in the top bar to generate a standalone Rust app!"
                .to_owned(),
        );
        app.preview_bus
            .strings
            .insert("timer.display".to_owned(), "0.0 s".to_owned());
        app.preview_bus
            .strings
            .insert("io.status".to_owned(), "Ready".to_owned());
        app.preview_bus
            .strings
            .insert("list.status".to_owned(), "4 starter tasks".to_owned());
        app.preview_bus.floats.insert("timer.interval".to_owned(), 5.0);
        app.rebuild_live_modules();
        app.selected_id = Some(notes_editor_id);
        app
    }
}

impl VisualBuilderApp {
    pub fn generate_rust_code(&self) -> String {
        generate_rust_code(&self.nodes, &self.assets)
    }

    pub fn aiep_snapshot(&self, theme: &ThemeConfig) -> crate::aiep_engine::StudioAiepEngine {
        crate::aiep_engine::StudioAiepEngine::from_state(
            self.next_id,
            self.nodes.clone(),
            theme.clone(),
        )
    }

    pub fn apply_aiep_engine_state(
        &mut self,
        engine: crate::aiep_engine::StudioAiepEngine,
        theme: &mut ThemeConfig,
        summary: &str,
    ) {
        self.push_undo();
        self.next_id = engine.next_id.max(1);
        self.nodes = engine.nodes;
        *theme = engine.theme;
        self.multi_selected.clear();
        self.selected_id = self.nodes.last().map(|n| n.id);
        let snapshot = self.nodes.clone();
        self.init_preview_defaults(&snapshot);
        self.preview_log = format!("AIEP: {}", summary);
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

    pub fn reload_studio_icons(&mut self) {
        self.studio_icons.clear();
        self.studio_icons_dark_mode = None;
    }

    fn folder_avg_luminance(dir: &Path) -> Option<f32> {
        let entries = fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "png") {
                if let Ok(img) = image::open(&path) {
                    let rgba = img.to_rgba8();
                    let mut sum = 0.0_f64;
                    let mut count = 0u64;
                    for p in rgba.pixels() {
                        if p[3] > 20 {
                            sum += 0.2126 * p[0] as f64
                                + 0.7152 * p[1] as f64
                                + 0.0722 * p[2] as f64;
                            count += 1;
                        }
                    }
                    if count > 0 {
                        return Some((sum / count as f64) as f32);
                    }
                }
            }
        }
        None
    }

    fn ensure_studio_icons(&mut self, ctx: &egui::Context, dark_mode: bool) {
        if self.studio_icons_dark_mode == Some(dark_mode) {
            return;
        }
        self.studio_icons.clear();
        self.studio_icons_dark_mode = Some(dark_mode);

        let base = if Path::new("assets/icons").is_dir() {
            PathBuf::from("assets/icons")
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icons")
        };
        let dark_dir = base.join("dark");
        let light_dir = base.join("light");

        // Auto-select whichever folder has higher contrast for the active background:
        // dark_mode (dark background) -> brighter icons; light_mode (light background) -> darker icons.
        let folder = match (
            Self::folder_avg_luminance(&dark_dir),
            Self::folder_avg_luminance(&light_dir),
        ) {
            (Some(d_lum), Some(l_lum)) => {
                if dark_mode {
                    if l_lum >= d_lum { light_dir } else { dark_dir }
                } else if d_lum <= l_lum {
                    dark_dir
                } else {
                    light_dir
                }
            }
            (Some(_), None) => dark_dir,
            (None, Some(_)) => light_dir,
            (None, None) => return,
        };
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "png") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if let Ok(img) = image::open(&path) {
                        let rgba = img.to_rgba8();
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        let ci = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                        let tex = ctx.load_texture(
                            format!("studio_icon_{}_{}", if dark_mode { "d" } else { "l" }, stem),
                            ci,
                            egui::TextureOptions::LINEAR,
                        );
                        self.studio_icons.insert(stem.to_owned(), tex);
                    }
                }
            }
        }
    }

    fn widget_icon_key(widget: &WidgetNode) -> &'static str {
        match widget {
            WidgetNode::TopMenuBar { .. } => "nav_bar",
            WidgetNode::BottomBar { .. } => "footer_bar",
            WidgetNode::SidePanel { .. } => "side_panel",
            WidgetNode::Window { .. } => "window",
            WidgetNode::GridRow12 { .. } => "grid_12",
            WidgetNode::SplitView { .. } => "split_view",
            WidgetNode::Horizontal { .. } => "row",
            WidgetNode::Vertical { .. } => "col",
            WidgetNode::ScrollArea { .. } => "scroll",
            WidgetNode::Grid { .. } => "grid_12",
            WidgetNode::CollapsingHeader { .. } => "collapsing",
            WidgetNode::Heading { .. } => "heading",
            WidgetNode::Button { .. } => "button",
            WidgetNode::Switch { .. } => "switch",
            WidgetNode::TextInput { code_editor: true, .. } => "code_editor",
            WidgetNode::TextInput { .. } => "text_input",
            WidgetNode::Slider { .. } => "slider",
            WidgetNode::ComboBox { .. } => "combo",
            WidgetNode::Image { .. } => "image",
            WidgetNode::ListView { .. } => "list_view",
            WidgetNode::Canvas { .. } => "canvas",
            WidgetNode::AnalogClock { .. } => "canvas",
        }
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
        let mut new_node = CanvasNode::new(id, widget);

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
            // Dropped onto the freeform main canvas: enable (x, y) dragging.
            // If a compact freeform widget (like a Button or Switch) is selected, place the new
            // Button/Switch right beside it on the same horizontal line!
            let prev_free = self.selected_id.and_then(|sid| {
                self.nodes
                    .iter()
                    .find(|n| n.id == sid && !n.widget.is_root_only() && n.free_pos)
                    .map(|n| (n.offset_x, n.offset_y, if n.width > 1.0 { n.width } else { 88.0 }))
            });
            let place_inline = matches!(
                new_node.widget,
                WidgetNode::Button { .. } | WidgetNode::Switch { .. }
            );

            new_node.free_pos = true;
            if place_inline {
                if let Some((px, py, pw)) = prev_free {
                    new_node.offset_x = px + pw + 8.0;
                    new_node.offset_y = py;
                } else {
                    let free_count = self
                        .nodes
                        .iter()
                        .filter(|n| !n.widget.is_root_only() && n.free_pos)
                        .count();
                    new_node.offset_x = 24.0 + ((free_count % 5) as f32) * 16.0;
                    new_node.offset_y = 24.0 + ((free_count % 8) as f32) * 32.0;
                }
            } else {
                let free_count = self
                    .nodes
                    .iter()
                    .filter(|n| !n.widget.is_root_only() && n.free_pos)
                    .count();
                new_node.offset_x = 24.0 + ((free_count % 5) as f32) * 16.0;
                new_node.offset_y = 24.0 + ((free_count % 8) as f32) * 32.0;
            }
            new_node.width = match &new_node.widget {
                WidgetNode::TextInput { multiline: true, .. } => 320.0,
                WidgetNode::TextInput { .. } | WidgetNode::Slider { .. } => 220.0,
                WidgetNode::ListView { .. }
                | WidgetNode::Canvas { .. }
                | WidgetNode::AnalogClock { .. } => 240.0,
                WidgetNode::Button { .. } => 88.0,
                _ => 0.0,
            };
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

    fn extract_node(nodes: &mut Vec<CanvasNode>, id: usize) -> Option<CanvasNode> {
        if let Some(pos) = nodes.iter().position(|n| n.id == id) {
            return Some(nodes.remove(pos));
        }
        for node in nodes.iter_mut() {
            if let Some(children) = node.widget.children_mut() {
                if let Some(found) = Self::extract_node(children, id) {
                    return Some(found);
                }
            }
        }
        None
    }

    fn is_descendant(nodes: &[CanvasNode], ancestor_id: usize, target_id: usize) -> bool {
        fn contains_id(node: &CanvasNode, id: usize) -> bool {
            if node.id == id {
                return true;
            }
            if let Some(children) = node.widget.children() {
                return children.iter().any(|c| contains_id(c, id));
            }
            false
        }
        for node in nodes {
            if node.id == ancestor_id {
                return contains_id(node, target_id);
            }
            if let Some(children) = node.widget.children() {
                if Self::is_descendant(children, ancestor_id, target_id) {
                    return true;
                }
            }
        }
        false
    }

    fn insert_relative_to(
        nodes: &mut Vec<CanvasNode>,
        target_id: usize,
        to_insert: CanvasNode,
        into_container: bool,
        after: bool,
    ) -> Result<(), CanvasNode> {
        if let Some(pos) = nodes.iter().position(|n| n.id == target_id) {
            if into_container && !to_insert.widget.is_root_only() {
                if let Some(children) = nodes[pos].widget.children_mut() {
                    children.push(to_insert);
                    return Ok(());
                }
            }
            let idx = if after { pos + 1 } else { pos };
            nodes.insert(idx.min(nodes.len()), to_insert);
            return Ok(());
        }
        let mut pending = to_insert;
        for node in nodes.iter_mut() {
            if let Some(children) = node.widget.children_mut() {
                match Self::insert_relative_to(children, target_id, pending, into_container, after) {
                    Ok(()) => return Ok(()),
                    Err(returned) => pending = returned,
                }
            }
        }
        Err(pending)
    }

    fn relocate_node(&mut self, dragged_id: usize, target_id: usize, into_container: bool, after: bool) {
        if dragged_id == target_id || Self::is_descendant(&self.nodes, dragged_id, target_id) {
            return;
        }
        self.push_undo();
        if let Some(extracted) = Self::extract_node(&mut self.nodes, dragged_id) {
            let root_only = extracted.widget.is_root_only();
            if root_only {
                // Root-only panels/windows only reorder at root level
                if let Some(pos) = self.nodes.iter().position(|n| n.id == target_id) {
                    let idx = if after { pos + 1 } else { pos };
                    self.nodes.insert(idx.min(self.nodes.len()), extracted);
                } else {
                    self.nodes.push(extracted);
                }
            } else if let Err(fallback) =
                Self::insert_relative_to(&mut self.nodes, target_id, extracted, into_container, after)
            {
                self.nodes.push(fallback);
            }
            self.selected_id = Some(dragged_id);
            self.preview_log = if into_container {
                "Moved widget into container.".to_owned()
            } else {
                "Reordered widget on canvas.".to_owned()
            };
        }
    }

    fn duplicate_node(&mut self, id: usize) {
        if let Some(mut cloned) = Self::find_node_clone(&self.nodes, id) {
            self.push_undo();
            reassign_ids(&mut cloned, &mut self.next_id);
            if cloned.free_pos {
                cloned.offset_x += 16.0;
                cloned.offset_y += 16.0;
            }
            let new_id = cloned.id;
            if let Err(fallback) = Self::insert_relative_to(&mut self.nodes, id, cloned, false, true) {
                self.nodes.push(fallback);
            }
            self.selected_id = Some(new_id);
            self.preview_log = "Duplicated widget.".to_owned();
        }
    }

    fn apply_placement_action(&mut self, action: PlacementAction) {
        match action {
            PlacementAction::Duplicate(id) => self.duplicate_node(id),
            PlacementAction::MoveToRoot(id) => {
                self.push_undo();
                if let Some(mut node) = Self::extract_node(&mut self.nodes, id) {
                    if !node.widget.is_root_only() {
                        node.free_pos = true;
                        if node.offset_x == 0.0 && node.offset_y == 0.0 {
                            node.offset_x = 24.0;
                            node.offset_y = 24.0;
                        }
                    }
                    self.nodes.push(node);
                    self.selected_id = Some(id);
                    self.preview_log = "Moved widget to freeform main canvas.".to_owned();
                }
            }
            PlacementAction::MoveToSidePanel { node_id, is_left } => {
                self.push_undo();
                if let Some(mut node) = Self::extract_node(&mut self.nodes, node_id) {
                    if node.widget.is_root_only() {
                        self.nodes.push(node);
                        return;
                    }
                    node.free_pos = false;
                    node.offset_x = 0.0;
                    node.offset_y = 0.0;
                    // Find an existing SidePanel on that side, or create one automatically
                    let existing = self.nodes.iter_mut().find(|n| {
                        matches!(n.widget, WidgetNode::SidePanel { is_left: side, .. } if side == is_left)
                    });
                    if let Some(panel) = existing {
                        if let Some(children) = panel.widget.children_mut() {
                            children.push(node);
                        }
                    } else {
                        let pid = self.alloc_id();
                        let side_name = if is_left { "left" } else { "right" };
                        self.nodes.push(CanvasNode::new(
                            pid,
                            WidgetNode::SidePanel {
                                id: format!("{}_panel_{}", side_name, pid),
                                is_left,
                                default_width: 240.0,
                                children: vec![node],
                            },
                        ));
                    }
                    self.selected_id = Some(node_id);
                    self.preview_log = format!(
                        "Docked widget into {} SidePanel.",
                        if is_left { "Left" } else { "Right" }
                    );
                }
            }
            PlacementAction::WrapInHorizontal(node_id) => {
                self.push_undo();
                let row_id = self.alloc_id();
                if Self::wrap_node_in_horizontal(&mut self.nodes, node_id, row_id) {
                    self.selected_id = Some(row_id);
                    self.preview_log =
                        "Wrapped widget in a Horizontal Row — add more buttons to place them side-by-side!"
                            .to_owned();
                }
            }
            PlacementAction::PopOutWindow(node_id) => {
                self.push_undo();
                if let Some(node) = Self::extract_node(&mut self.nodes, node_id) {
                    if node.widget.is_root_only() {
                        self.nodes.push(node);
                        return;
                    }
                    let wid = self.alloc_id();
                    let open_var = format!("show_window_{}", wid);
                    self.preview_bus.bools.insert(open_var.clone(), true);
                    self.nodes.push(CanvasNode::new(
                        wid,
                        WidgetNode::Window {
                            title: format!("Panel {}", wid),
                            open_var,
                            children: vec![node],
                        },
                    ));
                    self.selected_id = Some(wid);
                    self.preview_log = "Popped widget out into floating Window.".to_owned();
                }
            }
        }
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
                | WidgetNode::GridRow12 { children, .. }
                | WidgetNode::SplitView { children, .. }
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

    fn apply_project_file(&mut self, project: ProjectFile, theme: &mut ThemeConfig, label: &str) {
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
        // Run one initial tick so Canvas-based demos (Sudoku, Patience, Calculator) draw immediately
        for module in &mut self.live_modules {
            module.update(&mut self.preview_bus);
        }
        self.preview_log = format!("Loaded {} — switch to ▶ Test to play or ✋ Arrange to edit!", label);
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
    pub fn apply_ai_ui_layout(
        &mut self,
        code: &str,
        project_name: &str,
        theme: &ThemeConfig,
    ) -> String {
        // Ensure we have a scaffolded project folder to write src/ui_layout.rs into
        let target_dir = if let Some(ref dir) = self.last_project_dir {
            Some(dir.clone())
        } else if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            match self.scaffold_into_folder(&folder, project_name, theme) {
                Ok(_) => Some(folder),
                Err(e) => {
                    self.preview_log = format!("Scaffold failed: {}", e);
                    return self.preview_log.clone();
                }
            }
        } else {
            None
        };

        let Some(dir) = target_dir else {
            return "Cancelled — pick a project folder to apply src/ui_layout.rs.".to_owned();
        };

        let layout_path = dir.join("src").join("ui_layout.rs");
        if let Some(parent) = layout_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match fs::write(&layout_path, code) {
            Ok(_) => {
                self.console.start_cargo_run(dir);
                self.preview_log = format!(
                    "Wrote AI code to {} and launched app!",
                    layout_path.display()
                );
                self.preview_log.clone()
            }
            Err(e) => {
                self.preview_log = format!("Failed to write {}: {}", layout_path.display(), e);
                self.preview_log.clone()
            }
        }
    }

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

    /// Renders Design Mode. Returns `Some(dir)` if the user exported/scaffolded a project
    /// so `StudioApp` can auto-scan that directory in Theme Inspector Mode.
    pub fn show(&mut self, ctx: &egui::Context, theme: &mut ThemeConfig) -> Option<PathBuf> {
        let mut exported_dir: Option<PathBuf> = None;

        // Load matching dark/light custom icons from assets/icons/{dark,light}/ if present
        self.ensure_studio_icons(ctx, theme.dark_mode);

        // Keyboard shortcuts: Cmd/Ctrl+Z (Undo), Cmd/Ctrl+Shift+Z or Y (Redo),
        // Cmd/Ctrl+D (Duplicate), Cmd/Ctrl+S (Save JSON), Delete/Backspace (Remove selected)
        if !ctx.wants_keyboard_input() {
            let (undo_p, redo_p, dup_p, save_p, del_p) = ctx.input(|i| {
                let undo = i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z);
                let redo = (i.modifiers.command && i.key_pressed(egui::Key::Y))
                    || (i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::Z));
                let dup = i.modifiers.command && i.key_pressed(egui::Key::D);
                let save = i.modifiers.command && i.key_pressed(egui::Key::S);
                let del = i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace);
                (undo, redo, dup, save, del)
            });
            if undo_p {
                self.undo();
            } else if redo_p {
                self.redo();
            } else if save_p {
                self.save_project_json(theme);
            } else if dup_p {
                if let Some(sel_id) = self.selected_id {
                    self.duplicate_node(sel_id);
                }
            } else if del_p && self.canvas_edit_mode {
                let targets: Vec<usize> = if self.multi_selected.len() >= 2 {
                    self.multi_selected.clone()
                } else if let Some(sel_id) = self.selected_id {
                    vec![sel_id]
                } else {
                    Vec::new()
                };
                if !targets.is_empty() {
                    self.push_undo();
                    for tid in &targets {
                        Self::extract_node(&mut self.nodes, *tid);
                    }
                    self.multi_selected.clear();
                    self.selected_id = self.nodes.first().map(|n| n.id);
                    self.preview_log = format!("Deleted {} widget(s).", targets.len());
                }
            }
        }

        // Escape cancels any active SpaceIDE-style canvas/tree drag
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.drag_node_id.is_some() {
            self.drag_node_id = None;
            self.preview_log = "Cancelled widget move.".to_owned();
        }

        // Arrow-key pixel nudging for the selected element in Arrange mode
        if self.canvas_edit_mode && !ctx.wants_keyboard_input() {
            if let Some(sel_id) = self.selected_id {
                let step = if self.snap_to_grid {
                    self.snap_step.max(1.0)
                } else {
                    1.0
                };
                let (dx, dy) = ctx.input(|i| {
                    let mut x = 0.0f32;
                    let mut y = 0.0f32;
                    if i.key_pressed(egui::Key::ArrowLeft) {
                        x -= step;
                    }
                    if i.key_pressed(egui::Key::ArrowRight) {
                        x += step;
                    }
                    if i.key_pressed(egui::Key::ArrowUp) {
                        y -= step;
                    }
                    if i.key_pressed(egui::Key::ArrowDown) {
                        y += step;
                    }
                    (x, y)
                });
                if dx != 0.0 || dy != 0.0 {
                    if let Some(node) = Self::find_node_mut(&mut self.nodes, sel_id) {
                        if !node.widget.is_root_only() {
                            node.offset_x = (node.offset_x + dx).max(0.0);
                            node.offset_y = (node.offset_y + dy).max(0.0);
                            self.preview_log = format!(
                                "Nudged '{}' to ({:.0} px, {:.0} px)",
                                node.display_name(),
                                node.offset_x,
                                node.offset_y
                            );
                        }
                    }
                }
            }
        }

        // Top Builder Toolbar
        egui::TopBottomPanel::top("builder_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.canvas_edit_mode, true, "✋ Arrange")
                    .on_hover_text("Click to select, drag widgets anywhere in (x, y) px, or drag corners to resize");
                ui.selectable_value(&mut self.canvas_edit_mode, false, "▶ Test")
                    .on_hover_text("Interact with live preview widgets and MiniModules");

                ui.checkbox(&mut self.show_canvas_grid, "⊞ Dot Grid");
                ui.checkbox(&mut self.snap_to_grid, "🧲 Snap");
                egui::ComboBox::from_id_salt("snap_step_combo")
                    .selected_text(format!("{:.0}px", self.snap_step))
                    .width(54.0)
                    .show_ui(ui, |ui| {
                        for step in [4.0f32, 8.0, 12.0, 16.0, 24.0] {
                            ui.selectable_value(&mut self.snap_step, step, format!("{:.0} px", step));
                        }
                    });

                ui.separator();
                ui.toggle_value(&mut self.show_left_panel, "◧ Left Panel")
                    .on_hover_text("Show or hide the Left Palette & Hierarchy panel");
                ui.toggle_value(&mut self.show_inspector, "◨ Inspector")
                    .on_hover_text("Show or hide the Property Inspector");
                if self.show_inspector {
                    let float_lbl = if self.inspector_floating {
                        "◨ Dock"
                    } else {
                        "🗗 Float"
                    };
                    if ui
                        .small_button(float_lbl)
                        .on_hover_text("Toggle Inspector between docked right panel and free-floating window")
                        .clicked()
                    {
                        self.inspector_floating = !self.inspector_floating;
                    }
                }

                ui.separator();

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
                ui.menu_button("🎓 Demos", |ui| {
                    if ui.button("🧮 Calculator").clicked() {
                        let proj = crate::demo_projects::build_calculator_project();
                        self.apply_project_file(proj, theme, "Calculator Demo");
                        ui.close_menu();
                    }
                    if ui.button("🔢 Sudoku (9x9)").clicked() {
                        let proj = crate::demo_projects::build_sudoku_project();
                        self.apply_project_file(proj, theme, "Sudoku Demo");
                        ui.close_menu();
                    }
                    if ui.button("🃏 Patience Solitaire").clicked() {
                        let proj = crate::demo_projects::build_patience_project();
                        self.apply_project_file(proj, theme, "Patience Solitaire Demo");
                        ui.close_menu();
                    }
                    ui.separator();
                    let proj_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("projects");
                    for (label, fname) in [
                        ("📝 Code Editor", "code_editor.json"),
                        ("📁 File Manager & Canvas", "file_manager_canvas.json"),
                    ] {
                        let path = proj_dir.join(fname);
                        if path.is_file() && ui.button(label).clicked() {
                            if let Ok(raw) = fs::read_to_string(&path) {
                                if let Ok(proj) = serde_json::from_str::<ProjectFile>(&raw) {
                                    self.apply_project_file(proj, theme, label);
                                }
                            }
                            ui.close_menu();
                        }
                    }
                });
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

        // Left Panel: Palette / Prefabs / Modules / Assets + Hierarchy Tree (collapsible)
        if self.show_left_panel {
            let mut close_left = false;
            egui::SidePanel::left("palette_panel")
                .default_width(255.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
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
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                            if ui
                                .small_button("x")
                                .on_hover_text("Close Left Panel (re-open from top bar)")
                                .clicked()
                            {
                                close_left = true;
                            }
                        });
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
                            TreeAction::Duplicate(id) => {
                                self.duplicate_node(id);
                            }
                            TreeAction::DropOnto {
                                dragged_id,
                                target_id,
                                into_container,
                                after,
                            } => {
                                self.drag_node_id = None;
                                self.relocate_node(dragged_id, target_id, into_container, after);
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
            if close_left {
                self.show_left_panel = false;
            }
        }

        // Right Panel: Docked Property Inspector (when visible and not floating)
        if self.show_inspector && !self.inspector_floating {
            egui::SidePanel::right("inspector_panel")
                .default_width(255.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("right_panel_scroll")
                        .show(ui, |ui| {
                            self.render_inspector(ui);
                        });
                });
        }

        // Center Panel: Live Preview Canvas (inherits Global Theme directly from ctx)
        self.canvas_rects.clear();
        let selected_id = self.selected_id;
        let edit_mode = self.canvas_edit_mode;
        let mut central_rect = egui::Rect::NOTHING;

        egui::CentralPanel::default().show(ctx, |ui| {
            central_rect = ui.max_rect();

            // Render any TopMenuBars at the top of the preview canvas (Brand + Dropdowns + Action Buttons)
            for node in &self.nodes {
                if let WidgetNode::TopMenuBar {
                    brand,
                    menus,
                    quick_actions,
                    right_actions,
                } = &node.widget
                {
                    let bar_resp = egui::Frame::group(ui.style()).show(ui, |ui| {
                        egui::menu::bar(ui, |ui| {
                            if !brand.trim().is_empty() {
                                ui.strong(brand);
                                ui.separator();
                            }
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
                            if !quick_actions.is_empty() {
                                ui.separator();
                                for action in quick_actions {
                                    if ui.button(&action.label).clicked() {
                                        self.preview_bus.emit(&action.action_fn);
                                        self.preview_log = format!(
                                            "Preview: bus.emit({:?})",
                                            action.action_fn
                                        );
                                    }
                                }
                            }
                            if !right_actions.is_empty() {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        for action in right_actions.iter().rev() {
                                            if ui.button(&action.label).clicked() {
                                                self.preview_bus.emit(&action.action_fn);
                                                self.preview_log = format!(
                                                    "Preview: bus.emit({:?})",
                                                    action.action_fn
                                                );
                                            }
                                        }
                                    },
                                );
                            }
                        });
                    });
                    self.canvas_rects
                        .push((node.id, bar_resp.response.rect, false));
                    if edit_mode && selected_id == Some(node.id) {
                        ui.painter().rect_stroke(
                            bar_resp.response.rect.expand(2.0),
                            4.0,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                        );
                    }
                    ui.add_space(6.0);
                }
            }

            // Render any BottomBar (Footer / Status Bar) anchored cleanly at the bottom of the preview canvas
            for node in &self.nodes {
                if let WidgetNode::BottomBar {
                    left_text,
                    status_var,
                    right_text,
                    actions,
                } = &node.widget
                {
                    let footer_resp = egui::TopBottomPanel::bottom(format!("preview_footer_{}", node.id))
                        .show_inside(ui, |ui| {
                            ui.horizontal(|ui| {
                                if !left_text.trim().is_empty() {
                                    ui.label(left_text);
                                }
                                if !status_var.trim().is_empty() {
                                    if let Some(st) = self.preview_bus.strings.get(status_var) {
                                        ui.separator();
                                        ui.label(st);
                                    }
                                }
                                if !actions.is_empty() || !right_text.trim().is_empty() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if !right_text.trim().is_empty() {
                                                ui.label(
                                                    egui::RichText::new(right_text).small().weak(),
                                                );
                                            }
                                            for act in actions.iter().rev() {
                                                if ui.small_button(&act.label).clicked() {
                                                    self.preview_bus.emit(&act.action_fn);
                                                    self.preview_log = format!(
                                                        "Preview: bus.emit({:?})",
                                                        act.action_fn
                                                    );
                                                }
                                            }
                                        },
                                    );
                                }
                            });
                        });
                    self.canvas_rects
                        .push((node.id, footer_resp.response.rect, false));
                    if edit_mode && selected_id == Some(node.id) {
                        ui.painter().rect_stroke(
                            footer_resp.response.rect.shrink(1.0),
                            3.0,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                        );
                    }
                }
            }

            // Render docked SidePanels trapped inside the center canvas under the Top Nav Bar
            let workspace_area = ui.available_rect_before_wrap();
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
                    let max_side_w = (workspace_area.width() * 0.65).max(200.0);
                    let panel_resp = panel
                        .default_width((*default_width).min(max_side_w))
                        .width_range(120.0..=max_side_w)
                        .resizable(true)
                        .show_inside(ui, |ui| {
                            // Lock inner width to the panel's dragged/default width so children can neither
                            // collapse the SidePanel back to 120px nor push it wider on repaint.
                            let side_w = ui.available_width();
                            ui.set_width(side_w);
                            ui.set_max_width(side_w);
                            let side_rect = ui.available_rect_before_wrap();
                            ui.set_clip_rect(ui.clip_rect().intersect(side_rect));
                            ui.style_mut().spacing.text_edit_width =
                                (side_rect.width() - 56.0).clamp(48.0, 170.0);
                            egui::ScrollArea::vertical()
                                .id_salt(format!("side_scroll_{}", node.id))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width((side_w - 8.0).max(80.0));
                                    for child in children {
                                        Self::render_preview_node(
                                            child,
                                            ui,
                                            &mut self.preview_bus,
                                            &self.assets,
                                            &mut self.preview_textures,
                                            &mut self.preview_log,
                                            selected_id,
                                            edit_mode,
                                            &mut self.canvas_rects,
                                        );
                                    }
                                });
                        });
                    self.canvas_rects
                        .push((node.id, panel_resp.response.rect, true));
                    if edit_mode && selected_id == Some(node.id) {
                        ui.painter().rect_stroke(
                            panel_resp.response.rect.shrink(1.0),
                            4.0,
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                        );
                    }
                }
            }

            // Main workspace canvas area (to the right/left of docked SidePanels)
            let canvas_area = ui.available_rect_before_wrap();
            let mut free_canvas_origin = canvas_area.min;
            let mut selected_resize_handle: Option<(usize, egui::Rect)> = None;

            // Subtle dot-matrix snap grid (replaces 12-column bars)
            if edit_mode && self.show_canvas_grid {
                let dot_step = self.snap_step.max(16.0);
                let dot_color = egui::Color32::from_rgba_unmultiplied(120, 130, 148, 55);
                let mut y = canvas_area.top() + dot_step;
                while y < canvas_area.bottom() {
                    let mut x = canvas_area.left() + dot_step;
                    while x < canvas_area.right() {
                        ui.painter()
                            .circle_filled(egui::pos2(x, y), 1.2, dot_color);
                        x += dot_step;
                    }
                    y += dot_step;
                }
            }

            // Render root-level widgets:
            // - `free_pos == true`: positioned at exact (offset_x, offset_y) px with direct drag & corner resize
            // - `free_pos == false`: standard vertical flow (for SplitView or legacy flow projects)
            egui::ScrollArea::both()
                .id_salt("central_preview_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    free_canvas_origin = ui.cursor().min;

                    // Compute virtual canvas extent so scrollbars appear if widgets are dragged far out
                    let mut max_x = canvas_area.width().max(320.0);
                    let mut max_y = canvas_area.height().max(320.0);
                    let mut has_free_nodes = false;
                    for node in &self.nodes {
                        if !node.widget.is_root_only() && node.free_pos {
                            has_free_nodes = true;
                            let est_w = if node.width > 1.0 { node.width } else { 220.0 };
                            let est_h = if node.height > 1.0 { node.height } else { 80.0 };
                            max_x = max_x.max(node.offset_x + est_w + 48.0);
                            max_y = max_y.max(node.offset_y + est_h + 48.0);
                        }
                    }

                    // Render any flow-layout root nodes first
                    for node in &self.nodes {
                        if !node.widget.is_root_only() && !node.free_pos {
                            Self::render_preview_node(
                                node,
                                ui,
                                &mut self.preview_bus,
                                &self.assets,
                                &mut self.preview_textures,
                                &mut self.preview_log,
                                selected_id,
                                edit_mode,
                                &mut self.canvas_rects,
                            );
                        }
                    }

                    // Render freeform (x, y) root nodes at exact pixel coordinates
                    for node in &self.nodes {
                        if !node.widget.is_root_only() && node.free_pos {
                            let avail_w = (canvas_area.width() - node.offset_x - 8.0).max(80.0);
                            let box_w = if node.width > 1.0 {
                                node.width
                            } else {
                                avail_w.min(260.0)
                            };
                            let box_h = if node.height > 1.0 {
                                node.height
                            } else {
                                400.0
                            };
                            let pos = free_canvas_origin
                                + egui::vec2(node.offset_x.max(0.0), node.offset_y.max(0.0));
                            let max_rect =
                                egui::Rect::from_min_size(pos, egui::vec2(box_w, box_h));
                            let is_container = node.widget.children().is_some();

                            let mut child_ui =
                                ui.new_child(egui::UiBuilder::new().max_rect(max_rect));
                            if node.width > 1.0 {
                                child_ui.set_width(node.width);
                                child_ui.set_max_width(node.width);
                                child_ui.style_mut().spacing.text_edit_width =
                                    (node.width - 56.0).clamp(48.0, node.width);
                                child_ui.style_mut().spacing.slider_width =
                                    (node.width - 84.0).clamp(48.0, node.width);
                            }
                            if node.height > 1.0 {
                                child_ui.set_min_height(node.height);
                            }
                            Self::render_preview_widget_inner(
                                node,
                                &mut child_ui,
                                &mut self.preview_bus,
                                &self.assets,
                                &mut self.preview_textures,
                                &mut self.preview_log,
                                selected_id,
                                edit_mode,
                                &mut self.canvas_rects,
                            );

                            let mut rect = child_ui.min_rect();
                            if node.width > 1.0 {
                                rect.max.x = (rect.min.x + node.width).max(rect.max.x);
                            }
                            if node.height > 1.0 {
                                rect.max.y = (rect.min.y + node.height).max(rect.max.y);
                            }
                            self.canvas_rects.push((node.id, rect, is_container));

                            if edit_mode && selected_id == Some(node.id) {
                                ui.painter().rect_stroke(
                                    rect.expand(2.0),
                                    4.0,
                                    egui::Stroke::new(
                                        2.0_f32,
                                        egui::Color32::from_rgb(88, 166, 255),
                                    ),
                                );
                                // Bottom-right resize handle square
                                let handle_rect = egui::Rect::from_center_size(
                                    rect.right_bottom() + egui::vec2(2.0, 2.0),
                                    egui::vec2(9.0, 9.0),
                                );
                                ui.painter().rect(
                                    handle_rect,
                                    2.0,
                                    egui::Color32::from_rgb(88, 166, 255),
                                    egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                                );
                                selected_resize_handle = Some((node.id, handle_rect.expand(4.0)));
                            } else if edit_mode && self.multi_selected.contains(&node.id) {
                                ui.painter().rect_stroke(
                                    rect.expand(2.0),
                                    4.0,
                                    egui::Stroke::new(
                                        2.0_f32,
                                        egui::Color32::from_rgb(56, 217, 169),
                                    ),
                                );
                            }
                        }
                    }

                    if has_free_nodes {
                        ui.allocate_space(egui::vec2(max_x, max_y));
                    }
                });

            // Capture origin and resize handle for direct drag/resize below
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::new("free_canvas_origin"), free_canvas_origin);
                if let Some((rid, rrect)) = selected_resize_handle {
                    d.insert_temp(egui::Id::new("selected_resize_handle"), (rid, rrect));
                } else {
                    d.remove::<(usize, egui::Rect)>(egui::Id::new("selected_resize_handle"));
                }
            });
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
                            selected_id,
                            edit_mode,
                            &mut self.canvas_rects,
                        );
                    }
                });
                self.preview_bus.bools.insert(open_var.clone(), open);
            }
        }

        // Direct canvas click-to-select, freeform (x, y) drag-to-move, corner resize & container reorder
        if self.canvas_edit_mode {
            let pointer_pos =
                ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
            let pressed = ctx.input(|i| i.pointer.primary_pressed());
            let down = ctx.input(|i| i.pointer.primary_down());
            let released = ctx.input(|i| i.pointer.primary_released());

            let free_origin = ctx
                .data(|d| d.get_temp::<egui::Pos2>(egui::Id::new("free_canvas_origin")))
                .unwrap_or(central_rect.min);
            let resize_handle =
                ctx.data(|d| d.get_temp::<(usize, egui::Rect)>(egui::Id::new("selected_resize_handle")));

            let snap_enabled = self.snap_to_grid;
            let snap_step = self.snap_step.max(1.0);
            let snap_val = |v: f32| -> f32 {
                if snap_enabled {
                    (v / snap_step).round() * snap_step
                } else {
                    v.round()
                }
            };

            // Ignore canvas clicks/drags when a floating Window (AI Assistant, Module Manager,
            // Code Preview, Popups, etc.) is on top of the canvas under the cursor.
            let pointer_over_overlay = pointer_pos
                .and_then(|pos| ctx.layer_id_at(pos))
                .is_some_and(|layer| layer.order != egui::Order::Background);

            // Check if pointer is hovering the selected widget's bottom-right resize handle
            let over_resize = if pointer_over_overlay {
                None
            } else {
                match (pointer_pos, resize_handle) {
                    (Some(pos), Some((rid, rrect))) if rrect.contains(pos) => Some(rid),
                    _ => None,
                }
            };
            if over_resize.is_some() || self.resize_node_id.is_some() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeNwSe);
            }

            // Pick the smallest (innermost) widget rect containing the cursor
            let hit_node = if pointer_over_overlay {
                None
            } else {
                pointer_pos.and_then(|pos| {
                    if !central_rect.contains(pos) {
                        return None;
                    }
                    self.canvas_rects
                        .iter()
                        .filter(|(_, r, _)| r.contains(pos))
                        .min_by(|a, b| {
                            let area_a = a.1.width() * a.1.height();
                            let area_b = b.1.width() * b.1.height();
                            area_a.partial_cmp(&area_b).unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .copied()
                })
            };

            let shift_down = ctx.input(|i| i.modifiers.shift);
            if pressed && !pointer_over_overlay {
                self.drag_undo_pushed = false;
                self.drag_multi_starts.clear();
                if let Some(rid) = over_resize {
                    self.resize_node_id = Some(rid);
                    self.drag_node_id = None;
                } else if let Some((hit_id, hit_rect, _)) = hit_node {
                    if shift_down {
                        self.toggle_multi_select(hit_id);
                        self.drag_node_id = None;
                    } else {
                        if !self.multi_selected.contains(&hit_id) {
                            self.multi_selected.clear();
                        }
                        self.selected_id = Some(hit_id);
                        self.drag_node_id = Some(hit_id);
                        if let Some(pos) = pointer_pos {
                            self.drag_grab_offset = pos - hit_rect.min;
                        }
                        if self.multi_selected.len() >= 2 && self.multi_selected.contains(&hit_id) {
                            self.drag_multi_starts = self
                                .multi_selected
                                .iter()
                                .filter_map(|&mid| {
                                    self.nodes
                                        .iter()
                                        .find(|n| n.id == mid && !n.widget.is_root_only() && n.free_pos)
                                        .map(|n| (mid, n.offset_x, n.offset_y))
                                })
                                .collect();
                        }
                    }
                } else if !shift_down {
                    self.multi_selected.clear();
                }
            }

            // 1. Live corner drag-to-resize for freeform widgets
            if let Some(rid) = self.resize_node_id {
                if down {
                    if let Some(pos) = pointer_pos {
                        if !self.drag_undo_pushed {
                            self.push_undo();
                            self.drag_undo_pushed = true;
                        }
                        if let Some(node) = Self::find_node_mut(&mut self.nodes, rid) {
                            let new_w = snap_val((pos.x - free_origin.x - node.offset_x).max(40.0)).max(40.0);
                            let new_h = snap_val((pos.y - free_origin.y - node.offset_y).max(24.0)).max(24.0);
                            node.width = new_w;
                            // Allow vertical height resizing on all TextInputs (auto-enabling multiline when dragged taller than 40px)
                            if let WidgetNode::TextInput { multiline, .. } = &mut node.widget {
                                if new_h >= 40.0 {
                                    *multiline = true;
                                }
                            }
                            let resizable_h = matches!(
                                node.widget,
                                WidgetNode::TextInput { .. }
                                    | WidgetNode::ListView { .. }
                                    | WidgetNode::Canvas { .. }
                                    | WidgetNode::AnalogClock { .. }
                                    | WidgetNode::ScrollArea { .. }
                                    | WidgetNode::Vertical { .. }
                                    | WidgetNode::Horizontal { .. }
                            );
                            if resizable_h {
                                node.height = new_h;
                            }
                            let painter = ctx.layer_painter(egui::LayerId::new(
                                egui::Order::Foreground,
                                egui::Id::new("canvas_drag_overlay"),
                            ));
                            let label = if resizable_h {
                                format!("{:.0} × {:.0} px", node.width, node.height)
                            } else {
                                format!("W: {:.0} px", node.width)
                            };
                            let pill_rect = egui::Rect::from_min_size(
                                pos + egui::vec2(12.0, 12.0),
                                egui::vec2(108.0, 22.0),
                            );
                            painter.rect_filled(
                                pill_rect,
                                4.0,
                                egui::Color32::from_rgba_unmultiplied(24, 30, 44, 235),
                            );
                            painter.rect_stroke(
                                pill_rect,
                                4.0,
                                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                            );
                            painter.text(
                                pill_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                label,
                                egui::FontId::proportional(11.0),
                                egui::Color32::WHITE,
                            );
                        }
                    }
                } else {
                    self.resize_node_id = None;
                    self.drag_undo_pushed = false;
                }
            } else if let Some(dragged_id) = self.drag_node_id {
                let is_freeform = self
                    .nodes
                    .iter()
                    .find(|n| n.id == dragged_id)
                    .is_some_and(|n| !n.widget.is_root_only() && n.free_pos);

                if is_freeform {
                    // 2. Live freeform (x, y) drag-to-move right on the canvas!
                    if down {
                        if let Some(pos) = pointer_pos {
                            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                            if !self.drag_undo_pushed {
                                self.push_undo();
                                self.drag_undo_pushed = true;
                            }
                            let raw_x = (pos.x - self.drag_grab_offset.x - free_origin.x).max(0.0);
                            let raw_y = (pos.y - self.drag_grab_offset.y - free_origin.y).max(0.0);
                            let new_x = snap_val(raw_x).max(0.0);
                            let new_y = snap_val(raw_y).max(0.0);
                            if self.drag_multi_starts.len() >= 2 {
                                if let Some(&(_, start_x, start_y)) =
                                    self.drag_multi_starts.iter().find(|(mid, _, _)| *mid == dragged_id)
                                {
                                    let dx = new_x - start_x;
                                    let dy = new_y - start_y;
                                    for &(mid, sx, sy) in &self.drag_multi_starts {
                                        if let Some(node) = self.nodes.iter_mut().find(|n| n.id == mid) {
                                            node.offset_x = (sx + dx).max(0.0);
                                            node.offset_y = (sy + dy).max(0.0);
                                        }
                                    }
                                }
                            } else if let Some(node) = self.nodes.iter_mut().find(|n| n.id == dragged_id) {
                                node.offset_x = new_x;
                                node.offset_y = new_y;
                            }
                            let painter = ctx.layer_painter(egui::LayerId::new(
                                egui::Order::Foreground,
                                egui::Id::new("canvas_drag_overlay"),
                            ));
                            let pill_rect = egui::Rect::from_min_size(
                                pos + egui::vec2(14.0, 14.0),
                                egui::vec2(106.0, 22.0),
                            );
                            painter.rect_filled(
                                pill_rect,
                                4.0,
                                egui::Color32::from_rgba_unmultiplied(24, 30, 44, 235),
                            );
                            painter.rect_stroke(
                                pill_rect,
                                4.0,
                                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                            );
                            painter.text(
                                pill_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("X:{:.0}  Y:{:.0}", new_x, new_y),
                                egui::FontId::proportional(11.0),
                                egui::Color32::WHITE,
                            );
                        }
                    } else {
                        self.drag_node_id = None;
                        self.drag_undo_pushed = false;
                    }
                } else if down {
                    // 3. Flow-container drag-to-reorder / dock (e.g., inside SidePanel)
                    if let Some(pos) = pointer_pos {
                        let painter = ctx.layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            egui::Id::new("canvas_drag_overlay"),
                        ));
                        if let Some((target_id, target_rect, target_is_container)) = hit_node {
                            if target_id != dragged_id {
                                if target_is_container {
                                    painter.rect_stroke(
                                        target_rect.expand(2.0),
                                        4.0,
                                        egui::Stroke::new(
                                            2.5_f32,
                                            egui::Color32::from_rgb(56, 189, 248),
                                        ),
                                    );
                                } else {
                                    let after = pos.y > target_rect.center().y;
                                    let y = if after {
                                        target_rect.bottom() + 2.0
                                    } else {
                                        target_rect.top() - 2.0
                                    };
                                    painter.line_segment(
                                        [
                                            egui::pos2(target_rect.left(), y),
                                            egui::pos2(target_rect.right(), y),
                                        ],
                                        egui::Stroke::new(
                                            3.0_f32,
                                            egui::Color32::from_rgb(56, 189, 248),
                                        ),
                                    );
                                }
                            }
                        }
                        let pill_rect = egui::Rect::from_min_size(
                            pos + egui::vec2(12.0, 12.0),
                            egui::vec2(150.0, 22.0),
                        );
                        painter.rect_filled(
                            pill_rect,
                            4.0,
                            egui::Color32::from_rgba_unmultiplied(24, 30, 44, 230),
                        );
                        painter.rect_stroke(
                            pill_rect,
                            4.0,
                            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(88, 166, 255)),
                        );
                        painter.text(
                            pill_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Moving widget (Esc cancel)",
                            egui::FontId::proportional(11.0),
                            egui::Color32::WHITE,
                        );
                    }
                } else if released {
                    self.drag_node_id = None;
                    self.drag_undo_pushed = false;
                    if let (Some(pos), Some((target_id, target_rect, target_is_container))) =
                        (pointer_pos, hit_node)
                    {
                        if target_id != dragged_id {
                            let after = pos.y > target_rect.center().y;
                            self.relocate_node(dragged_id, target_id, target_is_container, after);
                        }
                    }
                } else {
                    self.drag_node_id = None;
                    self.drag_undo_pushed = false;
                }
            }
        } else if !ctx.input(|i| i.pointer.any_down()) {
            self.drag_node_id = None;
            self.resize_node_id = None;
            self.drag_undo_pushed = false;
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

        // Floating Inspector Window (when visible and undocked)
        if self.show_inspector && self.inspector_floating {
            let mut open = self.show_inspector;
            egui::Window::new("Inspector")
                .open(&mut open)
                .default_width(275.0)
                .default_height(520.0)
                .resizable(true)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("floating_inspector_scroll")
                        .show(ui, |ui| {
                            self.render_inspector(ui);
                        });
                });
            self.show_inspector = open;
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
