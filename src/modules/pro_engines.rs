use super::{DataBus, MiniModule};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::SystemTime;
use walkdir::WalkDir;

// ============================================================================
// 1. Disc Scanner Module (reworked from rust_video_player/src/disc.rs)
// ============================================================================

pub struct DiscScannerModule;

impl DiscScannerModule {
    fn scan_mounted_drives() -> Vec<(String, PathBuf, bool, bool, usize)> {
        let mut results = Vec::new();

        #[cfg(target_os = "macos")]
        if let Ok(entries) = std::fs::read_dir("/Volumes") {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name == "Macintosh HD" || name == "Recovery" {
                    continue;
                }
                if path.is_dir() {
                    results.push(Self::inspect_dir(&path, &name));
                }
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
            if path.exists() {
                let name = format!("Drive {}", drive as char);
                results.push(Self::inspect_dir(&path, &name));
            }
        }

        results
    }

    fn inspect_dir(root: &Path, name: &str) -> (String, PathBuf, bool, bool, usize) {
        let video_ts = root.join("VIDEO_TS");
        let bdmv = root.join("BDMV");
        let is_dvd = video_ts.exists()
            || root
                .file_name()
                .map(|s| s.to_string_lossy().eq_ignore_ascii_case("VIDEO_TS"))
                .unwrap_or(false);
        let is_bluray = bdmv.exists();

        let titles = Self::list_titles(root, is_dvd, is_bluray);
        (name.to_owned(), root.to_path_buf(), is_dvd, is_bluray, titles.len())
    }

    fn list_titles(root: &Path, is_dvd: bool, is_bluray: bool) -> Vec<String> {
        let mut out = Vec::new();
        if is_dvd {
            let dir = if root.join("VIDEO_TS").exists() {
                root.join("VIDEO_TS")
            } else {
                root.to_path_buf()
            };
            let mut groups: BTreeMap<u32, u64> = BTreeMap::new();
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_uppercase();
                    if fname.starts_with("VTS_") && fname.ends_with(".VOB") && !fname.ends_with("_0.VOB") {
                        if let Some(num) = fname.get(4..6).and_then(|s| s.parse::<u32>().ok()) {
                            let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                            *groups.entry(num).or_insert(0) += sz;
                        }
                    }
                }
            }
            for (t, bytes) in groups {
                out.push(format!("DVD Title {:02} ({:.1} MB)", t, bytes as f64 / 1_048_576.0));
            }
        } else if is_bluray {
            let stream = root.join("BDMV").join("STREAM");
            if let Ok(entries) = std::fs::read_dir(&stream) {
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
    fn name(&self) -> &'static str {
        "Disc & Volume Scanner"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("disc.scan") {
            let vols = Self::scan_mounted_drives();
            let lines: Vec<String> = vols
                .iter()
                .map(|(name, path, dvd, bd, count)| {
                    let kind = if *dvd {
                        "DVD"
                    } else if *bd {
                        "Blu-ray"
                    } else {
                        "Volume"
                    };
                    format!("[{}] {} ({}) - {} title(s)", kind, name, path.display(), count)
                })
                .collect();
            let total_titles: usize = vols.iter().map(|v| v.4).sum();
            bus.floats
                .insert("disc.title_count".to_owned(), total_titles as f32);
            bus.strings.insert("disc.volumes".to_owned(), lines.join("\n"));
            bus.strings.insert(
                "disc.status".to_owned(),
                format!("Found {} mounted volume(s).", vols.len()),
            );
        }

        if bus.triggered("disc.inspect_path") {
            let raw = bus
                .strings
                .get("disc.path")
                .or_else(|| bus.strings.get("file.selected_path"))
                .cloned()
                .unwrap_or_default();
            let path = Path::new(raw.trim());
            if !path.is_dir() {
                bus.strings
                    .insert("disc.status".to_owned(), "Select a valid disc/media folder.".to_owned());
                return;
            }
            let is_dvd = path.join("VIDEO_TS").exists();
            let is_bd = path.join("BDMV").exists();
            let titles = Self::list_titles(path, is_dvd, is_bd);
            bus.floats
                .insert("disc.title_count".to_owned(), titles.len() as f32);
            bus.strings.insert("disc.titles".to_owned(), titles.join("\n"));
            bus.strings.insert(
                "disc.status".to_owned(),
                format!("Inspected {}: {} title(s).", path.display(), titles.len()),
            );
        }
    }
}

