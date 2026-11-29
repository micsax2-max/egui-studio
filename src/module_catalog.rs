use crate::external_modules::ExternalModuleSpec;
use crate::modules::calculator::CalculatorModule;
use crate::modules::patience::PatienceModule;
use crate::modules::pro_engines::{
    CanvasEngineModule, DiscScannerModule, DownloaderModule, FfmpegToolsModule, ImageCacheModule,
    ListManagerModule, MediaProbeModule,
};
use crate::modules::sudoku::SudokuModule;
use crate::modules::{
    ActivityLoggerModule, ClipboardModule, ConfigSaverModule, DesktopNotifyModule, FileIoModule,
    FilePickerModule, HttpClientModule, MiniModule, OpenExternalModule, ShellRunnerModule,
    TextFilterModule, TimerTickerModule,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModuleCategory {
    FilesAndData,
    OsAndDesktop,
    NetworkAndShell,
    TimingAndUtilities,
    ProEngines,
}

impl ModuleCategory {
    pub const ALL: [Self; 5] = [
        Self::FilesAndData,
        Self::OsAndDesktop,
        Self::NetworkAndShell,
        Self::TimingAndUtilities,
        Self::ProEngines,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FilesAndData => "1. Files, Settings & Local Data",
            Self::OsAndDesktop => "2. OS & Desktop Integration",
            Self::NetworkAndShell => "3. Network & Shell Tasks",
            Self::TimingAndUtilities => "4. Timing & UI Utilities",
            Self::ProEngines => "5. Pro Engines (Media, FFmpeg, Disc & Cache)",
        }
    }
}

pub struct ModuleSpec {
    pub id: &'static str,
    pub category: ModuleCategory,
    pub init_expr: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub dependencies: &'static [(&'static str, &'static str)],
    pub event_keys: &'static [&'static str],
    pub bool_keys: &'static [&'static str],
    pub float_keys: &'static [&'static str],
    pub string_keys: &'static [&'static str],
    pub usize_keys: &'static [&'static str],
    pub source_code: &'static str,
}

