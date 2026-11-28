# egui Studio — Quick-Start Guide: Building Your First App

`egui Studio` splits every Rust desktop app into three clean layers — just like a web page:

| Web Layer | egui Studio Layer | What It Does |
| --- | --- | --- |
| **HTML** | `src/ui_layout.rs` | Your visual layout, widgets, and `DataBus` bindings |
| **CSS** | `src/theme.rs` | Global `egui::Visuals` colors, rounding, borders, and custom TTF/OTF fonts |
| **JavaScript** | `src/modules/*.rs` | Plug-and-play `MiniModule`s that react to button clicks and live widget values |

---

## Step 1: Launch egui Studio

From the `ui_builder` folder, run:

```bash
cargo run
```

At the top of the window, you'll see three Studio modes plus global tools:
- **🧩 Design Mode** — Visual layout editor, live preview canvas, prefabs, modules, assets, and Build & Run console.
- **🖌 Global Theme** — Live color palette, rounding, border width, and custom TTF/OTF font loader.
- **🔍 Code Inspector** — Scans any Rust `src/` folder to tweak colors, spacing, rounding, and UI text with a diff preview.
- **Project name + 🚀 Export Project...** — Generates a complete standalone Cargo project from any mode.
- **✨ AI Assistant** — Generates custom `MiniModule`s (Ollama, OpenAI, or Gemini) and fixes compiler errors.

---

## Step 2: Enable Your MiniModules (The App's Logic)

Think of MiniModules as pre-built engines you turn on with a checkbox.

1. In **🧩 Design Mode**, click **🔌 Modules** in the toolbar (or switch the left panel to the **⚡ Modules** tab).
2. Check the modules your app needs. For a simple **Quick Notes & File Editor**, enable:
   - **File Picker** (`file.pick_file` → `file.selected_path`)
   - **File Read / Write** (`io.read`, `io.write`, `io.path`, `io.content`, `io.status`)
   - **Clipboard** (`clip.copy`, `clip.paste`, `clip.text`)
   - **Config Saver** (`config.save`, `config.load`)

> **Tip:** Enabled modules run **live inside the Design Mode preview**, so you can test file picking, reading/writing, timers, and shell commands before even exporting!

---

## Step 3: Build Your Layout Visually

1. In the left **🧩 Palette** tab, click widgets to add them.
   - **Root containers** (`+ Menu Bar`, `+ SidePanel`, `+ Window`) always go at the root level.
   - **Layout containers** (`+ Horizontal`, `+ Vertical`, `+ ScrollArea`, `+ Grid`, `+ Collapsing`) and **Widgets** (`+ Heading`, `+ Button`, `+ Switch`, `+ Text Input`, `+ Code Editor`, `+ Slider`, `+ ComboBox`, `+ Image`) are added **inside whichever container is currently selected** in the **Hierarchy** tree.
2. For our Quick Notes app:
   - Click **+ SidePanel** (Left) and select it in the Hierarchy.
   - Add **+ Heading** (set Text to `My Notes`).
   - Add **+ Text Input** (bind to `io.path`).
   - Add **+ Horizontal**, keep it selected, and add three **+ Button** widgets: `Pick...`, `Open`, and `Save`.
   - Click an empty root container or deselect the SidePanel, add **+ ScrollArea**, select it, and add **+ Code Editor** (bind to `io.content`).
3. Use **▲ / ▼** in the Hierarchy to reorder widgets, **✕** to delete, and **Cmd/Ctrl+Z** / **Cmd+Shift+Z** to Undo/Redo.

---

## Step 4: Wire Widgets to Modules Using `▾ Keys`

No manual glue code is needed — just bind each widget to a `DataBus` key:

1. Select the **`Pick...`** button in the Hierarchy.
2. In the right-hand **Inspector**, click **`▾ Keys`** next to **Event Key (bus.emit)** and choose `file.pick_file`.
3. Select the **`Open`** button → pick `io.read`.
4. Select the **`Save`** button → pick `io.write`.
5. Select the **File Path** `TextInput` → click **`▾ Keys`** next to **DataBus Key (String)** and pick `io.path`.
6. Select the **Code Editor** → pick `io.content`.

