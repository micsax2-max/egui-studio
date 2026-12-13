use crate::codegen::generate_rust_code;
use crate::model::{
    CanvasNode, MenuItemSpec, MenuSpec, ProjectFile, TextAlign, WidgetNode,
};
use crate::theme_editor::ThemeConfig;
use aiep_core::{
    AiEngine, EngineError, EngineInfo, ExportResult, InspectEnvelope, InspectRequest, NodeReport,
    RenderOptions,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;

const STUDIO_AIEP_SCHEMA: &str = r#"# egui Studio AIEP v0.1 Schema (domain: "ui")
Return ONE JSON object per turn. No prose outside JSON.

## Commands (pipe / mcp exec_command)
- {"cmd":"ping"}
- {"cmd":"inspect"}
- {"cmd":"clear"}
- {"cmd":"add_widget","kind":"button|heading|text_input|code_editor|switch|slider|list_view|canvas|analog_clock|side_panel|top_menu_bar|bottom_bar","label":"Text","x":24,"y":24,"w":120,"h":36,"key":"state.key","event":"action.ev","parent_id":null,"text_color":[255,255,255],"bg_color":[37,99,235],"align":"left|center|right|justify","bold":false}
- {"cmd":"update_widget","id":2,"label":"New","x":40,"y":80,"w":140,"h":40,"key":"k","event":"e","text_color":[255,200,80],"bg_color":[40,120,220],"align":"center","bold":true}
- {"cmd":"move_widget","id":2,"x":120,"y":80}
- {"cmd":"resize_widget","id":2,"w":240,"h":120}
- {"cmd":"remove_widget","id":2}
- {"cmd":"set_theme","preset":"midnight|warm_slate|emerald_night|nordic_frost|rose_noir|royal_amethyst|clean_light|warm_paper","dark_mode":false,"panel_fill":[173,216,230],"window_fill":[200,230,245],"text_color":[0,0,0],"text_hover_color":[20,60,140],"accent_color":[37,99,235],"widget_bg":[220,238,248]}
- {"cmd":"apply_scene","scene":{"title":"App","theme":"midnight","widgets":[...]}}

## Declarative Scene (render_scene)
{"title":"My App","theme":"midnight","widgets":[{"kind":"heading","label":"Hello","x":24,"y":16,"w":240,"h":32,"bold":true},{"kind":"button","label":"Run","x":24,"y":64,"w":110,"h":36,"event":"app.run"}]}

## Rules
- All coordinates (x, y, w, h) are in pixels >= 0. Avoid overlapping freeform widgets.
- Every button should set a non-empty "event"; every input/switch/slider should set "key".
- Use node IDs from InspectEnvelope.nodes when calling update_widget, move_widget, resize_widget, or remove_widget.
"#;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SceneWidgetSpec {
    #[serde(default)]
    pub id: Option<usize>,
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub w: f32,
    #[serde(default)]
    pub h: f32,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub parent_id: Option<usize>,
    #[serde(default)]
    pub text_color: Option<[u8; 3]>,
    #[serde(default)]
    pub bg_color: Option<[u8; 3]>,
    #[serde(default)]
    pub align: Option<String>,
    #[serde(default)]
    pub bold: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppScene {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub widgets: Vec<SceneWidgetSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum UiCommand {
    Ping,
    Inspect,
    Clear,
    AddWidget {
        kind: String,
        #[serde(default)]
        label: String,
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
        #[serde(default)]
        w: f32,
        #[serde(default)]
        h: f32,
        #[serde(default)]
        key: Option<String>,
        #[serde(default)]
        event: Option<String>,
        #[serde(default)]
        parent_id: Option<usize>,
        #[serde(default)]
        text_color: Option<[u8; 3]>,
        #[serde(default)]
        bg_color: Option<[u8; 3]>,
        #[serde(default)]
        align: Option<String>,
        #[serde(default)]
        bold: Option<bool>,
    },
    UpdateWidget {
        id: usize,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        x: Option<f32>,
        #[serde(default)]
        y: Option<f32>,
        #[serde(default)]
        w: Option<f32>,
        #[serde(default)]
        h: Option<f32>,
        #[serde(default)]
        key: Option<String>,
        #[serde(default)]
        event: Option<String>,
        #[serde(default)]
        text_color: Option<[u8; 3]>,
        #[serde(default)]
        bg_color: Option<[u8; 3]>,
        #[serde(default)]
        align: Option<String>,
        #[serde(default)]
        bold: Option<bool>,
    },
    MoveWidget {
        id: usize,
        x: f32,
        y: f32,
    },
    ResizeWidget {
        id: usize,
        w: f32,
        h: f32,
    },
    RemoveWidget {
        id: usize,
    },
    SetTheme {
        #[serde(default)]
        preset: Option<String>,
        #[serde(default)]
        dark_mode: Option<bool>,
        #[serde(default)]
        panel_fill: Option<[u8; 3]>,
        #[serde(default)]
        window_fill: Option<[u8; 3]>,
        #[serde(default)]
        text_color: Option<[u8; 3]>,
        #[serde(default)]
        text_hover_color: Option<[u8; 3]>,
        #[serde(default)]
        accent_color: Option<[u8; 3]>,
        #[serde(default)]
        widget_bg: Option<[u8; 3]>,
    },
    ApplyScene {
        scene: AppScene,
    },
}

#[derive(Clone)]
pub struct StudioAiepEngine {
    pub next_id: usize,
    pub nodes: Vec<CanvasNode>,
    pub theme: ThemeConfig,
    pub title: String,
}

impl Default for StudioAiepEngine {
    fn default() -> Self {
        Self {
            next_id: 1,
            nodes: Vec::new(),
            theme: ThemeConfig::midnight_dark(),
            title: "egui Studio App".to_owned(),
        }
    }
}

impl StudioAiepEngine {
    pub fn from_state(next_id: usize, nodes: Vec<CanvasNode>, theme: ThemeConfig) -> Self {
        Self {
            next_id: next_id.max(1),
            nodes,
            theme,
            title: "egui Studio App".to_owned(),
        }
    }

    fn alloc_id(&mut self) -> usize {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    fn parse_align(s: &str) -> TextAlign {
        match s.trim().to_ascii_lowercase().as_str() {
            "center" | "centre" => TextAlign::Center,
            "right" => TextAlign::Right,
            "justify" | "justified" => TextAlign::Justify,
            _ => TextAlign::Left,
        }
    }

    fn apply_theme_preset(&mut self, preset: &str) -> Result<(), EngineError> {
        let keep_path = self.theme.custom_font_path.clone();
        let keep_file = self.theme.custom_font_file.clone();
        let mut cfg = match preset.trim().to_ascii_lowercase().as_str() {
            "midnight" | "midnight_dark" | "dark" => ThemeConfig::midnight_dark(),
            "warm_slate" | "slate" => ThemeConfig::warm_slate(),
            "emerald_night" | "emerald" => ThemeConfig::emerald_night(),
            "nordic_frost" | "nordic" => ThemeConfig::nordic_frost(),
            "rose_noir" | "rose" => ThemeConfig::rose_noir(),
            "royal_amethyst" | "amethyst" | "purple" => ThemeConfig::royal_amethyst(),
            "clean_light" | "light" => ThemeConfig::clean_light(),
            "warm_paper" | "paper" => ThemeConfig::warm_paper(),
            other => {
                return Err(EngineError::invalid(format!(
                    "Unknown theme preset '{other}'. Valid: midnight, warm_slate, emerald_night, nordic_frost, rose_noir, royal_amethyst, clean_light, warm_paper"
                )));
            }
        };
        cfg.custom_font_path = keep_path;
        cfg.custom_font_file = keep_file;
        self.theme = cfg;
        Ok(())
    }

    fn build_node_from_spec(&mut self, spec: &SceneWidgetSpec) -> Result<CanvasNode, EngineError> {
        let id = spec.id.unwrap_or_else(|| self.alloc_id());
        if id >= self.next_id {
            self.next_id = id + 1;
        }
        let kind = spec.kind.trim().to_ascii_lowercase();
        let label = spec.label.clone();
        let default_key = format!("{}_{}", kind, id);

        let widget = match kind.as_str() {
            "heading" | "label" => WidgetNode::Heading {
                text: if label.is_empty() {
                    format!("Heading {}", id)
                } else {
                    label
                },
            },
            "button" => WidgetNode::Button {
                label: if label.is_empty() {
                    format!("Button {}", id)
                } else {
                    label
                },
                action_fn: spec
                    .event
                    .clone()
                    .unwrap_or_else(|| format!("btn.click_{}", id)),
            },
            "text_input" | "input" => WidgetNode::TextInput {
                label,
                state_var: spec.key.clone().unwrap_or(default_key),
                hint: "Type here...".to_owned(),
                multiline: spec.h >= 48.0,
                code_editor: false,
            },
            "code_editor" | "editor" => WidgetNode::TextInput {
                label,
                state_var: spec.key.clone().unwrap_or(default_key),
                hint: "// Code...".to_owned(),
                multiline: true,
                code_editor: true,
            },
            "switch" | "checkbox" => WidgetNode::Switch {
                label: if label.is_empty() {
                    format!("Option {}", id)
                } else {
                    label
                },
                state_var: spec.key.clone().unwrap_or(default_key),
            },
            "slider" => WidgetNode::Slider {
                label: if label.is_empty() {
                    format!("Value {}", id)
                } else {
                    label
                },
                state_var: spec.key.clone().unwrap_or(default_key),
                min: 0.0,
                max: 100.0,
            },
            "list_view" | "list" => WidgetNode::ListView {
                label,
                items_var: spec.key.clone().unwrap_or_else(|| "list.items".to_owned()),
                selected_var: "list.selected".to_owned(),
                on_select_event: spec
                    .event
                    .clone()
                    .unwrap_or_else(|| "list.item_clicked".to_owned()),
                max_height: if spec.h > 40.0 { spec.h } else { 180.0 },
            },
            "canvas" => WidgetNode::Canvas {
                id: format!("canvas_{}", id),
                commands_var: spec
                    .key
                    .clone()
                    .unwrap_or_else(|| "canvas.commands".to_owned()),
                click_event: spec
                    .event
                    .clone()
                    .unwrap_or_else(|| "canvas.clicked".to_owned()),
                height: if spec.h > 40.0 { spec.h } else { 240.0 },
                show_grid: true,
            },
            "analog_clock" | "clock" => WidgetNode::AnalogClock {
                tz_var: spec
                    .key
                    .clone()
                    .unwrap_or_else(|| "clock.tz_offset".to_owned()),
                diameter: if spec.w > 80.0 { spec.w.min(360.0) } else { 200.0 },
                show_tz_control: true,
            },
            "side_panel" => WidgetNode::SidePanel {
                id: if label.is_empty() {
                    format!("side_panel_{}", id)
                } else {
                    label
                },
                is_left: true,
                default_width: if spec.w > 100.0 { spec.w } else { 220.0 },
                children: Vec::new(),
            },
            "top_menu_bar" | "nav_bar" => WidgetNode::TopMenuBar {
                brand: if label.is_empty() {
                    self.title.clone()
                } else {
                    label
                },
                menus: vec![MenuSpec {
                    title: "File".to_owned(),
                    items: vec![MenuItemSpec {
                        label: "Save".to_owned(),
                        action_fn: "config.save".to_owned(),
                    }],
                }],
                quick_actions: Vec::new(),
                right_actions: Vec::new(),
            },
            "bottom_bar" | "footer_bar" => WidgetNode::BottomBar {
                left_text: if label.is_empty() {
                    self.title.clone()
                } else {
                    label
                },
                status_var: spec.key.clone().unwrap_or_else(|| "io.status".to_owned()),
                right_text: "egui Studio".to_owned(),
                actions: Vec::new(),
            },
            other => {
                return Err(EngineError::invalid(format!(
                    "Unsupported widget kind '{other}'. Valid: button, heading, text_input, code_editor, switch, slider, list_view, canvas, analog_clock, side_panel, top_menu_bar, bottom_bar"
                )));
            }
        };

        let mut node = CanvasNode::new(id, widget);
        if !node.widget.is_root_only() && spec.parent_id.is_none() {
            node.free_pos = true;
            node.offset_x = spec.x.max(0.0);
            node.offset_y = spec.y.max(0.0);
            node.width = if spec.w > 1.0 {
                spec.w
            } else {
                match &node.widget {
                    WidgetNode::Button { .. } => 104.0,
                    WidgetNode::TextInput { multiline: true, .. } => 320.0,
                    WidgetNode::TextInput { .. } | WidgetNode::Slider { .. } => 220.0,
                    WidgetNode::AnalogClock { diameter, .. } => *diameter + 20.0,
                    WidgetNode::ListView { .. } | WidgetNode::Canvas { .. } => 260.0,
                    _ => 180.0,
                }
            };
            node.height = spec.h.max(0.0);
        }
        node.text_color = spec.text_color;
        node.bg_color = spec.bg_color;
        if let Some(ref a) = spec.align {
            node.text_style.align = Self::parse_align(a);
        }
        if let Some(b) = spec.bold {
            node.text_style.bold = b;
        }
        Ok(node)
    }

    fn find_node_mut(nodes: &mut [CanvasNode], id: usize) -> Option<&mut CanvasNode> {
        for n in nodes.iter_mut() {
            if n.id == id {
                return Some(n);
            }
            if let Some(children) = n.widget.children_mut() {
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
        for n in nodes.iter_mut() {
            if let Some(children) = n.widget.children_mut() {
                if Self::remove_node(children, id) {
                    return true;
                }
            }
        }
        false
    }

    fn widget_kind_str(w: &WidgetNode) -> &'static str {
        match w {
            WidgetNode::TopMenuBar { .. } => "top_menu_bar",
            WidgetNode::BottomBar { .. } => "bottom_bar",
            WidgetNode::SidePanel { .. } => "side_panel",
            WidgetNode::Window { .. } => "window",
            WidgetNode::Horizontal { .. } => "horizontal",
            WidgetNode::Vertical { .. } => "vertical",
            WidgetNode::ScrollArea { .. } => "scroll_area",
            WidgetNode::Grid { .. } => "grid",
            WidgetNode::GridRow12 { .. } => "grid_12",
            WidgetNode::SplitView { .. } => "split_view",
            WidgetNode::CollapsingHeader { .. } => "collapsing",
            WidgetNode::Heading { .. } => "heading",
            WidgetNode::Button { .. } => "button",
            WidgetNode::Switch { .. } => "switch",
            WidgetNode::TextInput { code_editor: true, .. } => "code_editor",
            WidgetNode::TextInput { .. } => "text_input",
            WidgetNode::Slider { .. } => "slider",
            WidgetNode::ComboBox { .. } => "combo_box",
            WidgetNode::Image { .. } => "image",
            WidgetNode::ListView { .. } => "list_view",
            WidgetNode::Canvas { .. } => "canvas",
            WidgetNode::AnalogClock { .. } => "analog_clock",
        }
    }

    fn collect_reports(
        nodes: &[CanvasNode],
        out: &mut Vec<NodeReport>,
        warnings: &mut Vec<String>,
        free_rects: &mut Vec<(usize, f64, f64, f64, f64)>,
    ) {
        for n in nodes {
            let kind = Self::widget_kind_str(&n.widget).to_owned();
            let est_w = if n.width > 1.0 { n.width as f64 } else { 140.0 };
            let est_h = if n.height > 1.0 {
                n.height as f64
            } else {
                match &n.widget {
                    WidgetNode::TextInput { multiline: true, .. } => 120.0,
                    WidgetNode::AnalogClock { diameter, .. } => *diameter as f64 + 28.0,
                    WidgetNode::Canvas { height, .. } => *height as f64,
                    WidgetNode::ListView { max_height, .. } => (*max_height as f64).min(200.0),
                    _ => 32.0,
                }
            };
            let bounds = if !n.widget.is_root_only() && n.free_pos {
                let x0 = n.offset_x as f64;
                let y0 = n.offset_y as f64;
                let x1 = x0 + est_w;
                let y1 = y0 + est_h;
                free_rects.push((n.id, x0, y0, x1, y1));
                if x0 < 0.0 || y0 < 0.0 {
                    warnings.push(format!("node {} ({kind}) has negative coordinates", n.id));
                }
                if x1 > 1600.0 || y1 > 1200.0 {
                    warnings.push(format!("node {} ({kind}) extends beyond standard viewport ({x1:.0}x{y1:.0})", n.id));
                }
                Some(vec![x0, y0, x1, y1])
            } else {
                None
            };

            // Quantitative wiring & label checks
            match &n.widget {
                WidgetNode::Button { label, action_fn } => {
                    if label.trim().is_empty() {
                        warnings.push(format!("button {} has empty label", n.id));
                    }
                    if action_fn.trim().is_empty() {
                        warnings.push(format!("button {} ('{}') has empty event key", n.id, label));
                    }
                }
                WidgetNode::TextInput { state_var, .. }
                | WidgetNode::Switch { state_var, .. }
                | WidgetNode::Slider { state_var, .. } => {
                    if state_var.trim().is_empty() {
                        warnings.push(format!("{kind} {} has empty DataBus key", n.id));
                    }
                }
                _ => {}
            }

            let metrics = json!({
                "label": n.display_name(),
                "free_pos": n.free_pos,
                "children": n.widget.children().map(|c| c.len()).unwrap_or(0),
            });

            out.push(NodeReport {
                id: n.id.to_string(),
                kind,
                visible: true,
                bounds,
                metrics,
            });

            if let Some(children) = n.widget.children() {
                Self::collect_reports(children, out, warnings, free_rects);
            }
        }
    }
}

impl AiEngine for StudioAiepEngine {
    type Scene = AppScene;
    type Command = UiCommand;

    fn info(&self) -> EngineInfo {
        EngineInfo::new(
            "egui_studio",
            env!("CARGO_PKG_VERSION"),
            "ui",
            "Declarative visual Rust/egui desktop UI studio engine",
        )
        .with_formats(&["json", "rs"])
    }

    fn schema(&self) -> &'static str {
        STUDIO_AIEP_SCHEMA
    }

    fn render_scene(
        &mut self,
        scene: Self::Scene,
        _opts: &RenderOptions,
    ) -> Result<InspectEnvelope, EngineError> {
        if !scene.title.trim().is_empty() {
            self.title = scene.title.clone();
        }
        if let Some(ref preset) = scene.theme {
            self.apply_theme_preset(preset)?;
        }
        self.nodes.clear();
        self.next_id = 1;
        for spec in &scene.widgets {
            let node = self.build_node_from_spec(spec)?;
            if let Some(pid) = spec.parent_id {
                if let Some(parent) = Self::find_node_mut(&mut self.nodes, pid) {
                    if let Some(children) = parent.widget.children_mut() {
                        children.push(node);
                        continue;
                    }
                }
            }
            self.nodes.push(node);
        }
        self.inspect(&InspectRequest::default())
    }

    fn exec_command(&mut self, cmd: Self::Command) -> Result<Value, EngineError> {
        match cmd {
            UiCommand::Ping => Ok(json!({ "pong": true, "node_count": self.nodes.len() })),
            UiCommand::Inspect => {
                let env = self.inspect(&InspectRequest::default())?;
                serde_json::to_value(env).map_err(|e| EngineError::render(e.to_string()))
            }
            UiCommand::Clear => {
                self.nodes.retain(|n| n.widget.is_root_only());
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "cleared": true, "inspect": env }))
            }
            UiCommand::AddWidget {
                kind,
                label,
                x,
                y,
                w,
                h,
                key,
                event,
                parent_id,
                text_color,
                bg_color,
                align,
                bold,
            } => {
                let spec = SceneWidgetSpec {
                    id: None,
                    kind,
                    label,
                    x,
                    y,
                    w,
                    h,
                    key,
                    event,
                    parent_id,
                    text_color,
                    bg_color,
                    align,
                    bold,
                };
                let node = self.build_node_from_spec(&spec)?;
                let new_id = node.id;
                if let Some(pid) = parent_id {
                    let parent = Self::find_node_mut(&mut self.nodes, pid)
                        .ok_or_else(|| EngineError::not_found(format!("parent_id {pid} not found")))?;
                    let children = parent
                        .widget
                        .children_mut()
                        .ok_or_else(|| EngineError::invalid(format!("node {pid} is not a container")))?;
                    children.push(node);
                } else {
                    self.nodes.push(node);
                }
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "id": new_id, "inspect": env }))
            }
            UiCommand::UpdateWidget {
                id,
                label,
                x,
                y,
                w,
                h,
                key,
                event,
                text_color,
                bg_color,
                align,
                bold,
            } => {
                let node = Self::find_node_mut(&mut self.nodes, id)
                    .ok_or_else(|| EngineError::not_found(format!("widget id {id} not found")))?;
                if let Some(nx) = x {
                    node.offset_x = nx.max(0.0);
                }
                if let Some(ny) = y {
                    node.offset_y = ny.max(0.0);
                }
                if let Some(nw) = w {
                    node.width = nw.max(0.0);
                }
                if let Some(nh) = h {
                    node.height = nh.max(0.0);
                }
                if let Some(tc) = text_color {
                    node.text_color = Some(tc);
                }
                if let Some(bc) = bg_color {
                    node.bg_color = Some(bc);
                }
                if let Some(ref a) = align {
                    node.text_style.align = Self::parse_align(a);
                }
                if let Some(b) = bold {
                    node.text_style.bold = b;
                }
                if let Some(lbl) = label {
                    match &mut node.widget {
                        WidgetNode::Heading { text } => *text = lbl,
                        WidgetNode::Button { label: l, .. }
                        | WidgetNode::Switch { label: l, .. }
                        | WidgetNode::TextInput { label: l, .. }
                        | WidgetNode::Slider { label: l, .. } => *l = lbl,
                        _ => {}
                    }
                }
                if let Some(k) = key {
                    match &mut node.widget {
                        WidgetNode::Switch { state_var, .. }
                        | WidgetNode::TextInput { state_var, .. }
                        | WidgetNode::Slider { state_var, .. } => *state_var = k,
                        WidgetNode::ListView { items_var, .. } => *items_var = k,
                        WidgetNode::AnalogClock { tz_var, .. } => *tz_var = k,
                        _ => {}
                    }
                }
                if let Some(ev) = event {
                    if let WidgetNode::Button { action_fn, .. } = &mut node.widget {
                        *action_fn = ev;
                    }
                }
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "updated": id, "inspect": env }))
            }
            UiCommand::MoveWidget { id, x, y } => {
                let (nx, ny) = {
                    let node = Self::find_node_mut(&mut self.nodes, id)
                        .ok_or_else(|| EngineError::not_found(format!("widget id {id} not found")))?;
                    node.offset_x = x.max(0.0);
                    node.offset_y = y.max(0.0);
                    (node.offset_x, node.offset_y)
                };
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "moved": id, "x": nx, "y": ny, "inspect": env }))
            }
            UiCommand::ResizeWidget { id, w, h } => {
                let (nw, nh) = {
                    let node = Self::find_node_mut(&mut self.nodes, id)
                        .ok_or_else(|| EngineError::not_found(format!("widget id {id} not found")))?;
                    node.width = w.max(24.0);
                    node.height = h.max(0.0);
                    if let WidgetNode::TextInput { multiline, .. } = &mut node.widget {
                        if node.height >= 40.0 {
                            *multiline = true;
                        }
                    }
                    (node.width, node.height)
                };
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "resized": id, "w": nw, "h": nh, "inspect": env }))
            }
            UiCommand::RemoveWidget { id } => {
                if !Self::remove_node(&mut self.nodes, id) {
                    return Err(EngineError::not_found(format!("widget id {id} not found")));
                }
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "removed": id, "inspect": env }))
            }
            UiCommand::SetTheme {
                preset,
                dark_mode,
                panel_fill,
                window_fill,
                text_color,
                text_hover_color,
                accent_color,
                widget_bg,
            } => {
                if let Some(ref p) = preset {
                    self.apply_theme_preset(p)?;
                }
                if let Some(dm) = dark_mode {
                    self.theme.dark_mode = dm;
                }
                if let Some([r, g, b]) = panel_fill {
                    self.theme.panel_fill = eframe::egui::Color32::from_rgb(r, g, b);
                }
                if let Some([r, g, b]) = window_fill {
                    self.theme.window_fill = eframe::egui::Color32::from_rgb(r, g, b);
                }
                if let Some([r, g, b]) = text_color {
                    self.theme.text_color = eframe::egui::Color32::from_rgb(r, g, b);
                }
                if let Some([r, g, b]) = text_hover_color {
                    self.theme.text_hover_color = eframe::egui::Color32::from_rgb(r, g, b);
                }
                if let Some([r, g, b]) = accent_color {
                    self.theme.accent_color = eframe::egui::Color32::from_rgb(r, g, b);
                }
                if let Some([r, g, b]) = widget_bg {
                    self.theme.widget_bg = eframe::egui::Color32::from_rgb(r, g, b);
                }
                let env = self.inspect(&InspectRequest::default())?;
                Ok(json!({ "theme_updated": true, "preset": preset, "inspect": env }))
            }
            UiCommand::ApplyScene { scene } => {
                let env = self.render_scene(scene, &RenderOptions::default())?;
                Ok(json!({ "applied_scene": true, "inspect": env }))
            }
        }
    }

    fn inspect(&self, _req: &InspectRequest) -> Result<InspectEnvelope, EngineError> {
        let mut reports = Vec::new();
        let mut warnings = Vec::new();
        let mut free_rects = Vec::new();

        Self::collect_reports(&self.nodes, &mut reports, &mut warnings, &mut free_rects);

        // Detect overlapping freeform widgets so Gemma-4 E2B can self-correct layouts!
        for i in 0..free_rects.len() {
            for j in (i + 1)..free_rects.len() {
                let (id_a, ax0, ay0, ax1, ay1) = free_rects[i];
                let (id_b, bx0, by0, bx1, by1) = free_rects[j];
                if ax0 < bx1 - 2.0 && ax1 > bx0 + 2.0 && ay0 < by1 - 2.0 && ay1 > by0 + 2.0 {
                    warnings.push(format!(
                        "overlap between node {} and node {} (move one so rects do not intersect)",
                        id_a, id_b
                    ));
                }
            }
        }

        let max_x = free_rects.iter().map(|r| r.3).fold(0.0_f64, f64::max);
        let max_y = free_rects.iter().map(|r| r.4).fold(0.0_f64, f64::max);
        let panel_count = self
            .nodes
            .iter()
            .filter(|n| n.widget.is_root_only())
            .count();

        Ok(InspectEnvelope {
            domain: "ui".to_owned(),
            summary: json!({
                "title": self.title,
                "node_count": reports.len(),
                "freeform_count": free_rects.len(),
                "panel_count": panel_count,
                "canvas_extent": [max_x.round(), max_y.round()],
                "dark_mode": self.theme.dark_mode,
                "warning_count": warnings.len(),
            }),
            nodes: reports,
            warnings,
            preview_path: None,
        })
    }

    fn export(&self, path: &str) -> Result<ExportResult, EngineError> {
        if path.ends_with(".rs") {
            let code = generate_rust_code(&self.nodes, &[]);
            fs::write(path, &code).map_err(|e| EngineError::io(e.to_string()))?;
            Ok(ExportResult {
                path: path.to_owned(),
                meta: json!({ "format": "rs", "bytes": code.len() }),
            })
        } else {
            let proj = ProjectFile {
                next_id: self.next_id,
                nodes: self.nodes.clone(),
                theme: self.theme.clone(),
                enabled_modules: Vec::new(),
                assets: Vec::new(),
                extra_deps: Vec::new(),
            };
            let json_str = serde_json::to_string_pretty(&proj)
                .map_err(|e| EngineError::render(e.to_string()))?;
            fs::write(path, &json_str).map_err(|e| EngineError::io(e.to_string()))?;
            Ok(ExportResult {
                path: path.to_owned(),
                meta: json!({ "format": "json", "bytes": json_str.len(), "nodes": self.nodes.len() }),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aiep_v01_conformance_passes() {
        let mut engine = StudioAiepEngine::default();
        let sample_scene = r#"{
            "title": "Conformance Demo",
            "theme": "midnight",
            "widgets": [
                {"kind": "heading", "label": "Hello AIEP", "x": 24, "y": 16, "w": 220, "h": 32, "bold": true},
                {"kind": "button", "label": "Run", "x": 24, "y": 64, "w": 110, "h": 36, "event": "demo.run"}
            ]
        }"#;
        let sample_cmd = r#"{"cmd":"add_widget","kind":"button","label":"Stop","x":152,"y":64,"w":110,"h":36,"event":"demo.stop"}"#;

        aiep_core::conformance::verify_engine(&mut engine, sample_scene, sample_cmd)
            .expect("StudioAiepEngine must pass AIEP v0.1 conformance");

        let env = engine.inspect(&InspectRequest::default()).expect("inspect");
        assert_eq!(env.nodes.len(), 3);
        assert!(env.warnings.is_empty(), "expected zero warnings, got {:?}", env.warnings);
    }
}