pub const MODULE_CATALOG: &[ModuleSpec] = &[
    // --- 1. Files, Settings & Local Data ---
    ModuleSpec {
        id: "file_picker",
        category: ModuleCategory::FilesAndData,
        init_expr: "FilePickerModule",
        display_name: "File Picker",
        description: "Opens native folder/file dialogs and writes the chosen path to DataBus.",
        dependencies: &[("rfd", "\"0.15\"")],
        event_keys: &["file.pick_folder", "file.pick_file", "file.save_file"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["file.selected_path"],
        usize_keys: &[],
        source_code: FILE_PICKER_SRC,
    },
    ModuleSpec {
        id: "config_saver",
        category: ModuleCategory::FilesAndData,
        init_expr: "ConfigSaverModule",
        display_name: "Config Saver",
        description: "Saves and reloads all DataBus toggles, sliders, and strings to JSON.",
        dependencies: &[
            ("serde", "{ version = \"1\", features = [\"derive\"] }"),
            ("serde_json", "\"1\""),
        ],
        event_keys: &["config.save", "config.load"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["config.path", "config.status"],
        usize_keys: &[],
        source_code: CONFIG_SAVER_SRC,
    },
    ModuleSpec {
        id: "file_io",
        category: ModuleCategory::FilesAndData,
        init_expr: "FileIoModule",
        display_name: "File Read / Write",
        description: "Reads a text/JSON/markdown file into `io.content` and writes edits back to disk.",
        dependencies: &[],
        event_keys: &["io.read", "io.write"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["io.path", "io.content", "io.status"],
        usize_keys: &[],
        source_code: FILE_IO_SRC,
    },
    // --- 2. OS & Desktop Integration ---
    ModuleSpec {
        id: "clipboard",
        category: ModuleCategory::OsAndDesktop,
        init_expr: "ClipboardModule",
        display_name: "Clipboard",
        description: "Copies `clip.text` to the OS clipboard or pastes clipboard contents back.",
        dependencies: &[("arboard", "{ version = \"3\", default-features = false }")],
        event_keys: &["clip.copy", "clip.paste"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["clip.text", "clip.status"],
        usize_keys: &[],
        source_code: CLIPBOARD_SRC,
    },
    ModuleSpec {
        id: "open_external",
        category: ModuleCategory::OsAndDesktop,
        init_expr: "OpenExternalModule",
        display_name: "Open External",
        description: "Opens a URL in the default browser or reveals a path in Finder/Explorer.",
        dependencies: &[],
        event_keys: &["open.launch_url", "open.reveal_path"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["open.url", "open.path", "open.status"],
        usize_keys: &[],
        source_code: OPEN_EXTERNAL_SRC,
    },
    ModuleSpec {
        id: "desktop_notify",
        category: ModuleCategory::OsAndDesktop,
        init_expr: "DesktopNotifyModule",
        display_name: "Desktop Notifications",
        description: "Sends native OS popup notifications with `notify.title` and `notify.body`.",
        dependencies: &[],
        event_keys: &["notify.send"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["notify.title", "notify.body", "notify.status"],
        usize_keys: &[],
        source_code: DESKTOP_NOTIFY_SRC,
    },
    // --- 3. Network & Shell Tasks ---
    ModuleSpec {
        id: "shell_runner",
        category: ModuleCategory::NetworkAndShell,
        init_expr: "ShellRunnerModule::default()",
        display_name: "Shell Runner (Async Thread)",
        description: "Streams shell command stdout/stderr live on a background thread without freezing the UI.",
        dependencies: &[],
        event_keys: &["shell.run", "shell.clear"],
        bool_keys: &["shell.running"],
        float_keys: &[],
        string_keys: &["shell.command", "shell.output", "shell.status"],
        usize_keys: &[],
        source_code: SHELL_RUNNER_SRC,
    },
    ModuleSpec {
        id: "http_client",
        category: ModuleCategory::NetworkAndShell,
        init_expr: "HttpClientModule::default()",
        display_name: "HTTP / API Client",
        description: "Fetches `http.url` on a background thread without freezing the UI.",
        dependencies: &[],
        event_keys: &["http.fetch"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["http.url", "http.body", "http.status"],
        usize_keys: &[],
        source_code: HTTP_CLIENT_SRC,
    },
    // --- 4. Timing & UI Utilities ---
    ModuleSpec {
        id: "timer_ticker",
        category: ModuleCategory::TimingAndUtilities,
        init_expr: "TimerTickerModule::default()",
        display_name: "Timer / Ticker",
        description: "Stopwatch and periodic `timer.tick` interval trigger using `std::time::Instant`.",
        dependencies: &[],
        event_keys: &["timer.start", "timer.stop", "timer.reset"],
        bool_keys: &["timer.running"],
        float_keys: &["timer.seconds", "timer.interval"],
        string_keys: &["timer.display"],
        usize_keys: &[],
        source_code: TIMER_TICKER_SRC,
    },
    ModuleSpec {
        id: "text_filter",
        category: ModuleCategory::TimingAndUtilities,
        init_expr: "TextFilterModule::default()",
        display_name: "Text Filter / Search",
        description: "Live-filters lines in `filter.source` matching `filter.query` into `filter.output`.",
        dependencies: &[],
        event_keys: &["filter.run"],
        bool_keys: &[],
        float_keys: &["filter.count"],
        string_keys: &["filter.query", "filter.source", "filter.output"],
        usize_keys: &[],
        source_code: TEXT_FILTER_SRC,
    },
    ModuleSpec {
        id: "activity_logger",
        category: ModuleCategory::TimingAndUtilities,
        init_expr: "ActivityLoggerModule::default()",
        display_name: "Activity Logger",
        description: "Records timestamped DataBus events into `log.output` for live diagnostics.",
        dependencies: &[],
        event_keys: &["log.clear"],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["log.output"],
        usize_keys: &[],
        source_code: ACTIVITY_LOGGER_SRC,
    },
    // --- 5. Pro Engines (Reworked from rust_video_player, simple-video-editor, space_browser) ---
    ModuleSpec {
        id: "disc_scanner",
        category: ModuleCategory::ProEngines,
        init_expr: "DiscScannerModule",
        display_name: "Disc & Volume Scanner",
        description: "Detects mounted drives, DVD VIDEO_TS, Blu-ray BDMV & media titles (from rust_video_player/disc.rs).",
        dependencies: &[("walkdir", "\"2.5\"")],
        event_keys: &["disc.scan", "disc.inspect_path"],
        bool_keys: &[],
        float_keys: &["disc.title_count"],
        string_keys: &["disc.path", "disc.volumes", "disc.titles", "disc.status"],
        usize_keys: &[],
        source_code: DISC_SCANNER_SRC,
    },
    ModuleSpec {
        id: "media_probe",
        category: ModuleCategory::ProEngines,
        init_expr: "MediaProbeModule",
        display_name: "Media Probe (ffprobe)",
        description: "Probes resolution, FPS, codecs & duration via ffprobe (from rust_video_player/media_probe.rs).",
        dependencies: &[("serde_json", "\"1\"")],
        event_keys: &["probe.run"],
        bool_keys: &[],
        float_keys: &["probe.duration", "probe.width", "probe.height", "probe.fps"],
        string_keys: &[
            "probe.path",
            "probe.summary",
            "probe.video_codec",
            "probe.audio_codec",
            "probe.status",
        ],
        usize_keys: &[],
        source_code: MEDIA_PROBE_SRC,
    },
    ModuleSpec {
        id: "ffmpeg_tools",
        category: ModuleCategory::ProEngines,
        init_expr: "FfmpegToolsModule::default()",
        display_name: "FFmpeg Tools",
        description: "Background thumbnail extraction & lossless clip trimming (from simple-video-editor/ffmpeg.rs).",
        dependencies: &[],
        event_keys: &["ffmpeg.detect", "ffmpeg.extract_thumb", "ffmpeg.trim_clip"],
        bool_keys: &[],
        float_keys: &["ffmpeg.timestamp", "ffmpeg.start_sec", "ffmpeg.end_sec"],
        string_keys: &["ffmpeg.input", "ffmpeg.output", "ffmpeg.status"],
        usize_keys: &[],
        source_code: FFMPEG_TOOLS_SRC,
    },
    ModuleSpec {
        id: "image_cache",
        category: ModuleCategory::ProEngines,
        init_expr: "ImageCacheModule",
        display_name: "Image Cache Manager",
        description: "Disk media cache stats, LRU pruning & clearing (from space_browser/image_cache.rs).",
        dependencies: &[],
        event_keys: &["cache.stats", "cache.prune", "cache.clear"],
        bool_keys: &[],
        float_keys: &["cache.max_files", "cache.max_mb", "cache.file_count"],
        string_keys: &["cache.dir", "cache.status"],
        usize_keys: &[],
        source_code: IMAGE_CACHE_SRC,
    },
    ModuleSpec {
        id: "downloader",
        category: ModuleCategory::ProEngines,
        init_expr: "DownloaderModule::default()",
        display_name: "Background Downloader",
        description: "Downloads URLs to ~/Downloads with filename inference & de-duplication (from space_browser/downloader.rs).",
        dependencies: &[],
        event_keys: &["dl.start"],
        bool_keys: &[],
        float_keys: &["dl.progress"],
        string_keys: &["dl.url", "dl.dir", "dl.saved_path", "dl.status"],
        usize_keys: &[],
        source_code: DOWNLOADER_SRC,
    },
    ModuleSpec {
        id: "list_manager",
        category: ModuleCategory::ProEngines,
        init_expr: "ListManagerModule",
        display_name: "Dynamic List Manager",
        description: "Add, remove, sort & clear dynamic rows for ListView widgets (tasks, playlists, inboxes).",
        dependencies: &[],
        event_keys: &["list.add", "list.remove_selected", "list.sort", "list.clear", "list.item_clicked"],
        bool_keys: &[],
        float_keys: &["list.count"],
        string_keys: &["list.items", "list.new_item", "list.selected", "list.status"],
        usize_keys: &[],
        source_code: LIST_MANAGER_SRC,
    },
    ModuleSpec {
        id: "canvas_engine",
        category: ModuleCategory::ProEngines,
        init_expr: "CanvasEngineModule::default()",
        display_name: "Canvas / Painter Engine",
        description: "Drives interactive 2D Canvas widgets with vector commands (rect, circle, line, text) and click plotting.",
        dependencies: &[],
        event_keys: &["canvas.demo_scene", "canvas.add_rect", "canvas.add_circle", "canvas.clicked", "canvas.clear"],
        bool_keys: &[],
        float_keys: &["canvas.mouse_x", "canvas.mouse_y"],
        string_keys: &["canvas.commands", "canvas.status"],
        usize_keys: &[],
        source_code: CANVAS_ENGINE_SRC,
    },
    ModuleSpec {
        id: "calculator_engine",
        category: ModuleCategory::TimingAndUtilities,
        init_expr: "CalculatorModule::default()",
        display_name: "Calculator Engine",
        description: "Full desktop calculator logic (chained ops, decimals, percent, sign, backspace & history).",
        dependencies: &[],
        event_keys: &[
            "calc.0", "calc.1", "calc.2", "calc.3", "calc.4", "calc.5", "calc.6", "calc.7",
            "calc.8", "calc.9", "calc.dot", "calc.add", "calc.sub", "calc.mul", "calc.div",
            "calc.eq", "calc.clear", "calc.back", "calc.sign", "calc.pct", "calc.clear_history",
        ],
        bool_keys: &[],
        float_keys: &[],
        string_keys: &["calc.display", "calc.expr", "calc.history"],
        usize_keys: &[],
        source_code: include_str!("modules/calculator.rs"),
    },
    ModuleSpec {
        id: "sudoku_engine",
        category: ModuleCategory::ProEngines,
        init_expr: "SudokuModule::default()",
        display_name: "Sudoku Engine",
        description: "Playable 9x9 Sudoku with 3 built-in puzzles, conflict detection, hints & board canvas.",
        dependencies: &[],
        event_keys: &[
            "sudoku.clicked", "sudoku.set_1", "sudoku.set_2", "sudoku.set_3", "sudoku.set_4",
            "sudoku.set_5", "sudoku.set_6", "sudoku.set_7", "sudoku.set_8", "sudoku.set_9",
            "sudoku.erase", "sudoku.hint", "sudoku.check", "sudoku.new",
        ],
        bool_keys: &[],
        float_keys: &["canvas.mouse_x", "canvas.mouse_y"],
        string_keys: &["sudoku.commands", "sudoku.status"],
        usize_keys: &[],
        source_code: include_str!("modules/sudoku.rs"),
    },
    ModuleSpec {
        id: "patience_engine",
        category: ModuleCategory::ProEngines,
        init_expr: "PatienceModule::default()",
        display_name: "Patience Solitaire Engine",
        description: "Classic Microsoft Klondike Patience card game rendered on a green-felt Canvas.",
        dependencies: &[],
        event_keys: &["patience.clicked", "patience.auto", "patience.new_deal"],
        bool_keys: &[],
        float_keys: &["canvas.mouse_x", "canvas.mouse_y"],
        string_keys: &["patience.commands", "patience.status", "patience.score"],
        usize_keys: &[],
        source_code: include_str!("modules/patience.rs"),
    },
];

pub fn find_module_spec(id: &str) -> Option<&'static ModuleSpec> {
    MODULE_CATALOG.iter().find(|m| m.id == id)
}

pub fn create_live_module(id: &str) -> Option<Box<dyn MiniModule>> {
    match id {
        "file_picker" => Some(Box::new(FilePickerModule)),
        "config_saver" => Some(Box::new(ConfigSaverModule)),
        "file_io" => Some(Box::new(FileIoModule)),
        "clipboard" => Some(Box::new(ClipboardModule)),
        "open_external" => Some(Box::new(OpenExternalModule)),
        "desktop_notify" => Some(Box::new(DesktopNotifyModule)),
        "shell_runner" => Some(Box::new(ShellRunnerModule::default())),
        "http_client" => Some(Box::new(HttpClientModule::default())),
        "timer_ticker" => Some(Box::new(TimerTickerModule::default())),
        "text_filter" => Some(Box::new(TextFilterModule::default())),
        "activity_logger" => Some(Box::new(ActivityLoggerModule::default())),
        "disc_scanner" => Some(Box::new(DiscScannerModule)),
        "media_probe" => Some(Box::new(MediaProbeModule)),
        "ffmpeg_tools" => Some(Box::new(FfmpegToolsModule::default())),
        "image_cache" => Some(Box::new(ImageCacheModule)),
        "downloader" => Some(Box::new(DownloaderModule::default())),
        "list_manager" => Some(Box::new(ListManagerModule)),
        "canvas_engine" => Some(Box::new(CanvasEngineModule::default())),
        "calculator_engine" => Some(Box::new(CalculatorModule::default())),
        "sudoku_engine" => Some(Box::new(SudokuModule::default())),
        "patience_engine" => Some(Box::new(PatienceModule::default())),
        _ => None,
    }
}

pub struct SuggestedKeys {
    pub events: Vec<String>,
    pub bools: Vec<String>,
    pub floats: Vec<String>,
    pub strings: Vec<String>,
    pub usizes: Vec<String>,
}

pub fn collect_suggested_keys(
    enabled_ids: &[String],
    externals: &[ExternalModuleSpec],
) -> SuggestedKeys {
    let mut out = SuggestedKeys {
        events: Vec::new(),
        bools: Vec::new(),
        floats: Vec::new(),
        strings: Vec::new(),
        usizes: Vec::new(),
    };

    for id in enabled_ids {
        if let Some(spec) = find_module_spec(id) {
            out.events.extend(spec.event_keys.iter().map(|s| (*s).to_owned()));
            out.bools.extend(spec.bool_keys.iter().map(|s| (*s).to_owned()));
            out.floats.extend(spec.float_keys.iter().map(|s| (*s).to_owned()));
            out.strings.extend(spec.string_keys.iter().map(|s| (*s).to_owned()));
            out.usizes.extend(spec.usize_keys.iter().map(|s| (*s).to_owned()));
        } else if let Some(ext) = externals.iter().find(|e| &e.id == id) {
            out.events.extend(ext.event_keys.iter().cloned());
            out.bools.extend(ext.bool_keys.iter().cloned());
            out.floats.extend(ext.float_keys.iter().cloned());
            out.strings.extend(ext.string_keys.iter().cloned());
            out.usizes.extend(ext.usize_keys.iter().cloned());
        }
    }

    out
}

pub fn generate_modules_mod_rs(
    enabled_ids: &[String],
    externals: &[ExternalModuleSpec],
) -> String {
    let mut out = String::new();
    for id in enabled_ids {
        if find_module_spec(id).is_some() || externals.iter().any(|e| &e.id == id) {
            out.push_str(&format!("pub mod {};\n", id));
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }

    out.push_str(
        r#"use std::collections::HashMap;

/// Live values emitted by the UI (switches, sliders, text inputs, dropdowns).
#[allow(dead_code)]
#[derive(Default)]
pub struct DataBus {
    pub bools: HashMap<String, bool>,
    pub floats: HashMap<String, f32>,
    pub strings: HashMap<String, String>,
    pub usizes: HashMap<String, usize>,
    pub events: Vec<String>,
}

impl DataBus {
    pub fn emit(&mut self, event: &str) {
        self.events.push(event.to_owned());
    }

    pub fn triggered(&self, event: &str) -> bool {
        self.events.iter().any(|e| e == event)
    }
}

/// Every plug-and-play mini-module implements this trait.
pub trait MiniModule {
    #[allow(dead_code)]
    fn name(&self) -> &'static str;
    fn update(&mut self, bus: &mut DataBus);
}
"#,
    );
    out
}

const FILE_PICKER_SRC: &str = r#"use super::{DataBus, MiniModule};

pub struct FilePickerModule;

impl MiniModule for FilePickerModule {
    fn name(&self) -> &'static str {
        "File Picker"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("file.pick_folder") {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                bus.strings.insert(
                    "file.selected_path".to_owned(),
                    folder.display().to_string(),
                );
                bus.emit("file.path_changed");
            }
        }
        if bus.triggered("file.pick_file") {
            if let Some(file) = rfd::FileDialog::new().pick_file() {
                bus.strings
                    .insert("file.selected_path".to_owned(), file.display().to_string());
                bus.emit("file.path_changed");
            }
        }
        if bus.triggered("file.save_file") {
            if let Some(file) = rfd::FileDialog::new().save_file() {
                bus.strings
                    .insert("file.selected_path".to_owned(), file.display().to_string());
                bus.emit("file.path_changed");
            }
        }
    }
}
"#;

const CONFIG_SAVER_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::collections::HashMap;
use std::fs;

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct SavedConfigData {
    bools: HashMap<String, bool>,
    floats: HashMap<String, f32>,
    strings: HashMap<String, String>,
    usizes: HashMap<String, usize>,
}

pub struct ConfigSaverModule;

impl MiniModule for ConfigSaverModule {
    fn name(&self) -> &'static str {
        "Config Saver"
    }

    fn update(&mut self, bus: &mut DataBus) {
        let path = bus
            .strings
            .get("config.path")
            .filter(|s| !s.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| "app_config.json".to_owned());

        if bus.triggered("config.save") {
            let snapshot = SavedConfigData {
                bools: bus.bools.clone(),
                floats: bus.floats.clone(),
                strings: bus.strings.clone(),
                usizes: bus.usizes.clone(),
            };
            match serde_json::to_string_pretty(&snapshot)
                .map_err(|e| e.to_string())
                .and_then(|json| fs::write(&path, json).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    bus.strings
                        .insert("config.status".to_owned(), format!("Saved to {}", path));
                }
                Err(e) => {
                    bus.strings
                        .insert("config.status".to_owned(), format!("Save error: {}", e));
                }
            }
        }

        if bus.triggered("config.load") {
            match fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|raw| {
                    serde_json::from_str::<SavedConfigData>(&raw).map_err(|e| e.to_string())
                }) {
                Ok(data) => {
                    bus.bools.extend(data.bools);
                    bus.floats.extend(data.floats);
                    bus.strings.extend(data.strings);
                    bus.usizes.extend(data.usizes);
                    bus.strings
                        .insert("config.status".to_owned(), format!("Loaded {}", path));
                }
                Err(e) => {
                    bus.strings
                        .insert("config.status".to_owned(), format!("Load error: {}", e));
                }
            }
        }
    }
}
"#;

const FILE_IO_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::fs;

pub struct FileIoModule;

impl MiniModule for FileIoModule {
    fn name(&self) -> &'static str {
        "File Read / Write"
    }

    fn update(&mut self, bus: &mut DataBus) {
        let path = bus
            .strings
            .get("io.path")
            .or_else(|| bus.strings.get("file.selected_path"))
            .cloned()
            .unwrap_or_default();

        if bus.triggered("io.read") {
            if path.trim().is_empty() {
                bus.strings
                    .insert("io.status".to_owned(), "No io.path set.".to_owned());
            } else {
                match fs::read_to_string(&path) {
                    Ok(content) => {
                        let bytes = content.len();
                        bus.strings.insert("io.content".to_owned(), content);
                        bus.strings.insert(
                            "io.status".to_owned(),
                            format!("Read {} bytes from {}", bytes, path),
                        );
                    }
                    Err(e) => {
                        bus.strings
                            .insert("io.status".to_owned(), format!("Read error: {}", e));
                    }
                }
            }
        }

        if bus.triggered("io.write") {
            if path.trim().is_empty() {
                bus.strings
                    .insert("io.status".to_owned(), "No io.path set.".to_owned());
            } else {
                let content = bus.strings.get("io.content").cloned().unwrap_or_default();
                match fs::write(&path, &content) {
                    Ok(_) => {
                        bus.strings.insert(
                            "io.status".to_owned(),
                            format!("Wrote {} bytes to {}", content.len(), path),
                        );
                    }
                    Err(e) => {
                        bus.strings
                            .insert("io.status".to_owned(), format!("Write error: {}", e));
                    }
                }
            }
        }
    }
}
"#;

const CLIPBOARD_SRC: &str = r#"use super::{DataBus, MiniModule};

pub struct ClipboardModule;

impl MiniModule for ClipboardModule {
    fn name(&self) -> &'static str {
        "Clipboard"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("clip.copy") {
            let text = bus.strings.get("clip.text").cloned().unwrap_or_default();
            match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text)) {
                Ok(_) => {
                    bus.strings
                        .insert("clip.status".to_owned(), "Copied to clipboard.".to_owned());
                }
                Err(e) => {
                    bus.strings
                        .insert("clip.status".to_owned(), format!("Clipboard error: {}", e));
                }
            }
        }

        if bus.triggered("clip.paste") {
            match arboard::Clipboard::new().and_then(|mut cb| cb.get_text()) {
                Ok(text) => {
                    bus.strings.insert("clip.text".to_owned(), text);
                    bus.strings
                        .insert("clip.status".to_owned(), "Pasted from clipboard.".to_owned());
                }
                Err(e) => {
                    bus.strings
                        .insert("clip.status".to_owned(), format!("Clipboard error: {}", e));
                }
            }
        }
    }
}
"#;

