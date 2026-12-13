# egui Studio

A visual Rust / `egui` desktop app studio with a 3-layer **Layout / Theme / Logic** architecture, native **AIEP v0.1 (`aiep-core`)** protocol support, and a built-in **Local Gemma 4.0 (LM Studio / MLX)** closed-loop AI agent.

## Key Features

- **Freeform `(x, y)` Drag & Resize Canvas + Docked Frame**:
  - Docked `TopMenuBar`, `SidePanel`, and `BottomBar` (Footer) combined with a snap-to-grid freeform `(x, y, w, h)` workspace.
  - **Multi-Select & Align**: `Shift+Click` widgets to move groups together, or use **Align Left/Right/Top/Bottom/Center**, **Space H/V**, and **Same W/H**.
  - **Collapsible Panels & Free-Floating Inspector**: Hide the Left Panel or Inspector for maximum canvas space, or float the Inspector as a draggable window.
  - **Rich Text & Color Overrides**: Per-widget **Left / Center / Right / Justify** alignment, **Bold / Italic / Underline / Sup / Sub**, custom font size, plus independent **Font Color** and **Background Color** overrides.
  - **Keyboard Shortcuts**: `Cmd/Ctrl+Z` (Undo), `Cmd/Ctrl+Shift+Z` (Redo), `Cmd/Ctrl+D` (Duplicate), `Cmd/Ctrl+S` (Save JSON), `Delete`/`Backspace` (Remove), and Arrow-key pixel nudging.
  - **Built-in Analog Clock Widget**: Brass-bezel Roman-numeral ticking clock with UTC offset control.
- **Global Theme Studio (8 High-Contrast Presets)**:
  - `Midnight`, `Warm Slate`, `Emerald Night`, `Nordic Frost`, `Rose Noir`, `Royal Amethyst`, `Clean Light`, and `Warm Paper` — with automatic WCAG contrast text on highlighted buttons, Font & Rollover text color pickers, and custom `.ttf`/`.otf` font embedding.
- **Icon Sprite Slicer**:
  - Slice `6×4` sprite sheets with luminance background removal into `assets/icons/dark/` and `assets/icons/light/` PNGs, auto-reloaded into Design Mode's Hierarchy.
- **21 Built-in `MiniModule`s & 5 One-Click Demo Apps (`🎓 Demos`)**:
  - **Calculator**, **Sudoku (9×9)**, **Patience Solitaire**, **Code Editor**, and **File Manager & Canvas** — playable live in **`▶ Test`** mode and exportable as standalone Rust apps.
- **AIEP v0.1 Protocol (`info`, `schema`, `render`, `pipe`, `mcp`)**:
  - Implements `aiep_core::AiEngine` with quantitative `inspect()` bounds, metrics, overlap/wiring warnings, and automated conformance tests.
- **One-Click Project Scaffolder & Build/Run Console**:
  - Exports a complete, warning-free, scrollable Cargo project (`Cargo.toml`, `assets/`, `src/main.rs`, `src/ui_layout.rs`, `src/theme.rs`, `src/modules/*.rs`) and runs `cargo run` with live logs.

## Quick Start

> **Note:** `Cargo.toml` references `aiep-core` at `../aiep` ([AIEP---AI-Engine-Protocol](https://github.com/micsax2-max/AIEP---AI-Engine-Protocol)). Clone `aiep` alongside `ui_builder` before building.

```bash
cargo run
```

### AIEP CLI Mode
```bash
cargo run -- info
cargo run -- schema
printf '{"cmd":"ping"}\n{"cmd":"add_widget","kind":"button","label":"Launch","x":24,"y":64,"w":120,"h":36,"event":"app.launch"}\n' | cargo run -q -- pipe
cargo run -- mcp
```

## Connecting LM Studio with Gemma 4.0 (AIEP)

`egui Studio` drives local models through the compact **AIEP** JSON protocol (~1.4 KB schema + compact `InspectEnvelope` state) so small local models like **Gemma 4.0 E2B** can edit your UI directly without drowning in Rust source code:

1. **Load Gemma 4.0 in LM Studio**:
   - Download/load a Gemma 4.0 instruct model (e.g. `google/gemma-4-e2b` or `gemma-4-E2B-it-MLX-4bit`) in **LM Studio**.
   - *(Recommended for speed)* Turn **Thinking / Reasoning** off (or low) in LM Studio's model settings so JSON commands return in a few seconds.
   - Open the **Developer / Local Server** tab in LM Studio and click **Start Server** (default port `1234`).
2. **Connect in `egui Studio`**:
   - Click **✨ AI Assistant** in the top bar.
   - Expand **API & Local Model Settings**:
     - **Provider**: `Local Gemma-4 (AIEP)`
     - **Runner**: `LM Studio / Local Server`
     - Click **`LM Studio (:1234)`** (sets `http://127.0.0.1:1234/v1/chat/completions`), then click **`Detect Model`** to automatically fill in the loaded model ID.
3. **Edit Your App Live**:
   - Enter a goal (e.g. *"Change the background color to light blue and text to black"* or *"Add a green Start button at x=24, y=380"*) and click **`⚡ Run Gemma-4 (AIEP)`**.
   - The closed loop runs on a background thread, executes the returned AIEP JSON via `pipe`, checks `InspectEnvelope.warnings` (with up to 2 automatic self-repair turns), and updates the canvas live with full Undo support.

## Cross-Platform Packaging (`Packager.toml`)

Install `cargo-packager` (`cargo install cargo-packager --locked`) and build installers from [Packager.toml](Packager.toml) (outputs go to `./dist`):

- **macOS Apple Silicon**: `cargo build --release --target aarch64-apple-darwin && cargo packager --release --target aarch64-apple-darwin -f app,dmg`
- **macOS Intel**: `cargo build --release --target x86_64-apple-darwin && cargo packager --release --target x86_64-apple-darwin -f app,dmg`
- **Windows (NSIS `.exe`)**: `cargo build --release --target x86_64-pc-windows-msvc && cargo packager --release --target x86_64-pc-windows-msvc -f nsis`
- **Linux (`.deb` & `.AppImage`)**: `cargo build --release --target x86_64-unknown-linux-gnu && cargo packager --release --target x86_64-unknown-linux-gnu -f deb,appimage`