// ============================================================================
// 2. Media Probe Module (reworked from rust_video_player/src/media_probe.rs)
// ============================================================================

pub struct MediaProbeModule;

fn find_bin(name: &str) -> PathBuf {
    for fallback in [
        format!("/opt/homebrew/bin/{}", name),
        format!("/usr/local/bin/{}", name),
        format!("/usr/bin/{}", name),
    ] {
        let p = PathBuf::from(fallback);
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from(name)
}

impl MiniModule for MediaProbeModule {
    fn name(&self) -> &'static str {
        "Media Probe (ffprobe)"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if !bus.triggered("probe.run") {
            return;
        }
        let path_str = bus
            .strings
            .get("probe.path")
            .or_else(|| bus.strings.get("file.selected_path"))
            .cloned()
            .unwrap_or_default();
        if path_str.trim().is_empty() {
            bus.strings
                .insert("probe.status".to_owned(), "No probe.path set.".to_owned());
            return;
        }

        let ffprobe = find_bin("ffprobe");
        let output = Command::new(&ffprobe)
            .args([
                "-v",
                "quiet",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
            ])
            .arg(path_str.trim())
            .output();

        match output {
            Ok(out) if out.status.success() => {
                let raw = String::from_utf8_lossy(&out.stdout);
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                    let duration = parsed
                        .pointer("/format/duration")
                        .and_then(|v| v.as_str())
                        .and_then(|s| s.parse::<f32>().ok())
                        .unwrap_or(0.0);
                    let format_name = parsed
                        .pointer("/format/format_long_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown")
                        .to_owned();

                    let mut width = 0.0f32;
                    let mut height = 0.0f32;
                    let mut fps = 0.0f32;
                    let mut vcodec = "None".to_owned();
                    let mut acodec = "None".to_owned();

                    if let Some(streams) = parsed.get("streams").and_then(|v| v.as_array()) {
                        for st in streams {
                            let kind = st.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
                            let cname = st
                                .get("codec_name")
                                .and_then(|v| v.as_str())
                                .unwrap_or("unknown")
                                .to_uppercase();
                            if kind == "video" && vcodec == "None" {
                                vcodec = cname;
                                width = st.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                height = st.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                                if let Some(rate) = st.get("r_frame_rate").and_then(|v| v.as_str()) {
                                    if let Some((n, d)) = rate.split_once('/') {
                                        if let (Ok(nf), Ok(df)) = (n.parse::<f32>(), d.parse::<f32>()) {
                                            if df > 0.0 {
                                                fps = nf / df;
                                            }
                                        }
                                    }
                                }
                            } else if kind == "audio" && acodec == "None" {
                                acodec = cname;
                            }
                        }
                    }

                    bus.floats.insert("probe.duration".to_owned(), duration);
                    bus.floats.insert("probe.width".to_owned(), width);
                    bus.floats.insert("probe.height".to_owned(), height);
                    bus.floats.insert("probe.fps".to_owned(), fps);
                    bus.strings.insert("probe.video_codec".to_owned(), vcodec.clone());
                    bus.strings.insert("probe.audio_codec".to_owned(), acodec.clone());
                    bus.strings.insert(
                        "probe.summary".to_owned(),
                        format!(
                            "{} | {}x{} @ {:.2}fps | Video: {} | Audio: {} | {:.1}s",
                            format_name, width as u32, height as u32, fps, vcodec, acodec, duration
                        ),
                    );
                    bus.strings
                        .insert("probe.status".to_owned(), "Probe complete.".to_owned());
                } else {
                    bus.strings
                        .insert("probe.status".to_owned(), "Invalid ffprobe JSON.".to_owned());
                }
            }
            Ok(out) => {
                bus.strings.insert(
                    "probe.status".to_owned(),
                    format!("ffprobe failed: {}", out.status),
                );
            }
            Err(e) => {
                bus.strings
                    .insert("probe.status".to_owned(), format!("ffprobe error: {}", e));
            }
        }
    }
}