const OPEN_EXTERNAL_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::process::Command;

pub struct OpenExternalModule;

impl OpenExternalModule {
    fn open_target(target: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        let status = Command::new("open").arg(target).status();
        #[cfg(target_os = "linux")]
        let status = Command::new("xdg-open").arg(target).status();
        #[cfg(target_os = "windows")]
        let status = Command::new("cmd").args(["/C", "start", "", target]).status();

        match status {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("Exited with {}", s)),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl MiniModule for OpenExternalModule {
    fn name(&self) -> &'static str {
        "Open External"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("open.launch_url") {
            let url = bus.strings.get("open.url").cloned().unwrap_or_default();
            if !url.trim().is_empty() {
                match Self::open_target(url.trim()) {
                    Ok(_) => {
                        bus.strings
                            .insert("open.status".to_owned(), format!("Opened {}", url));
                    }
                    Err(e) => {
                        bus.strings
                            .insert("open.status".to_owned(), format!("Open error: {}", e));
                    }
                }
            }
        }

        if bus.triggered("open.reveal_path") {
            let path = bus
                .strings
                .get("open.path")
                .or_else(|| bus.strings.get("file.selected_path"))
                .cloned()
                .unwrap_or_default();
            if !path.trim().is_empty() {
                match Self::open_target(path.trim()) {
                    Ok(_) => {
                        bus.strings
                            .insert("open.status".to_owned(), format!("Revealed {}", path));
                    }
                    Err(e) => {
                        bus.strings
                            .insert("open.status".to_owned(), format!("Open error: {}", e));
                    }
                }
            }
        }
    }
}
"#;

const DESKTOP_NOTIFY_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::process::Command;

pub struct DesktopNotifyModule;

impl MiniModule for DesktopNotifyModule {
    fn name(&self) -> &'static str {
        "Desktop Notifications"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("notify.send") {
            let title = bus
                .strings
                .get("notify.title")
                .filter(|s| !s.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| "App Notification".to_owned());
            let body = bus
                .strings
                .get("notify.body")
                .cloned()
                .unwrap_or_else(|| "Task completed.".to_owned());

            #[cfg(target_os = "macos")]
            let res = {
                let script = format!("display notification {:?} with title {:?}", body, title);
                Command::new("osascript").args(["-e", &script]).status()
            };
            #[cfg(target_os = "linux")]
            let res = Command::new("notify-send").args([&title, &body]).status();
            #[cfg(target_os = "windows")]
            let res: std::io::Result<std::process::ExitStatus> = Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Add notify-rust for Windows notifications",
            ));