Now test it right in the center preview canvas: click **Pick...**, choose a text file, and click **Open** — its contents will load live into the editor!

---

## Step 5: Style Your App & Add Assets

1. **Global Theme**: Switch to **🖌 Global Theme** in the top bar.
   - Pick a preset (**Midnight**, **Warm Slate**, or **Clean Light**) or customize surface, accent, and border colors.
   - Adjust **Window Rounding**, **Widget Rounding**, and **Border Width**.
   - Optionally click **🔤 Load Font...** to load a custom `.ttf` or `.otf` font — it previews live immediately and embeds into your exported binary via `include_bytes!`.
2. **Images & Icons**: Back in **🧩 Design Mode**, open the **🖼 Assets** tab.
   - Click **+ Import Asset...** to add PNG, JPEG, WebP, SVG, TTF/OTF, or WAV/OGG/MP3 files.
   - Click **+ Add to Canvas** on any image to drop a live `Image` widget (exported with `egui::include_image!("../assets/...")` and auto-configured `egui_extras`).

---

## Step 6: Reuse Prefabs & Save Your Project

- **Save Project**: Click **💾 Save JSON** in Design Mode to save your layout, theme, enabled modules, and asset references (see `projects/code_editor.json` for a complete example you can load with **📂 Load JSON**).
- **Save Subtree as Prefab**: Right-click any `Window`, `Horizontal` row, or `SidePanel` in the Hierarchy → **📦 Save Subtree as Prefab...** to save it into `prefabs/` with optional `Cargo.toml` crate dependencies.

---

## Step 7: Export & Run Your Standalone Rust App

1. Type your app name in the top bar's **Project:** box (e.g., `quick_notes`).
2. Click **🚀 Export Project...** and pick an output folder.
   `egui Studio` generates a complete, warning-free Cargo project:
   ```text
   quick_notes/
   ├── Cargo.toml           # Only the crates your enabled modules & images need
   ├── assets/              # Copied images, fonts, and audio
   └── src/
       ├── main.rs          # Wires DataBus, theme, image loaders, and MiniModules
       ├── theme.rs         # apply_theme(ctx) + embedded custom font
       ├── ui_layout.rs     # DataBus-bound UI
       └── modules/         # mod.rs + only your enabled MiniModule files
   ```
3. Click **▶ Run App** in Design Mode to compile and launch your app while streaming live build logs in the collapsible **🖥 Build & Run Console**.

---

## Step 8: Extending with the AI Assistant & Custom Modules

Need a custom feature that isn't in the 16 built-in modules (e.g., CSV export, Markdown preview, or a custom API)?

1. Click **✨ AI Assistant** in the top bar.
2. Open **API Settings** and choose a preset (**Ollama Local**, **Gemini 2.5 Flash**, or **OpenAI GPT-4o**).
3. Describe what you want (e.g., *"Write a MiniModule that exports io.content as a timestamped backup file when backup.run is emitted"*).
4. Click **⚡ Generate Code**, review the Rust output, enter a module name, and click **💾 Save as MiniModule**.
   - It automatically saves to `modules_lib/`, registers its `DataBus` keys in the Inspector **`▾ Keys`** dropdown, and bundles into your next export.
5. If a build ever hits a compiler error in the **🖥 Build & Run Console**, click **✨ Fix Errors with AI** to send the exact compiler error straight to the assistant.

---

## Bonus: Editing Existing Rust Projects (Two-Way Round-Trip)

- Switch to **🔍 Code Inspector**, browse to any Rust `src/` folder, and click **🔍 Scan Code** to tweak hardcoded `Color32` values, spacing/rounding/font sizes, and UI text with a visual diff confirmation modal.
- Click **🧩 Open .rs in Design Mode** (or **📥 Import .rs (AST)** in Design Mode) to parse an existing `egui` Rust file via `syn` directly back into visual widgets!
