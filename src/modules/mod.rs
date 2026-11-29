pub mod calculator;
pub mod patience;
pub mod pro_engines;
pub mod sudoku;

use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

/// Live values emitted by the UI (switches, sliders, text inputs, dropdowns).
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

// --- 1. File Picker Module ---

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

// --- 2. Config Saver Module ---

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

// --- 3. File Read / Write Module ---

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

// --- 4. Clipboard Module ---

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

// --- 5. Open External Module ---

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

// --- 6. Desktop Notifications Module ---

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
                .unwrap_or_else(|| "egui Studio".to_owned());
            let body = bus
                .strings
                .get("notify.body")
                .cloned()
                .unwrap_or_else(|| "Task completed.".to_owned());

            #[cfg(target_os = "macos")]
            let res = {
                let script = format!(
                    "display notification {:?} with title {:?}",
                    body, title
                );
                Command::new("osascript").args(["-e", &script]).status()
            };
            #[cfg(target_os = "linux")]
            let res = Command::new("notify-send").args([&title, &body]).status();
            #[cfg(target_os = "windows")]
            let res: std::io::Result<std::process::ExitStatus> = Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "Use notify-rust in scaffolded Windows build",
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

// --- 7. Shell Runner Module (Non-Blocking Background Thread + Live Streaming) ---

enum ShellMsg {
    Line(String),
    Done(String),
}

pub struct ShellRunnerModule {
    rx: Option<std::sync::mpsc::Receiver<ShellMsg>>,
    buffer: String,
}

impl Default for ShellRunnerModule {
    fn default() -> Self {
        Self {
            rx: None,
            buffer: String::new(),
        }
    }
}

impl MiniModule for ShellRunnerModule {
    fn name(&self) -> &'static str {
        "Shell Runner"
    }

    fn update(&mut self, bus: &mut DataBus) {
        // Drain any streamed lines or completion status from the background thread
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

                let (tx, rx) = std::sync::mpsc::channel();
                self.rx = Some(rx);

                thread::spawn(move || {
                    use std::io::{BufRead, BufReader};
                    use std::process::Stdio;

                    let spawn = Command::new("sh")
                        .arg("-c")
                        .arg(&cmd)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn();

                    match spawn {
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
                            if let Some(h) = out_h {
                                let _ = h.join();
                            }
                            if let Some(h) = err_h {
                                let _ = h.join();
                            }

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

// --- 8. HTTP / API Client Module (Background Thread) ---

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

// --- 9. Timer / Ticker Module ---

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

            let interval = *bus
                .floats
                .entry("timer.interval".to_owned())
                .or_insert(1.0);
            self.since_tick += dt;
            if interval > 0.05 && self.since_tick >= interval {
                self.since_tick -= interval;
                bus.emit("timer.tick");
            }
        }
    }
}

// --- 10. Text Filter / Search Module ---

pub struct TextFilterModule {
    last_query: String,
    last_source: String,
}

impl Default for TextFilterModule {
    fn default() -> Self {
        Self {
            last_query: String::new(),
            last_source: String::new(),
        }
    }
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

// --- 11. Activity Logger Module ---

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