            match res {
                Ok(s) if s.success() => {
                    bus.strings
                        .insert("notify.status".to_owned(), "Notification sent.".to_owned());
                }
                Ok(s) => {
                    bus.strings
                        .insert("notify.status".to_owned(), format!("Notify exited: {}", s));
                }
                Err(e) => {
                    bus.strings
                        .insert("notify.status".to_owned(), format!("Notify error: {}", e));
                }
            }
        }
    }
}
"#;

const SHELL_RUNNER_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

enum ShellMsg {
    Line(String),
    Done(String),
}

#[derive(Default)]
pub struct ShellRunnerModule {
    rx: Option<Receiver<ShellMsg>>,
    buffer: String,
}

impl MiniModule for ShellRunnerModule {
    fn name(&self) -> &'static str {
        "Shell Runner"
    }

    fn update(&mut self, bus: &mut DataBus) {
        let mut finished = false;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    ShellMsg::Line(line) => {
                        if !self.buffer.is_empty() {
                            self.buffer.push('\n');
                        }
                        self.buffer.push_str(&line);
                        bus.strings
                            .insert("shell.output".to_owned(), self.buffer.clone());
                    }
                    ShellMsg::Done(status) => {
                        bus.strings.insert("shell.status".to_owned(), status);
                        bus.bools.insert("shell.running".to_owned(), false);
                        bus.emit("shell.done");
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.rx = None;
        }

        if bus.triggered("shell.clear") {
            self.buffer.clear();
            bus.strings.insert("shell.output".to_owned(), String::new());
            bus.strings
                .insert("shell.status".to_owned(), "Cleared.".to_owned());
        }

        if bus.triggered("shell.run") && self.rx.is_none() {
            let cmd = bus
                .strings
                .get("shell.command")
                .cloned()
                .unwrap_or_default();

            if !cmd.trim().is_empty() {
                self.buffer.clear();
                bus.strings.insert("shell.output".to_owned(), String::new());
                bus.strings
                    .insert("shell.status".to_owned(), "Running...".to_owned());
                bus.bools.insert("shell.running".to_owned(), true);

                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);

                thread::spawn(move || {
                    match Command::new("sh")
                        .arg("-c")
                        .arg(&cmd)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                    {
                        Ok(mut child) => {
                            let stdout = child.stdout.take();
                            let stderr = child.stderr.take();
                            let tx_out = tx.clone();
                            let out_h = stdout.map(|out| {
                                thread::spawn(move || {
                                    for line in BufReader::new(out).lines().map_while(Result::ok) {
                                        let _ = tx_out.send(ShellMsg::Line(line));
                                    }
                                })
                            });
                            let tx_err = tx.clone();
                            let err_h = stderr.map(|err| {
                                thread::spawn(move || {
                                    for line in BufReader::new(err).lines().map_while(Result::ok) {
                                        let _ = tx_err.send(ShellMsg::Line(line));
                                    }
                                })
                            });
                            let status = child.wait();
                            if let Some(h) = out_h { let _ = h.join(); }
                            if let Some(h) = err_h { let _ = h.join(); }
                            let msg = match status {
                                Ok(s) => format!("Exit: {}", s),
                                Err(e) => format!("Wait error: {}", e),
                            };
                            let _ = tx.send(ShellMsg::Done(msg));
                        }
                        Err(e) => {
                            let _ = tx.send(ShellMsg::Line(format!("Error: {}", e)));
                            let _ = tx.send(ShellMsg::Done("Failed to spawn".to_owned()));
                        }
                    }
                });
            }
        }
    }
}
"#;

