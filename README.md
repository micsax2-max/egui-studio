# egui Studio

A visual Rust / `egui` desktop app studio with a 3-layer **HTML / CSS / JS** architecture:

- **Layout (`src/ui_layout.rs`)** — Visual Design Mode with live preview, Undo/Redo, Prefabs, Assets, and `syn` AST round-trip import.
- **Theme (`src/theme.rs`)** — Global `egui::Visuals` Theme Studio with presets, custom TTF/OTF font embedding, and live preview across the Studio.
- **Logic (`src/modules/*.rs`)** — Plug-and-play `DataBus` + `MiniModule` system with 18 built-in modules, external `.rs` module importing, and an integrated AI Code Assistant (Ollama, OpenAI, Gemini).

## Features

- **🧩 Design Mode**: Drag-free hierarchical visual builder supporting `TopMenuBar`, `SidePanel`, `Window`, `Horizontal`, `Vertical`, `ScrollArea`, `Grid`, `CollapsingHeader`, `Heading`, `Button`, `Switch`, `TextInput`, `Code Editor`, `Slider`, `ComboBox`, `Image`, `ListView`, and interactive 2D `Canvas`.
- **🖌 Global Theme**: Live `egui::Visuals` editor (Midnight, Warm Slate, Clean Light) + custom TTF/OTF font loader (`include_bytes!`).
- **🔍 Code Inspector**: Scans any Rust `src/` folder for `Color32`, spacing/rounding/font metrics, and UI strings with a visual diff confirmation modal.
- **🔌 18 Built-in `MiniModule`s**:
  - *Files & Data*: File Picker, Config Saver, File Read/Write
  - *OS & Desktop*: Clipboard, Open External, Desktop Notifications
  - *Network & Shell*: Non-blocking Shell Runner, Background HTTP Client
  - *Timing & Utilities*: Timer / Ticker, Text Filter, Activity Logger
  - *Pro Engines*: Disc & Volume Scanner, Media Probe (`ffprobe`), FFmpeg Tools, Image Cache Manager, Background Downloader, Dynamic List Manager, 2D Canvas Engine
- **🚀 One-Click Project Scaffolder & ▶ Run Console**: Exports a complete, warning-free Cargo project (`Cargo.toml`, `assets/`, `src/main.rs`, `src/ui_layout.rs`, `src/theme.rs`, `src/modules/*.rs`) and launches `cargo run` with live log streaming.
- **✨ AI Code Assistant**: Works with local Ollama, OpenAI, or Google Gemini to generate new `MiniModule`s or fix compiler errors straight from the Build Console.

## Quick Start

```bash
cargo run
```

See [GUIDE.md](GUIDE.md) for a step-by-step walkthrough of building your first app, or load one of the included example projects via **📂 Load JSON**:
- `projects/code_editor.json` — Multiline code editor with file I/O, terminal, and activity log
- `projects/file_manager_canvas.json` — Dynamic `ListView` file/item manager + interactive 2D `Canvas`

## Adding Your Own `MiniModule`

Drop any `.rs` file into `modules_lib/` (or click **📥 Import .rs Snippet** in the Module Manager) implementing:

```rust
use super::{DataBus, MiniModule};

pub struct MyModule;

impl MiniModule for MyModule {
    fn name(&self) -> &'static str {
        "My Module"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("my.action") {
            bus.strings.insert("my.output".to_owned(), "Hello from MyModule!".to_owned());
        }
    }
}
```

`egui Studio` automatically discovers its `DataBus` keys (`my.action`, `my.output`), adds them to the Inspector's **`▾ Keys`** dropdown, and bundles the file into exported projects.