// ============================================================================
// 3. FFmpeg Tools Module (reworked from simple-video-editor/src/ffmpeg.rs)
// ============================================================================

pub struct FfmpegToolsModule {
    pending: Arc<Mutex<Option<String>>>,
}

impl Default for FfmpegToolsModule {
    fn default() -> Self {
        Self {
            pending: Arc::new(Mutex::new(None)),
        }
    }
}

impl MiniModule for FfmpegToolsModule {
    fn name(&self) -> &'static str {
        "FFmpeg Tools"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if let Ok(mut guard) = self.pending.lock() {
            if let Some(status) = guard.take() {
                bus.strings.insert("ffmpeg.status".to_owned(), status);
                bus.emit("ffmpeg.done");
            }
        }

        if bus.triggered("ffmpeg.detect") {
            let ffmpeg = find_bin("ffmpeg");
            let ok = Command::new(&ffmpeg).arg("-version").output().is_ok();
            bus.strings.insert(
                "ffmpeg.status".to_owned(),
                if ok {
                    format!("Detected ffmpeg at {}", ffmpeg.display())
                } else {
                    "ffmpeg not found in PATH or /opt/homebrew/bin".to_owned()
                },
            );
        }

        let input = bus
            .strings
            .get("ffmpeg.input")
            .or_else(|| bus.strings.get("file.selected_path"))
            .cloned()
            .unwrap_or_default();
        let output = bus
            .strings
            .get("ffmpeg.output")
            .cloned()
            .unwrap_or_default();

        if bus.triggered("ffmpeg.extract_thumb") && !input.trim().is_empty() {
            let ts = *bus.floats.get("ffmpeg.timestamp").unwrap_or(&1.0);
            let out_path = if output.trim().is_empty() {
                format!("{}.thumb.png", input.trim())
            } else {
                output.trim().to_owned()
            };
            bus.strings
                .insert("ffmpeg.status".to_owned(), "Extracting thumbnail...".to_owned());
            let pending = Arc::clone(&self.pending);
            let ffmpeg = find_bin("ffmpeg");
            let in_path = input.trim().to_owned();
            thread::spawn(move || {
                let res = Command::new(ffmpeg)
                    .args(["-y", "-ss", &format!("{:.2}", ts), "-i", &in_path, "-vframes", "1", &out_path])
                    .output();
                let msg = match res {
                    Ok(o) if o.status.success() => format!("Saved thumbnail to {}", out_path),
                    Ok(o) => format!("ffmpeg failed ({})", o.status),
                    Err(e) => format!("ffmpeg error: {}", e),
                };
                if let Ok(mut g) = pending.lock() {
                    *g = Some(msg);
                }
            });
        }

        if bus.triggered("ffmpeg.trim_clip") && !input.trim().is_empty() {
            let start = *bus.floats.get("ffmpeg.start_sec").unwrap_or(&0.0);
            let end = *bus.floats.get("ffmpeg.end_sec").unwrap_or(&10.0);
            let out_path = if output.trim().is_empty() {
                format!("{}.trimmed.mp4", input.trim())
            } else {
                output.trim().to_owned()
            };
            bus.strings
                .insert("ffmpeg.status".to_owned(), "Trimming clip...".to_owned());
            let pending = Arc::clone(&self.pending);
            let ffmpeg = find_bin("ffmpeg");
            thread::spawn(move || {
                let res = Command::new(ffmpeg)
                    .args([
                        "-y",
                        "-ss",
                        &format!("{:.2}", start),
                        "-to",
                        &format!("{:.2}", end.max(start + 0.1)),
                        "-i",
                        input.trim(),
                        "-c",
                        "copy",
                        &out_path,
                    ])
                    .output();
                let msg = match res {
                    Ok(o) if o.status.success() => format!("Exported trimmed clip to {}", out_path),
                    Ok(o) => format!("Trim failed ({})", o.status),
                    Err(e) => format!("ffmpeg error: {}", e),
                };
                if let Ok(mut g) = pending.lock() {
                    *g = Some(msg);
                }
            });
        }
    }
}