const HTTP_CLIENT_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

pub struct HttpClientModule {
    pending: Arc<Mutex<Option<(String, String)>>>,
}

impl Default for HttpClientModule {
    fn default() -> Self {
        Self {
            pending: Arc::new(Mutex::new(None)),
        }
    }
}

impl MiniModule for HttpClientModule {
    fn name(&self) -> &'static str {
        "HTTP / API Client"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if let Ok(mut guard) = self.pending.lock() {
            if let Some((status, body)) = guard.take() {
                bus.strings.insert("http.status".to_owned(), status);
                bus.strings.insert("http.body".to_owned(), body);
                bus.emit("http.done");
            }
        }

        if bus.triggered("http.fetch") {
            let url = bus.strings.get("http.url").cloned().unwrap_or_default();
            if !url.trim().is_empty() {
                bus.strings
                    .insert("http.status".to_owned(), "Fetching...".to_owned());
                let pending = Arc::clone(&self.pending);
                thread::spawn(move || {
                    let result = match Command::new("curl")
                        .args(["-sS", "-L", "--max-time", "10", url.trim()])
                        .output()
                    {
                        Ok(o) if o.status.success() => (
                            "200 OK".to_owned(),
                            String::from_utf8_lossy(&o.stdout).to_string(),
                        ),
                        Ok(o) => (
                            format!("Error ({})", o.status),
                            String::from_utf8_lossy(&o.stderr).to_string(),
                        ),
                        Err(e) => ("Spawn Error".to_owned(), e.to_string()),
                    };
                    if let Ok(mut guard) = pending.lock() {
                        *guard = Some(result);
                    }
                });
            }
        }
    }
}
"#;

const TIMER_TICKER_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::time::Instant;

pub struct TimerTickerModule {
    running: bool,
    last_frame: Instant,
    since_tick: f32,
}

impl Default for TimerTickerModule {
    fn default() -> Self {
        Self {
            running: false,
            last_frame: Instant::now(),
            since_tick: 0.0,
        }
    }
}

impl MiniModule for TimerTickerModule {
    fn name(&self) -> &'static str {
        "Timer / Ticker"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("timer.start") {
            self.running = true;
            self.last_frame = Instant::now();
            bus.bools.insert("timer.running".to_owned(), true);
        }
        if bus.triggered("timer.stop") {
            self.running = false;
            bus.bools.insert("timer.running".to_owned(), false);
        }
        if bus.triggered("timer.reset") {
            self.since_tick = 0.0;
            bus.floats.insert("timer.seconds".to_owned(), 0.0);
            bus.strings
                .insert("timer.display".to_owned(), "0.0 s".to_owned());
        }

        if let Some(&flag) = bus.bools.get("timer.running") {
            if flag != self.running {
                self.running = flag;
                self.last_frame = Instant::now();
            }
        }

        if self.running {
            let now = Instant::now();
            let dt = (now - self.last_frame).as_secs_f32();
            self.last_frame = now;

            let secs = bus.floats.entry("timer.seconds".to_owned()).or_insert(0.0);
            *secs += dt;
            let current = *secs;
            bus.strings
                .insert("timer.display".to_owned(), format!("{:.1} s", current));

            let interval = *bus.floats.entry("timer.interval".to_owned()).or_insert(1.0);
            self.since_tick += dt;
            if interval > 0.05 && self.since_tick >= interval {
                self.since_tick -= interval;
                bus.emit("timer.tick");
            }
        }
    }
}
"#;

const TEXT_FILTER_SRC: &str = r#"use super::{DataBus, MiniModule};

#[derive(Default)]
pub struct TextFilterModule {
    last_query: String,
    last_source: String,
}

impl MiniModule for TextFilterModule {
    fn name(&self) -> &'static str {
        "Text Filter / Search"
    }

    fn update(&mut self, bus: &mut DataBus) {
        let query = bus.strings.get("filter.query").cloned().unwrap_or_default();
        let source = bus
            .strings
            .get("filter.source")
            .cloned()
            .unwrap_or_default();

        if bus.triggered("filter.run") || query != self.last_query || source != self.last_source {
            self.last_query = query.clone();
            self.last_source = source.clone();

            let q = query.to_lowercase();
            let matched: Vec<&str> = source
                .lines()
                .filter(|line| q.is_empty() || line.to_lowercase().contains(&q))
                .collect();
            bus.floats
                .insert("filter.count".to_owned(), matched.len() as f32);
            bus.strings
                .insert("filter.output".to_owned(), matched.join("\n"));
        }
    }
}
"#;

const ACTIVITY_LOGGER_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::time::Instant;

pub struct ActivityLoggerModule {
    started_at: Instant,
    lines: Vec<String>,
}

impl Default for ActivityLoggerModule {
    fn default() -> Self {
        Self {
            started_at: Instant::now(),
            lines: Vec::new(),
        }
    }
}

impl MiniModule for ActivityLoggerModule {
    fn name(&self) -> &'static str {
        "Activity Logger"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("log.clear") {
            self.lines.clear();
            bus.strings.insert("log.output".to_owned(), String::new());
            return;
        }

