use crate::theme_editor::ThemeConfig;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum WidgetNode {
    TopMenuBar {
        #[serde(default)]
        brand: String,
        menus: Vec<MenuSpec>,
        #[serde(default)]
        quick_actions: Vec<MenuItemSpec>,
        #[serde(default)]
        right_actions: Vec<MenuItemSpec>,
    },
    BottomBar {
        left_text: String,
        #[serde(default)]
        status_var: String,
        #[serde(default)]
        right_text: String,
        #[serde(default)]
        actions: Vec<MenuItemSpec>,
    },
    SidePanel {
        id: String,
        is_left: bool,
        default_width: f32,
        children: Vec<CanvasNode>,
    },
    Window {
        title: String,
        open_var: String,
        children: Vec<CanvasNode>,
    },
    Horizontal {
        children: Vec<CanvasNode>,
    },
    Vertical {
        children: Vec<CanvasNode>,
    },
    ScrollArea {
        id: String,
        vertical: bool,
        horizontal: bool,
        max_height: f32, // 0.0 = auto
        children: Vec<CanvasNode>,
    },
    Grid {
        id: String,
        num_columns: usize,
        striped: bool,
        children: Vec<CanvasNode>,
    },
    GridRow12 {
        gap: f32,
        show_guides: bool,
        children: Vec<CanvasNode>,
    },
    SplitView {
        id: String,
        vertical_split: bool, // true = Left | Right, false = Top / Bottom
        ratio: f32,           // 0.15..=0.85
        gap: f32,
        show_guides: bool,
        children: Vec<CanvasNode>,
    },
    CollapsingHeader {
        title: String,
        default_open: bool,
        children: Vec<CanvasNode>,
    },
    Heading {
        text: String,
    },
    Button {
        label: String,
        action_fn: String,
    },
    Switch {
        label: String,
        state_var: String,
    },
    TextInput {
        label: String,
        state_var: String,
        hint: String,
        #[serde(default)]
        multiline: bool,
        #[serde(default)]
        code_editor: bool,
    },
    Slider {
        label: String,
        state_var: String,
        min: f32,
        max: f32,
    },
    ComboBox {
        label: String,
        state_var: String,
        options: Vec<String>,
    },
    Image {
        asset_id: String,
        max_width: f32,  // 0.0 = auto
        max_height: f32, // 0.0 = auto
        rounding: f32,
    },
    ListView {
        label: String,
        items_var: String,
        selected_var: String,
        on_select_event: String,
        max_height: f32,
    },
    Canvas {
        id: String,
        commands_var: String,
        click_event: String,
        height: f32,
        show_grid: bool,
    },
    AnalogClock {
        tz_var: String,
        diameter: f32,
        show_tz_control: bool,
    },
}

impl WidgetNode {
    pub fn children(&self) -> Option<&Vec<CanvasNode>> {
        match self {
            Self::SidePanel { children, .. }
            | Self::Window { children, .. }
            | Self::Horizontal { children }
            | Self::Vertical { children }
            | Self::ScrollArea { children, .. }
            | Self::Grid { children, .. }
            | Self::GridRow12 { children, .. }
            | Self::SplitView { children, .. }
            | Self::CollapsingHeader { children, .. } => Some(children),
            _ => None,
        }
    }

    pub fn children_mut(&mut self) -> Option<&mut Vec<CanvasNode>> {
        match self {
            Self::SidePanel { children, .. }
            | Self::Window { children, .. }
            | Self::Horizontal { children }
            | Self::Vertical { children }
            | Self::ScrollArea { children, .. }
            | Self::Grid { children, .. }
            | Self::GridRow12 { children, .. }
            | Self::SplitView { children, .. }
            | Self::CollapsingHeader { children, .. } => Some(children),
            _ => None,
        }
    }

