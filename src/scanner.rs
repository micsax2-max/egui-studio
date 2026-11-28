use eframe::egui;
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use walkdir::WalkDir;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorConstructor {
    Rgb,
    RgbaUnmultiplied,
    RgbaPremultiplied,
}

impl ColorConstructor {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "from_rgb" => Some(Self::Rgb),
            "from_rgba_unmultiplied" => Some(Self::RgbaUnmultiplied),
            "from_rgba_premultiplied" => Some(Self::RgbaPremultiplied),
            _ => None,
        }
    }

    pub fn has_alpha(self) -> bool {
        !matches!(self, Self::Rgb)
    }

    pub fn format_code(self, c: egui::Color32) -> String {
        match self {
            Self::Rgb => format!("Color32::from_rgb({}, {}, {})", c.r(), c.g(), c.b()),
            Self::RgbaUnmultiplied => format!(
                "Color32::from_rgba_unmultiplied({}, {}, {}, {})",
                c.r(),
                c.g(),
                c.b(),
                c.a()
            ),
            Self::RgbaPremultiplied => format!(
                "Color32::from_rgba_premultiplied({}, {}, {}, {})",
                c.r(),
                c.g(),
                c.b(),
                c.a()
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MetricKind {
    AddSpace,
    Rounding,
    FontSize,
}

impl MetricKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::AddSpace => "Spacing (add_space)",
            Self::Rounding => "Corner Rounding",
            Self::FontSize => "RichText Font Size",
        }
    }

    pub fn slider_range(self) -> RangeInclusive<f32> {
        match self {
            Self::AddSpace => 0.0..=64.0,
            Self::Rounding => 0.0..=32.0,
            Self::FontSize => 8.0..=48.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextKind {
    Button,
    Label,
    Heading,
}

impl TextKind {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "button" => Some(Self::Button),
            "label" => Some(Self::Label),
            "heading" => Some(Self::Heading),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Button => "Button",
            Self::Label => "Label",
            Self::Heading => "Heading",
        }
    }
}

pub struct ColorEntry {
    pub file_path: PathBuf,
    pub line_num: usize,
    pub start_byte: usize,
    pub end_byte: usize,
    pub constructor: ColorConstructor,
    pub original_color: egui::Color32,
    pub current_color: egui::Color32,
    pub inferred_use: String,
    pub code_snippet: String,
}

pub struct ColorGroup {
    pub inferred_use: String,
    pub original_color: egui::Color32,
    pub current_color: egui::Color32,
    pub has_alpha: bool,
    pub entry_indices: Vec<usize>,
}

pub struct MetricEntry {
    pub file_path: PathBuf,
    pub line_num: usize,
    pub start_byte: usize,
    pub end_byte: usize,
    pub kind: MetricKind,
    pub prefix: String,
    pub original_value: f32,
    pub current_value: f32,
    pub code_snippet: String,
}

impl MetricEntry {
    pub fn is_modified(&self) -> bool {
        (self.original_value - self.current_value).abs() > 0.001
    }

    pub fn format_code(&self) -> String {
        format!("{}({:.1})", self.prefix, self.current_value)
    }
}

pub struct TextEntry {
    pub file_path: PathBuf,
    pub line_num: usize,
    pub start_byte: usize,
    pub end_byte: usize,
    pub kind: TextKind,
    pub original_text: String,
    pub current_text: String,
    pub code_snippet: String,
}

impl TextEntry {
    pub fn is_modified(&self) -> bool {
        self.original_text != self.current_text
    }

    /// Formats as a valid, escaped Rust string literal (including quotes).
    pub fn format_code(&self) -> String {
        format!("{:?}", self.current_text)
    }
}

pub struct ScanResult {
    pub file_count: usize,
    pub entries: Vec<ColorEntry>,
    pub groups: Vec<ColorGroup>,
    pub metrics: Vec<MetricEntry>,
    pub texts: Vec<TextEntry>,
}

pub struct InjectResult {
    pub modified_files: usize,
    pub failed_files: usize,
}

pub struct DiffLine {
    pub line_num: usize,
    pub before: String,
    pub after: String,
}

pub struct FileDiff {
    pub file_path: PathBuf,
    pub lines: Vec<DiffLine>,
}

struct PendingEdit {
    start_byte: usize,
    end_byte: usize,
    replacement: String,
}

pub struct CodeScanner {
    color_re: Regex,
    metric_re: Regex,
    text_re: Regex,
}

impl Default for CodeScanner {
    fn default() -> Self {
        Self {
            color_re: Regex::new(
                r"Color32::(from_rgb|from_rgba_unmultiplied|from_rgba_premultiplied)\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*(\d+))?\s*,?\s*\)",
            )
            .unwrap(),
            metric_re: Regex::new(
                r"(add_space|Rounding::same|\.rounding|\.size)\(\s*(\d+(?:\.\d+)?)\s*\)",
            )
            .unwrap(),
            text_re: Regex::new(r#"\bui\.(button|label|heading)\(\s*("(?:\\.|[^"\\])*")\s*\)"#)
                .unwrap(),
        }
    }
}

impl CodeScanner {
    pub fn build_diff_preview(
        entries: &[ColorEntry],
        metrics: &[MetricEntry],
        texts: &[TextEntry],
    ) -> Vec<FileDiff> {
        let mut by_file: BTreeMap<PathBuf, Vec<DiffLine>> = BTreeMap::new();

        for e in entries.iter().filter(|e| e.original_color != e.current_color) {
            by_file
                .entry(e.file_path.clone())
                .or_default()
                .push(DiffLine {
                    line_num: e.line_num,
                    before: e.constructor.format_code(e.original_color),
                    after: e.constructor.format_code(e.current_color),
                });
        }

        for m in metrics.iter().filter(|m| m.is_modified()) {
            by_file
                .entry(m.file_path.clone())
                .or_default()
                .push(DiffLine {
                    line_num: m.line_num,
                    before: format!("{}({:.1})", m.prefix, m.original_value),
                    after: m.format_code(),
                });
        }

        for t in texts.iter().filter(|t| t.is_modified()) {
            by_file
                .entry(t.file_path.clone())
                .or_default()
                .push(DiffLine {
                    line_num: t.line_num,
                    before: format!("{:?}", t.original_text),
                    after: t.format_code(),
                });
        }

        by_file
            .into_iter()
            .map(|(file_path, mut lines)| {
                lines.sort_by_key(|l| l.line_num);
                FileDiff { file_path, lines }
            })
            .collect()
    }

    pub fn scan_directory(&self, target_dir: &str) -> ScanResult {
        let mut entries = Vec::new();
        let mut metrics = Vec::new();
        let mut texts = Vec::new();
        let mut file_count = 0;

        for entry in WalkDir::new(target_dir).into_iter().filter_map(|e| e.ok()) {
            if entry.path().extension().is_some_and(|ext| ext == "rs") {
                file_count += 1;
                if let Ok(content) = fs::read_to_string(entry.path()) {
                    self.parse_file(
                        entry.path().to_path_buf(),
                        &content,
                        &mut entries,
                        &mut metrics,
                        &mut texts,
                    );
                }
            }
        }

        let groups = Self::build_groups(&entries);

        ScanResult {
            file_count,
            entries,
            groups,
            metrics,
            texts,
        }
    }

    pub fn apply_changes(
        entries: &[ColorEntry],
        metrics: &[MetricEntry],
        texts: &[TextEntry],
    ) -> InjectResult {
        let mut edits_by_file: BTreeMap<PathBuf, Vec<PendingEdit>> = BTreeMap::new();

        for e in entries.iter().filter(|e| e.original_color != e.current_color) {
            edits_by_file
                .entry(e.file_path.clone())
                .or_default()
                .push(PendingEdit {
                    start_byte: e.start_byte,
                    end_byte: e.end_byte,
                    replacement: e.constructor.format_code(e.current_color),
                });
        }

        for m in metrics.iter().filter(|m| m.is_modified()) {
            edits_by_file
                .entry(m.file_path.clone())
                .or_default()
                .push(PendingEdit {
                    start_byte: m.start_byte,
                    end_byte: m.end_byte,
                    replacement: m.format_code(),
                });
        }

        for t in texts.iter().filter(|t| t.is_modified()) {
            edits_by_file
                .entry(t.file_path.clone())
                .or_default()
                .push(PendingEdit {
                    start_byte: t.start_byte,
                    end_byte: t.end_byte,
                    replacement: t.format_code(),
                });
        }

        let mut modified_files = 0;
        let mut failed_files = 0;

        for (path, mut file_edits) in edits_by_file {
            // Sort descending by byte offset so earlier offsets stay valid
            file_edits.sort_by(|a, b| b.start_byte.cmp(&a.start_byte));

            match fs::read_to_string(&path) {
                Ok(mut content) => {
                    for edit in file_edits {
                        content.replace_range(edit.start_byte..edit.end_byte, &edit.replacement);
                    }

                    if fs::write(&path, content).is_ok() {
                        modified_files += 1;
                    } else {
                        failed_files += 1;
                    }
                }
                Err(_) => {
                    failed_files += 1;
                }
            }
        }

        InjectResult {
            modified_files,
            failed_files,
        }
    }

    fn parse_file(
        &self,
        path: PathBuf,
        content: &str,
        entries: &mut Vec<ColorEntry>,
        metrics: &mut Vec<MetricEntry>,
        texts: &mut Vec<TextEntry>,
    ) {
        let lines: Vec<&str> = content.lines().collect();
        let ignored_ranges = Self::find_comment_and_string_ranges(content);

        // 1. Scan Color32 calls
        for cap in self.color_re.captures_iter(content) {
            let full_match = cap.get(0).unwrap();
            if Self::is_ignored(&ignored_ranges, full_match.start()) {
                continue;
            }

            let Some(constructor) = ColorConstructor::from_str(&cap[1]) else {
                continue;
            };

            let (Ok(r), Ok(g), Ok(b)) = (
                cap[2].parse::<u8>(),
                cap[3].parse::<u8>(),
                cap[4].parse::<u8>(),
            ) else {
                continue;
            };

            let color = match constructor {
                ColorConstructor::Rgb => {
                    if cap.get(5).is_some() {
                        continue;
                    }
                    egui::Color32::from_rgb(r, g, b)
                }
                ColorConstructor::RgbaUnmultiplied => {
                    let Some(Ok(a)) = cap.get(5).map(|m| m.as_str().parse::<u8>()) else {
                        continue;
                    };
                    egui::Color32::from_rgba_unmultiplied(r, g, b, a)
                }
                ColorConstructor::RgbaPremultiplied => {
                    let Some(Ok(a)) = cap.get(5).map(|m| m.as_str().parse::<u8>()) else {
                        continue;
                    };
                    egui::Color32::from_rgba_premultiplied(r, g, b, a)
                }
            };

            let line_num = content[..full_match.start()].matches('\n').count() + 1;
            let raw_line = lines.get(line_num.saturating_sub(1)).copied().unwrap_or("");
            let code_snippet = if full_match.as_str().contains('\n') {
                full_match
                    .as_str()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                raw_line.trim().to_string()
            };

            let start_ctx = line_num.saturating_sub(3);
            let end_ctx = (line_num + 1).min(lines.len());
            let context_window = lines[start_ctx..end_ctx].join(" ");
            let inferred_use = Self::infer_context(&context_window);

            entries.push(ColorEntry {
                file_path: path.clone(),
                line_num,
                start_byte: full_match.start(),
                end_byte: full_match.end(),
                constructor,
                original_color: color,
                current_color: color,
                inferred_use,
                code_snippet,
            });
        }

        // 2. Scan add_space, rounding, and RichText .size calls
        for cap in self.metric_re.captures_iter(content) {
            let full_match = cap.get(0).unwrap();
            if Self::is_ignored(&ignored_ranges, full_match.start()) {
                continue;
            }

            let prefix = &cap[1];
            let Ok(value) = cap[2].parse::<f32>() else {
                continue;
            };

            let line_num = content[..full_match.start()].matches('\n').count() + 1;
            let start_ctx = line_num.saturating_sub(3);
            let end_ctx = (line_num + 1).min(lines.len());
            let context_window = lines[start_ctx..end_ctx].join(" ");

            let kind = match prefix {
                "add_space" => MetricKind::AddSpace,
                "Rounding::same" | ".rounding" => MetricKind::Rounding,
                ".size" => {
                    if !context_window.contains("RichText") {
                        continue;
                    }
                    MetricKind::FontSize
                }
                _ => continue,
            };

            let code_snippet = lines
                .get(line_num.saturating_sub(1))
                .copied()
                .unwrap_or("")
                .trim()
                .to_string();

            metrics.push(MetricEntry {
                file_path: path.clone(),
                line_num,
                start_byte: full_match.start(),
                end_byte: full_match.end(),
                kind,
                prefix: prefix.to_owned(),
                original_value: value,
                current_value: value,
                code_snippet,
            });
        }

        // 3. Scan ui.button / ui.label / ui.heading string literals
        for cap in self.text_re.captures_iter(content) {
            let full_match = cap.get(0).unwrap();
            if Self::is_ignored(&ignored_ranges, full_match.start()) {
                continue;
            }

            let Some(kind) = TextKind::from_str(&cap[1]) else {
                continue;
            };

            let literal_match = cap.get(2).unwrap();
            let unescaped = Self::unescape_rust_string(literal_match.as_str());

            let line_num = content[..full_match.start()].matches('\n').count() + 1;
            let code_snippet = lines
                .get(line_num.saturating_sub(1))
                .copied()
                .unwrap_or("")
                .trim()
                .to_string();

            texts.push(TextEntry {
                file_path: path.clone(),
                line_num,
                start_byte: literal_match.start(),
                end_byte: literal_match.end(),
                kind,
                original_text: unescaped.clone(),
                current_text: unescaped,
                code_snippet,
            });
        }
    }

    fn unescape_rust_string(literal: &str) -> String {
        let inner = literal
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(literal);

        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some('\'') => out.push('\''),
                    Some('0') => out.push('\0'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    /// Finds byte ranges of comments (`//`, `/* ... */`) and string literals so regexes skip them.
    fn find_comment_and_string_ranges(content: &str) -> Vec<(usize, usize)> {
        let bytes = content.as_bytes();
        let len = bytes.len();
        let mut ranges = Vec::new();
        let mut i = 0;

        while i < len {
            // Line comment
            if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                let start = i;
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
                ranges.push((start, i));
                continue;
            }

            // Block comment (supports nesting in Rust)
            if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                let start = i;
                i += 2;
                let mut depth = 1usize;
                while i + 1 < len && depth > 0 {
                    if bytes[i] == b'/' && bytes[i + 1] == b'*' {
                        depth += 1;
                        i += 2;
                    } else if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                ranges.push((start, i));
                continue;
            }

            // Raw string literal: r#"..."# or r"..."
            if bytes[i] == b'r' {
                let start = i;
                let mut j = i + 1;
                let mut hashes = 0usize;
                while j < len && bytes[j] == b'#' {
                    hashes += 1;
                    j += 1;
                }
                if j < len && bytes[j] == b'"' {
                    j += 1;
                    while j < len {
                        if bytes[j] == b'"' {
                            let mut k = j + 1;
                            let mut matched = 0;
                            while matched < hashes && k < len && bytes[k] == b'#' {
                                matched += 1;
                                k += 1;
                            }
                            if matched == hashes {
                                ranges.push((start, k));
                                i = k;
                                break;
                            }
                        }
                        j += 1;
                    }
                    if j >= len {
                        ranges.push((start, len));
                        break;
                    }
                    continue;
                }
            }

            // Regular string literal
            if bytes[i] == b'"' {
                let start = i;
                i += 1;
                while i < len {
                    if bytes[i] == b'\\' {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                ranges.push((start, i));
                continue;
            }

            i += 1;
        }

        ranges
    }

    fn is_ignored(ranges: &[(usize, usize)], pos: usize) -> bool {
        ranges.iter().any(|&(start, end)| pos >= start && pos < end)
    }

    fn infer_context(context: &str) -> String {
        let lower = context.to_lowercase();
        if lower.contains("panel_fill") || lower.contains("window_fill") || lower.contains("background") {
            "Background / Panel Fill".to_owned()
        } else if lower.contains("text") || lower.contains("label") || lower.contains("heading") {
            "Text / Label".to_owned()
        } else if lower.contains("button") || lower.contains("clickable") {
            "Button / Action".to_owned()
        } else if lower.contains("stroke") || lower.contains("border") {
            "Border / Stroke".to_owned()
        } else if lower.contains("selection") || lower.contains("highlight") || lower.contains("accent") {
            "Accent / Selection".to_owned()
        } else if lower.contains("error") || lower.contains("warn") || lower.contains("danger") {
            "Status / Alert".to_owned()
        } else {
            "General UI Color".to_owned()
        }
    }

    fn build_groups(entries: &[ColorEntry]) -> Vec<ColorGroup> {
        let mut map: BTreeMap<(String, [u8; 4]), Vec<usize>> = BTreeMap::new();
        for (idx, entry) in entries.iter().enumerate() {
            let key = (
                entry.inferred_use.clone(),
                [
                    entry.original_color.r(),
                    entry.original_color.g(),
                    entry.original_color.b(),
                    entry.original_color.a(),
                ],
            );
            map.entry(key).or_default().push(idx);
        }

        map.into_iter()
            .map(|((inferred_use, _), entry_indices)| {
                let first = &entries[entry_indices[0]];
                let has_alpha = entry_indices
                    .iter()
                    .any(|&i| entries[i].constructor.has_alpha());
                ColorGroup {
                    inferred_use,
                    original_color: first.original_color,
                    current_color: first.current_color,
                    has_alpha,
                    entry_indices,
                }
            })
            .collect()
    }
}