        let mut added = false;
        let elapsed = self.started_at.elapsed().as_secs_f32();
        for ev in &bus.events {
            if ev != "timer.tick" {
                self.lines.push(format!("[{:>6.1}s] {}", elapsed, ev));
                added = true;
            }
        }
        if added {
            if self.lines.len() > 200 {
                let drain = self.lines.len() - 200;
                self.lines.drain(0..drain);
            }
            bus.strings
                .insert("log.output".to_owned(), self.lines.join("\n"));
        }
    }
}
"#;

const DISC_SCANNER_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct DiscScannerModule;

impl DiscScannerModule {
    fn scan_mounted_drives() -> Vec<(String, PathBuf, bool, bool, usize)> {
        let mut results = Vec::new();
        #[cfg(target_os = "macos")]
        if let Ok(entries) = std::fs::read_dir("/Volumes") {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name == "Macintosh HD" || name == "Recovery" { continue; }
                if path.is_dir() { results.push(Self::inspect_dir(&path, &name)); }
            }
        }
        #[cfg(target_os = "linux")]
        for base in &["/media", "/mnt", "/run/media"] {
            if let Ok(entries) = std::fs::read_dir(base) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        let name = entry.file_name().to_string_lossy().to_string();
                        results.push(Self::inspect_dir(&path, &name));
                    }
                }
            }
        }
        #[cfg(target_os = "windows")]
        for drive in b'D'..=b'Z' {
            let path = PathBuf::from(format!("{}:\\", drive as char));
            if path.exists() { results.push(Self::inspect_dir(&path, &format!("Drive {}", drive as char))); }
        }
        results
    }

    fn inspect_dir(root: &Path, name: &str) -> (String, PathBuf, bool, bool, usize) {
        let is_dvd = root.join("VIDEO_TS").exists();
        let is_bluray = root.join("BDMV").exists();
        let titles = Self::list_titles(root, is_dvd, is_bluray);
        (name.to_owned(), root.to_path_buf(), is_dvd, is_bluray, titles.len())
    }

    fn list_titles(root: &Path, is_dvd: bool, is_bluray: bool) -> Vec<String> {
        let mut out = Vec::new();
        if is_dvd {
            let dir = if root.join("VIDEO_TS").exists() { root.join("VIDEO_TS") } else { root.to_path_buf() };
            let mut groups: BTreeMap<u32, u64> = BTreeMap::new();
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_uppercase();
                    if fname.starts_with("VTS_") && fname.ends_with(".VOB") && !fname.ends_with("_0.VOB") {
                        if let Some(num) = fname.get(4..6).and_then(|s| s.parse::<u32>().ok()) {
                            *groups.entry(num).or_insert(0) += entry.metadata().map(|m| m.len()).unwrap_or(0);
                        }
                    }
                }
            }
            for (t, bytes) in groups {
                out.push(format!("DVD Title {:02} ({:.1} MB)", t, bytes as f64 / 1_048_576.0));
            }
        } else if is_bluray {
            if let Ok(entries) = std::fs::read_dir(root.join("BDMV").join("STREAM")) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.to_lowercase().ends_with(".m2ts") {
                        let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        if sz > 5 * 1024 * 1024 {
                            out.push(format!("Blu-ray {} ({:.1} MB)", fname, sz as f64 / 1_048_576.0));
                        }
                    }
                }
            }
        }
        if out.is_empty() {
            const EXTS: &[&str] = &["mp4", "mkv", "mov", "avi", "webm", "m4v", "ts", "vob"];
            for entry in WalkDir::new(root).max_depth(2).into_iter().flatten() {
                if entry.file_type().is_file() {
                    if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                        if EXTS.iter().any(|&e| e.eq_ignore_ascii_case(ext)) {
                            out.push(entry.path().display().to_string());
                        }
                    }
                }
            }
        }
        out
    }
}

impl MiniModule for DiscScannerModule {
    fn name(&self) -> &'static str { "Disc & Volume Scanner" }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("disc.scan") {
            let vols = Self::scan_mounted_drives();
            let lines: Vec<String> = vols.iter().map(|(n, p, d, b, c)| {
                let kind = if *d { "DVD" } else if *b { "Blu-ray" } else { "Volume" };
                format!("[{}] {} ({}) - {} title(s)", kind, n, p.display(), c)
            }).collect();
            bus.floats.insert("disc.title_count".to_owned(), vols.iter().map(|v| v.4).sum::<usize>() as f32);
            bus.strings.insert("disc.volumes".to_owned(), lines.join("\n"));
            bus.strings.insert("disc.status".to_owned(), format!("Found {} mounted volume(s).", vols.len()));
        }
        if bus.triggered("disc.inspect_path") {
            let raw = bus.strings.get("disc.path").or_else(|| bus.strings.get("file.selected_path")).cloned().unwrap_or_default();
            let path = Path::new(raw.trim());
            if path.is_dir() {
                let titles = Self::list_titles(path, path.join("VIDEO_TS").exists(), path.join("BDMV").exists());
                bus.floats.insert("disc.title_count".to_owned(), titles.len() as f32);
                bus.strings.insert("disc.titles".to_owned(), titles.join("\n"));
                bus.strings.insert("disc.status".to_owned(), format!("Inspected {}: {} title(s).", path.display(), titles.len()));
            }
        }
    }
}
"#;

const MEDIA_PROBE_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::path::PathBuf;
use std::process::Command;

pub struct MediaProbeModule;

fn find_ffprobe() -> PathBuf {
    for p in ["/opt/homebrew/bin/ffprobe", "/usr/local/bin/ffprobe", "/usr/bin/ffprobe"] {
        let pb = PathBuf::from(p);
        if pb.is_file() { return pb; }
    }
    PathBuf::from("ffprobe")
}

impl MiniModule for MediaProbeModule {
    fn name(&self) -> &'static str { "Media Probe (ffprobe)" }

    fn update(&mut self, bus: &mut DataBus) {
        if !bus.triggered("probe.run") { return; }
        let path_str = bus.strings.get("probe.path").or_else(|| bus.strings.get("file.selected_path")).cloned().unwrap_or_default();
        if path_str.trim().is_empty() { return; }

        let output = Command::new(find_ffprobe())
            .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
            .arg(path_str.trim())
            .output();

        if let Ok(out) = output {
            if out.status.success() {
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&String::from_utf8_lossy(&out.stdout)) {
                    let duration = parsed.pointer("/format/duration").and_then(|v| v.as_str()).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                    let fmt = parsed.pointer("/format/format_long_name").and_then(|v| v.as_str()).unwrap_or("Unknown");
                    let (mut w, mut h, mut fps) = (0.0f32, 0.0f32, 0.0f32);
                    let (mut vc, mut ac) = ("None".to_owned(), "None".to_owned());
                    if let Some(streams) = parsed.get("streams").and_then(|v| v.as_array()) {
                        for st in streams {
                            let kind = st.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
                            let cname = st.get("codec_name").and_then(|v| v.as_str()).unwrap_or("unknown").to_uppercase();
                            if kind == "video" && vc == "None" {
                                vc = cname;
                                w = st.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                h = st.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                if let Some((n, d)) = st.get("r_frame_rate").and_then(|v| v.as_str()).and_then(|s| s.split_once('/')) {
                                    if let (Ok(nf), Ok(df)) = (n.parse::<f32>(), d.parse::<f32>()) {
                                        if df > 0.0 { fps = nf / df; }
                                    }
                                }
                            } else if kind == "audio" && ac == "None" {
                                ac = cname;
                            }
                        }
                    }
                    bus.floats.insert("probe.duration".to_owned(), duration);
                    bus.floats.insert("probe.width".to_owned(), w);
                    bus.floats.insert("probe.height".to_owned(), h);
                    bus.floats.insert("probe.fps".to_owned(), fps);
                    bus.strings.insert("probe.video_codec".to_owned(), vc.clone());
                    bus.strings.insert("probe.audio_codec".to_owned(), ac.clone());
                    bus.strings.insert("probe.summary".to_owned(), format!("{} | {}x{} @ {:.2}fps | {} / {} | {:.1}s", fmt, w as u32, h as u32, fps, vc, ac, duration));
                    bus.strings.insert("probe.status".to_owned(), "Probe complete.".to_owned());
                }
            }
        }
    }
}
"#;