// ============================================================================
// 4. Image Cache Module (reworked from space_browser/src/image_cache.rs)
// ============================================================================

pub struct ImageCacheModule;

impl ImageCacheModule {
    fn default_cache_dir() -> PathBuf {
        std::env::temp_dir().join("egui_studio_image_cache")
    }

    fn prune_dir(dir: &Path, max_files: usize, max_bytes: u64) -> (usize, usize, u64) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return (0, 0, 0);
        };
        let mut items: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let meta = entry.metadata().ok();
                let sz = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified = meta
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                items.push((path, sz, modified));
            }
        }
        // Evict oldest first
        items.sort_by_key(|(_, _, t)| *t);
        let mut total_bytes: u64 = items.iter().map(|(_, sz, _)| *sz).sum();
        let mut total_files = items.len();
        let mut removed = 0usize;

        for (path, sz, _) in &items {
            if total_files <= max_files && total_bytes <= max_bytes {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                total_files = total_files.saturating_sub(1);
                total_bytes = total_bytes.saturating_sub(*sz);
                removed += 1;
            }
        }
        (removed, total_files, total_bytes)
    }
}

impl MiniModule for ImageCacheModule {
    fn name(&self) -> &'static str {
        "Image Cache Manager"
    }

    fn update(&mut self, bus: &mut DataBus) {
        let dir = bus
            .strings
            .get("cache.dir")
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(Self::default_cache_dir);

        if bus.triggered("cache.stats") {
            let _ = std::fs::create_dir_all(&dir);
            let mut count = 0usize;
            let mut bytes = 0u64;
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    if entry.path().is_file() {
                        count += 1;
                        bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                    }
                }
            }
            bus.floats.insert("cache.file_count".to_owned(), count as f32);
            bus.strings.insert(
                "cache.status".to_owned(),
                format!(
                    "{}: {} file(s), {:.2} MB",
                    dir.display(),
                    count,
                    bytes as f64 / 1_048_576.0
                ),
            );
        }

        if bus.triggered("cache.prune") {
            let max_files = *bus.floats.entry("cache.max_files".to_owned()).or_insert(72.0) as usize;
            let max_mb = *bus.floats.entry("cache.max_mb".to_owned()).or_insert(48.0);
            let (removed, remaining, bytes) =
                Self::prune_dir(&dir, max_files, (max_mb * 1_048_576.0) as u64);
            bus.floats
                .insert("cache.file_count".to_owned(), remaining as f32);
            bus.strings.insert(
                "cache.status".to_owned(),
                format!(
                    "Pruned {} file(s); {} remaining ({:.2} MB).",
                    removed,
                    remaining,
                    bytes as f64 / 1_048_576.0
                ),
            );
        }

        if bus.triggered("cache.clear") {
            let (removed, _, _) = Self::prune_dir(&dir, 0, 0);
            bus.floats.insert("cache.file_count".to_owned(), 0.0);
            bus.strings.insert(
                "cache.status".to_owned(),
                format!("Cleared {} cached file(s).", removed),
            );
        }
    }
}

// ============================================================================
// 5. Downloader Module (reworked from space_browser/src/downloader.rs)
// ============================================================================

pub struct DownloaderModule {
    pending: Arc<Mutex<Option<(String, String, f32)>>>,
}

impl Default for DownloaderModule {
    fn default() -> Self {
        Self {
            pending: Arc::new(Mutex::new(None)),
        }
    }
}

impl DownloaderModule {
    fn default_downloads_dir() -> PathBuf {
        if let Ok(home) = std::env::var("HOME") {
            let dl = PathBuf::from(&home).join("Downloads");
            if dl.exists() || std::fs::create_dir_all(&dl).is_ok() {
                return dl;
            }
        }
        std::env::temp_dir()
    }