    pub fn is_root_only(&self) -> bool {
        matches!(
            self,
            Self::TopMenuBar { .. }
                | Self::BottomBar { .. }
                | Self::SidePanel { .. }
                | Self::Window { .. }
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MenuSpec {
    pub title: String,
    pub items: Vec<MenuItemSpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MenuItemSpec {
    pub label: String,
    pub action_fn: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextScript {
    #[default]
    Normal,
    Superscript,
    Subscript,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TextStyleSpec {
    #[serde(default)]
    pub align: TextAlign,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub script: TextScript,
    #[serde(default)]
    pub font_size: f32, // 0.0 = default
}

impl TextStyleSpec {
    pub fn is_custom(&self) -> bool {
        self.align != TextAlign::Left
            || self.bold
            || self.italic
            || self.underline
            || self.script != TextScript::Normal
            || self.font_size > 1.0
    }
}

pub fn default_col_span() -> u8 {
    4
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CanvasNode {
    pub id: usize,
    #[serde(default = "default_col_span")]
    pub col_span: u8,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub free_pos: bool,
    #[serde(default)]
    pub text_color: Option<[u8; 3]>,
    #[serde(default)]
    pub bg_color: Option<[u8; 3]>,
    #[serde(default)]
    pub text_style: TextStyleSpec,
    pub widget: WidgetNode,
}

impl CanvasNode {
    pub fn new(id: usize, widget: WidgetNode) -> Self {
        Self {
            id,
            col_span: default_col_span(),
            offset_x: 0.0,
            offset_y: 0.0,
            width: 0.0,
            height: 0.0,
            free_pos: false,
            text_color: None,
            bg_color: None,
            text_style: TextStyleSpec::default(),
            widget,
        }
    }

    pub fn at(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        self.free_pos = true;
        self.offset_x = x;
        self.offset_y = y;
        self.width = w;
        self.height = h;
        self
    }

    pub fn display_name(&self) -> String {
        match &self.widget {
            WidgetNode::TopMenuBar { .. } => "Top Nav Bar".to_owned(),
            WidgetNode::BottomBar { left_text, .. } => {
                if left_text.trim().is_empty() {
                    "Footer Status Bar".to_owned()
                } else {
                    format!("Footer: {}", left_text)
                }
            }
            WidgetNode::SidePanel { id, is_left, .. } => {
                let side = if *is_left { "Left" } else { "Right" };
                format!("SidePanel ({}): {}", side, id)
            }
            WidgetNode::Window { title, .. } => format!("Window: {}", title),
            WidgetNode::Horizontal { .. } => "Horizontal Row".to_owned(),
            WidgetNode::Vertical { .. } => "Vertical Column".to_owned(),
            WidgetNode::ScrollArea { id, .. } => format!("ScrollArea: {}", id),
            WidgetNode::Grid {
                id, num_columns, ..
            } => format!("Grid ({} cols): {}", num_columns, id),
            WidgetNode::GridRow12 { children, .. } => {
                format!("12-Col Grid ({} item(s))", children.len())
            }
            WidgetNode::SplitView {
                id,
                vertical_split,
                ..
            } => {
                let kind = if *vertical_split { "L | R" } else { "T / B" };
                format!("Split ({kind}): {id}")
            }
            WidgetNode::CollapsingHeader { title, .. } => format!("Collapsing: {}", title),
            WidgetNode::Heading { text } => format!("Heading: {}", text),
            WidgetNode::Button { label, .. } => format!("Button: {}", label),
            WidgetNode::Switch { label, .. } => format!("Switch: {}", label),
            WidgetNode::TextInput { label, .. } => format!("Text Input: {}", label),
            WidgetNode::Slider { label, .. } => format!("Slider: {}", label),
            WidgetNode::ComboBox { label, .. } => format!("ComboBox: {}", label),
            WidgetNode::Image { asset_id, .. } => {
                if asset_id.is_empty() {
                    "Image (unassigned)".to_owned()
                } else {
                    format!("Image: {}", asset_id)
                }
            }
            WidgetNode::ListView {
                label, items_var, ..
            } => {
                if label.is_empty() {
                    format!("ListView: {}", items_var)
                } else {
                    format!("ListView: {}", label)
                }
            }
            WidgetNode::Canvas { id, .. } => format!("Canvas: {}", id),
            WidgetNode::AnalogClock { .. } => "Analog Clock".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetKind {
    Image,
    Font,
    Audio,
}

impl AssetKind {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "ttf" | "otf" => Self::Font,
            "wav" | "ogg" | "mp3" | "flac" => Self::Audio,
            _ => Self::Image,
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Image => "🖼 Image",
            Self::Font => "🔤 Font",
            Self::Audio => "🔊 Audio",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetEntry {
    pub id: String,
    pub kind: AssetKind,
    pub source_path: String,
    pub file_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CargoDependency {
    pub crate_name: String,
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrefabFile {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dependencies: Vec<CargoDependency>,
    pub root: CanvasNode,
}

#[derive(Serialize, Deserialize)]
pub struct ProjectFile {
    pub next_id: usize,
    pub nodes: Vec<CanvasNode>,
    #[serde(default)]
    pub extra_deps: Vec<CargoDependency>,
    #[serde(default)]
    pub theme: ThemeConfig,
    #[serde(default)]
    pub enabled_modules: Vec<String>,
    #[serde(default)]
    pub assets: Vec<AssetEntry>,
}

pub fn sanitize_ident(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.chars().next().unwrap().is_ascii_digit() {
        format!("item_{}", cleaned)
    } else {
        cleaned
    }
}

pub fn reassign_ids(node: &mut CanvasNode, next_id: &mut usize) {
    node.id = *next_id;
    *next_id += 1;
    if let Some(children) = node.widget.children_mut() {
        for child in children {
            reassign_ids(child, next_id);
        }
    }
}