const FFMPEG_TOOLS_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

pub struct FfmpegToolsModule {
    pending: Arc<Mutex<Option<String>>>,
}

impl Default for FfmpegToolsModule {
    fn default() -> Self { Self { pending: Arc::new(Mutex::new(None)) } }
}

fn find_ffmpeg() -> PathBuf {
    for p in ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"] {
        let pb = PathBuf::from(p);
        if pb.is_file() { return pb; }
    }
    PathBuf::from("ffmpeg")
}

impl MiniModule for FfmpegToolsModule {
    fn name(&self) -> &'static str { "FFmpeg Tools" }

    fn update(&mut self, bus: &mut DataBus) {
        if let Ok(mut g) = self.pending.lock() {
            if let Some(status) = g.take() {
                bus.strings.insert("ffmpeg.status".to_owned(), status);
                bus.emit("ffmpeg.done");
            }
        }
        if bus.triggered("ffmpeg.detect") {
            let ff = find_ffmpeg();
            let ok = Command::new(&ff).arg("-version").output().is_ok();
            bus.strings.insert("ffmpeg.status".to_owned(), if ok { format!("Found {}", ff.display()) } else { "ffmpeg not found".to_owned() });
        }
        let input = bus.strings.get("ffmpeg.input").or_else(|| bus.strings.get("file.selected_path")).cloned().unwrap_or_default();
        let output = bus.strings.get("ffmpeg.output").cloned().unwrap_or_default();
        if bus.triggered("ffmpeg.extract_thumb") && !input.trim().is_empty() {
            let ts = *bus.floats.get("ffmpeg.timestamp").unwrap_or(&1.0);
            let out = if output.trim().is_empty() { format!("{}.thumb.png", input.trim()) } else { output.trim().to_owned() };
            bus.strings.insert("ffmpeg.status".to_owned(), "Extracting thumbnail...".to_owned());
            let pending = Arc::clone(&self.pending);
            let in_path = input.trim().to_owned();
            thread::spawn(move || {
                let res = Command::new(find_ffmpeg()).args(["-y", "-ss", &format!("{:.2}", ts), "-i", &in_path, "-vframes", "1", &out]).output();
                let msg = match res { Ok(o) if o.status.success() => format!("Saved {}", out), Ok(o) => format!("Failed ({})", o.status), Err(e) => e.to_string() };
                if let Ok(mut g) = pending.lock() { *g = Some(msg); }
            });
        }
        if bus.triggered("ffmpeg.trim_clip") && !input.trim().is_empty() {
            let start = *bus.floats.get("ffmpeg.start_sec").unwrap_or(&0.0);
            let end = *bus.floats.get("ffmpeg.end_sec").unwrap_or(&10.0);
            let out = if output.trim().is_empty() { format!("{}.trimmed.mp4", input.trim()) } else { output.trim().to_owned() };
            bus.strings.insert("ffmpeg.status".to_owned(), "Trimming clip...".to_owned());
            let pending = Arc::clone(&self.pending);
            thread::spawn(move || {
                let res = Command::new(find_ffmpeg()).args(["-y", "-ss", &format!("{:.2}", start), "-to", &format!("{:.2}", end.max(start + 0.1)), "-i", input.trim(), "-c", "copy", &out]).output();
                let msg = match res { Ok(o) if o.status.success() => format!("Saved {}", out), Ok(o) => format!("Failed ({})", o.status), Err(e) => e.to_string() };
                if let Ok(mut g) = pending.lock() { *g = Some(msg); }
            });
        }
    }
}
"#;

const IMAGE_CACHE_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct ImageCacheModule;

impl ImageCacheModule {
    fn prune_dir(dir: &Path, max_files: usize, max_bytes: u64) -> (usize, usize, u64) {
        let Ok(entries) = std::fs::read_dir(dir) else { return (0, 0, 0); };
        let mut items: Vec<(PathBuf, u64, SystemTime)> = entries.flatten().filter_map(|e| {
            let p = e.path();
            if !p.is_file() { return None; }
            let m = e.metadata().ok();
            Some((p, m.as_ref().map(|x| x.len()).unwrap_or(0), m.and_then(|x| x.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH)))
        }).collect();
        items.sort_by_key(|(_, _, t)| *t);
        let mut bytes: u64 = items.iter().map(|(_, s, _)| *s).sum();
        let mut count = items.len();
        let mut removed = 0;
        for (p, s, _) in &items {
            if count <= max_files && bytes <= max_bytes { break; }
            if std::fs::remove_file(p).is_ok() { count -= 1; bytes -= *s; removed += 1; }
        }
        (removed, count, bytes)
    }
}

impl MiniModule for ImageCacheModule {
    fn name(&self) -> &'static str { "Image Cache Manager" }

    fn update(&mut self, bus: &mut DataBus) {
        let dir = bus.strings.get("cache.dir").filter(|s| !s.trim().is_empty()).map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("app_image_cache"));
        if bus.triggered("cache.stats") {
            let _ = std::fs::create_dir_all(&dir);
            let (_, count, bytes) = Self::prune_dir(&dir, usize::MAX, u64::MAX);
            bus.floats.insert("cache.file_count".to_owned(), count as f32);
            bus.strings.insert("cache.status".to_owned(), format!("{}: {} file(s), {:.2} MB", dir.display(), count, bytes as f64 / 1_048_576.0));
        }
        if bus.triggered("cache.prune") {
            let max_f = *bus.floats.entry("cache.max_files".to_owned()).or_insert(72.0) as usize;
            let max_mb = *bus.floats.entry("cache.max_mb".to_owned()).or_insert(48.0);
            let (rem, left, bytes) = Self::prune_dir(&dir, max_f, (max_mb * 1_048_576.0) as u64);
            bus.floats.insert("cache.file_count".to_owned(), left as f32);
            bus.strings.insert("cache.status".to_owned(), format!("Pruned {}; {} left ({:.2} MB).", rem, left, bytes as f64 / 1_048_576.0));
        }
        if bus.triggered("cache.clear") {
            let (rem, _, _) = Self::prune_dir(&dir, 0, 0);
            bus.floats.insert("cache.file_count".to_owned(), 0.0);
            bus.strings.insert("cache.status".to_owned(), format!("Cleared {} file(s).", rem));
        }
    }
}
"#;