    fn infer_filename(raw_url: &str) -> String {
        let base = raw_url
            .split('#')
            .next()
            .unwrap_or(raw_url)
            .split('?')
            .next()
            .unwrap_or(raw_url)
            .trim_end_matches('/');
        let candidate = base.rsplit('/').next().unwrap_or("download.bin");
        let sanitized: String = candidate
            .chars()
            .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
            .collect();
        if sanitized.trim().is_empty() {
            "download.file".to_owned()
        } else {
            sanitized
        }
    }

    fn unique_dest(folder: &Path, filename: &str) -> PathBuf {
        let direct = folder.join(filename);
        if !direct.exists() {
            return direct;
        }
        let p = Path::new(filename);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("download");
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        for n in 1..1000 {
            let candidate = if ext.is_empty() {
                folder.join(format!("{} ({})", stem, n))
            } else {
                folder.join(format!("{} ({}).{}", stem, n, ext))
            };
            if !candidate.exists() {
                return candidate;
            }
        }
        direct
    }
}

impl MiniModule for DownloaderModule {
    fn name(&self) -> &'static str {
        "Background Downloader"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if let Ok(mut guard) = self.pending.lock() {
            if let Some((status, saved_path, prog)) = guard.take() {
                bus.strings.insert("dl.status".to_owned(), status);
                if !saved_path.is_empty() {
                    bus.strings.insert("dl.saved_path".to_owned(), saved_path);
                }
                bus.floats.insert("dl.progress".to_owned(), prog);
                bus.emit("dl.done");
            }
        }

        if bus.triggered("dl.start") {
            let url = bus.strings.get("dl.url").cloned().unwrap_or_default();
            if url.trim().is_empty() {
                bus.strings
                    .insert("dl.status".to_owned(), "Enter a dl.url first.".to_owned());
                return;
            }
            let folder = bus
                .strings
                .get("dl.dir")
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(Self::default_downloads_dir);
            let _ = std::fs::create_dir_all(&folder);
            let dest = Self::unique_dest(&folder, &Self::infer_filename(url.trim()));

            bus.floats.insert("dl.progress".to_owned(), 0.1);
            bus.strings.insert(
                "dl.status".to_owned(),
                format!("Downloading to {}...", dest.display()),
            );

            let pending = Arc::clone(&self.pending);
            let url_owned = url.trim().to_owned();
            thread::spawn(move || {
                let res = Command::new("curl")
                    .args(["-sS", "-L", "-o"])
                    .arg(&dest)
                    .arg(&url_owned)
                    .output();
                let outcome = match res {
                    Ok(o) if o.status.success() => (
                        format!("Saved {}", dest.display()),
                        dest.display().to_string(),
                        1.0,
                    ),
                    Ok(o) => (
                        format!(
                            "Download failed ({}): {}",
                            o.status,
                            String::from_utf8_lossy(&o.stderr).trim()
                        ),
                        String::new(),
                        0.0,
                    ),
                    Err(e) => (format!("curl error: {}", e), String::new(), 0.0),
                };
                if let Ok(mut g) = pending.lock() {
                    *g = Some(outcome);
                }
            });
        }
    }
}

#[allow(dead_code)]
fn _keep_hashmap_import(_: &HashMap<String, String>) {}

// ============================================================================
// 6. Dynamic List Manager Module (for ListView / tasks / playlists / inboxes)
// ============================================================================

pub struct ListManagerModule;