const DOWNLOADER_SRC: &str = r#"use super::{DataBus, MiniModule};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

pub struct DownloaderModule {
    pending: Arc<Mutex<Option<(String, String, f32)>>>,
}

impl Default for DownloaderModule {
    fn default() -> Self { Self { pending: Arc::new(Mutex::new(None)) } }
}

impl MiniModule for DownloaderModule {
    fn name(&self) -> &'static str { "Background Downloader" }

    fn update(&mut self, bus: &mut DataBus) {
        if let Ok(mut g) = self.pending.lock() {
            if let Some((status, path, prog)) = g.take() {
                bus.strings.insert("dl.status".to_owned(), status);
                if !path.is_empty() { bus.strings.insert("dl.saved_path".to_owned(), path); }
                bus.floats.insert("dl.progress".to_owned(), prog);
                bus.emit("dl.done");
            }
        }
        if bus.triggered("dl.start") {
            let url = bus.strings.get("dl.url").cloned().unwrap_or_default();
            if url.trim().is_empty() { return; }
            let dir = bus.strings.get("dl.dir").filter(|s| !s.trim().is_empty()).map(PathBuf::from)
                .unwrap_or_else(|| std::env::var("HOME").map(|h| PathBuf::from(h).join("Downloads")).unwrap_or_else(|_| std::env::temp_dir()));
            let _ = std::fs::create_dir_all(&dir);
            let fname = url.split('?').next().unwrap_or("download.bin").rsplit('/').next().unwrap_or("download.bin");
            let dest = dir.join(if fname.is_empty() { "download.bin" } else { fname });
            bus.floats.insert("dl.progress".to_owned(), 0.1);
            bus.strings.insert("dl.status".to_owned(), format!("Downloading to {}...", dest.display()));
            let pending = Arc::clone(&self.pending);
            let url_owned = url.trim().to_owned();
            thread::spawn(move || {
                let res = Command::new("curl").args(["-sS", "-L", "-o"]).arg(&dest).arg(&url_owned).output();
                let outcome = match res {
                    Ok(o) if o.status.success() => (format!("Saved {}", dest.display()), dest.display().to_string(), 1.0),
                    Ok(o) => (format!("Failed ({})", o.status), String::new(), 0.0),
                    Err(e) => (e.to_string(), String::new(), 0.0),
                };
                if let Ok(mut g) = pending.lock() { *g = Some(outcome); }
            });
        }
    }
}
"#;

const LIST_MANAGER_SRC: &str = r#"use super::{DataBus, MiniModule};

pub struct ListManagerModule;

impl MiniModule for ListManagerModule {
    fn name(&self) -> &'static str { "Dynamic List Manager" }

    fn update(&mut self, bus: &mut DataBus) {
        let mut items: Vec<String> = bus
            .strings
            .get("list.items")
            .map(|s| s.lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect())
            .unwrap_or_default();
        let mut changed = false;

        if bus.triggered("list.add") {
            let new_item = bus.strings.get("list.new_item").map(|s| s.trim().to_owned()).unwrap_or_default();
            if !new_item.is_empty() {
                items.push(new_item.clone());
                bus.strings.insert("list.new_item".to_owned(), String::new());
                bus.strings.insert("list.status".to_owned(), format!("Added '{}'.", new_item));
                changed = true;
            }
        }
        if bus.triggered("list.remove_selected") {
            let sel = bus.strings.get("list.selected").cloned().unwrap_or_default();
            if let Some(pos) = items.iter().position(|x| x == &sel) {
                let removed = items.remove(pos);
                bus.strings.insert("list.selected".to_owned(), String::new());
                bus.strings.insert("list.status".to_owned(), format!("Removed '{}'.", removed));
                changed = true;
            }
        }
        if bus.triggered("list.sort") {
            items.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
            bus.strings.insert("list.status".to_owned(), "Sorted A-Z.".to_owned());
            changed = true;
        }
        if bus.triggered("list.clear") {
            items.clear();
            bus.strings.insert("list.selected".to_owned(), String::new());
            bus.strings.insert("list.status".to_owned(), "Cleared list.".to_owned());
            changed = true;
        }
        if changed {
            bus.floats.insert("list.count".to_owned(), items.len() as f32);
            bus.strings.insert("list.items".to_owned(), items.join("\n"));
        }
    }
}
"#;

const CANVAS_ENGINE_SRC: &str = r#"use super::{DataBus, MiniModule};

#[derive(Default)]
pub struct CanvasEngineModule {
    shape_counter: usize,
}

impl MiniModule for CanvasEngineModule {
    fn name(&self) -> &'static str { "Canvas / Painter Engine" }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("canvas.clear") {
            self.shape_counter = 0;
            bus.strings.insert("canvas.commands".to_owned(), String::new());
            bus.strings.insert("canvas.status".to_owned(), "Cleared canvas.".to_owned());
        }
        if bus.triggered("canvas.demo_scene") {
            let scene = [
                "rect 24 24 140 80 66 135 245",
                "circle 240 85 38 0 212 170",
                "line 24 130 340 130 245 158 11",
                "rect 40 155 60 55 99 102 241",
                "rect 120 140 60 70 16 185 129",
                "rect 200 120 60 90 236 72 153",
                "text 30 16 egui Studio Painter Canvas",
            ].join("\n");
            bus.strings.insert("canvas.commands".to_owned(), scene);
            bus.strings.insert("canvas.status".to_owned(), "Loaded demo vector scene.".to_owned());
        }
        if bus.triggered("canvas.add_rect") {
            self.shape_counter += 1;
            let x = 24.0 + ((self.shape_counter * 37) % 240) as f32;
            let y = 24.0 + ((self.shape_counter * 29) % 140) as f32;
            let cmd = format!("rect {:.0} {:.0} 70 46 88 166 255", x, y);
            let entry = bus.strings.entry("canvas.commands".to_owned()).or_default();
            if !entry.is_empty() { entry.push('\n'); }
            entry.push_str(&cmd);
            bus.strings.insert("canvas.status".to_owned(), format!("Added {}", cmd));
        }
        if bus.triggered("canvas.add_circle") {
            self.shape_counter += 1;
            let x = 48.0 + ((self.shape_counter * 43) % 240) as f32;
            let y = 48.0 + ((self.shape_counter * 31) % 140) as f32;
            let cmd = format!("circle {:.0} {:.0} 24 245 158 11", x, y);
            let entry = bus.strings.entry("canvas.commands".to_owned()).or_default();
            if !entry.is_empty() { entry.push('\n'); }
            entry.push_str(&cmd);
            bus.strings.insert("canvas.status".to_owned(), format!("Added {}", cmd));
        }
        if bus.triggered("canvas.clicked") {
            let mx = *bus.floats.get("canvas.mouse_x").unwrap_or(&40.0);
            let my = *bus.floats.get("canvas.mouse_y").unwrap_or(&40.0);
            let cmd = format!("circle {:.0} {:.0} 14 56 189 248", mx, my);
            let entry = bus.strings.entry("canvas.commands".to_owned()).or_default();
            if !entry.is_empty() { entry.push('\n'); }
            entry.push_str(&cmd);
            bus.strings.insert("canvas.status".to_owned(), format!("Clicked at ({:.0}, {:.0})", mx, my));
        }
    }
}
"#;