impl MiniModule for ListManagerModule {
    fn name(&self) -> &'static str {
        "Dynamic List Manager"
    }

    fn update(&mut self, bus: &mut DataBus) {
        let mut items: Vec<String> = bus
            .strings
            .get("list.items")
            .map(|s| {
                s.lines()
                    .map(|l| l.trim().to_owned())
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let mut changed = false;

        if bus.triggered("list.add") {
            let new_item = bus
                .strings
                .get("list.new_item")
                .map(|s| s.trim().to_owned())
                .unwrap_or_default();
            if !new_item.is_empty() {
                items.push(new_item.clone());
                bus.strings.insert("list.new_item".to_owned(), String::new());
                bus.strings
                    .insert("list.status".to_owned(), format!("Added '{}'.", new_item));
                changed = true;
            }
        }

        if bus.triggered("list.remove_selected") {
            let sel = bus
                .strings
                .get("list.selected")
                .cloned()
                .unwrap_or_default();
            if let Some(pos) = items.iter().position(|x| x == &sel) {
                let removed = items.remove(pos);
                bus.strings.insert("list.selected".to_owned(), String::new());
                bus.strings
                    .insert("list.status".to_owned(), format!("Removed '{}'.", removed));
                changed = true;
            }
        }

        if bus.triggered("list.sort") {
            items.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
            bus.strings
                .insert("list.status".to_owned(), "Sorted items A-Z.".to_owned());
            changed = true;
        }

        if bus.triggered("list.clear") {
            items.clear();
            bus.strings.insert("list.selected".to_owned(), String::new());
            bus.strings
                .insert("list.status".to_owned(), "Cleared list.".to_owned());
            changed = true;
        }

        if changed {
            bus.floats
                .insert("list.count".to_owned(), items.len() as f32);
            bus.strings
                .insert("list.items".to_owned(), items.join("\n"));
        }
    }
}

// ============================================================================
// 7. Interactive Canvas / Painter Engine Module
// ============================================================================

pub struct CanvasEngineModule {
    shape_counter: usize,
}

impl Default for CanvasEngineModule {
    fn default() -> Self {
        Self { shape_counter: 0 }
    }
}

impl MiniModule for CanvasEngineModule {
    fn name(&self) -> &'static str {
        "Canvas / Painter Engine"
    }

    fn update(&mut self, bus: &mut DataBus) {
        if bus.triggered("canvas.clear") {
            self.shape_counter = 0;
            bus.strings
                .insert("canvas.commands".to_owned(), String::new());
            bus.strings
                .insert("canvas.status".to_owned(), "Cleared canvas.".to_owned());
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
            ]
            .join("\n");
            bus.strings.insert("canvas.commands".to_owned(), scene);
            bus.strings
                .insert("canvas.status".to_owned(), "Loaded demo vector scene.".to_owned());
        }

        if bus.triggered("canvas.add_rect") {
            self.shape_counter += 1;
            let x = 24.0 + ((self.shape_counter * 37) % 240) as f32;
            let y = 24.0 + ((self.shape_counter * 29) % 140) as f32;
            let cmd = format!("rect {:.0} {:.0} 70 46 88 166 255", x, y);
            let entry = bus.strings.entry("canvas.commands".to_owned()).or_default();
            if !entry.is_empty() {
                entry.push('\n');
            }
            entry.push_str(&cmd);
            bus.strings
                .insert("canvas.status".to_owned(), format!("Added {}", cmd));
        }

        if bus.triggered("canvas.add_circle") {
            self.shape_counter += 1;
            let x = 48.0 + ((self.shape_counter * 43) % 240) as f32;
            let y = 48.0 + ((self.shape_counter * 31) % 140) as f32;
            let cmd = format!("circle {:.0} {:.0} 24 245 158 11", x, y);
            let entry = bus.strings.entry("canvas.commands".to_owned()).or_default();
            if !entry.is_empty() {
                entry.push('\n');
            }
            entry.push_str(&cmd);
            bus.strings
                .insert("canvas.status".to_owned(), format!("Added {}", cmd));
        }

        if bus.triggered("canvas.clicked") {
            let mx = *bus.floats.get("canvas.mouse_x").unwrap_or(&40.0);
            let my = *bus.floats.get("canvas.mouse_y").unwrap_or(&40.0);
            let cmd = format!("circle {:.0} {:.0} 14 56 189 248", mx, my);
            let entry = bus.strings.entry("canvas.commands".to_owned()).or_default();
            if !entry.is_empty() {
                entry.push('\n');
            }
            entry.push_str(&cmd);
            bus.strings.insert(
                "canvas.status".to_owned(),
                format!("Clicked at ({:.0}, {:.0})", mx, my),
            );
        }
    }
}
