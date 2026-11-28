use crate::model::sanitize_ident;
use regex::Regex;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Metadata extracted automatically from an external `.rs` MiniModule file in `modules_lib/`.
#[derive(Clone, Debug)]
pub struct ExternalModuleSpec {
    pub id: String,
    pub struct_name: String,
    pub display_name: String,
    pub source_path: PathBuf,
    pub source_code: String,
    pub event_keys: Vec<String>,
    pub bool_keys: Vec<String>,
    pub float_keys: Vec<String>,
    pub string_keys: Vec<String>,
    pub usize_keys: Vec<String>,
}

pub fn external_modules_dir() -> PathBuf {
    PathBuf::from("modules_lib")
}

/// Scans `modules_lib/*.rs` and auto-extracts each file's struct name and DataBus keys.
pub fn load_external_modules() -> Vec<ExternalModuleSpec> {
    let dir = external_modules_dir();
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return out;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "rs") {
            if let Ok(spec) = parse_external_module(&path) {
                out.push(spec);
            }
        }
    }

    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Copies an external `.rs` snippet into `modules_lib/` (wrapping it in a starter `MiniModule`
/// adapter if it doesn't already implement `MiniModule`) and returns its parsed spec.
pub fn import_external_module(src_path: &Path) -> Result<ExternalModuleSpec, String> {
    let raw = fs::read_to_string(src_path)
        .map_err(|e| format!("Failed to read {}: {}", src_path.display(), e))?;

    let stem = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom_module");
    let id = sanitize_ident(stem);

    let final_source = if raw.contains("impl MiniModule for") {
        raw
    } else {
        let struct_name = to_pascal_case(&id) + "Module";
        let event_key = format!("{}.run", id);
        let status_key = format!("{}.status", id);
        format!(
            r#"// External MiniModule wrapped from {}
use super::{{DataBus, MiniModule}};

pub struct {struct_name};

impl MiniModule for {struct_name} {{
    fn name(&self) -> &'static str {{
        "{struct_name}"
    }}

    fn update(&mut self, bus: &mut DataBus) {{
        if bus.triggered("{event_key}") {{
            bus.strings.insert("{status_key}".to_owned(), "Triggered {struct_name}".to_owned());
        }}
    }}
}}

// --- Imported Source Snippet ---
{raw}
"#,
            src_path.display()
        )
    };

    let dir = external_modules_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create modules_lib/: {}", e))?;
    let dest = dir.join(format!("{}.rs", id));
    fs::write(&dest, &final_source)
        .map_err(|e| format!("Failed to write {}: {}", dest.display(), e))?;

    parse_external_module(&dest)
}

pub fn parse_external_module(path: &Path) -> Result<ExternalModuleSpec, String> {
    let source_code = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom_module");
    let id = sanitize_ident(stem);

    let struct_re = Regex::new(r"impl\s+MiniModule\s+for\s+([A-Za-z0-9_]+)").unwrap();
    let struct_name = struct_re
        .captures(&source_code)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned())
        .unwrap_or_else(|| format!("{}Module", to_pascal_case(&id)));

    let event_re = Regex::new(r#"bus\.(?:triggered|emit)\(\s*"([^"]+)"\s*\)"#).unwrap();
    let bool_re = Regex::new(r#"bus\.bools\.(?:get|entry|insert)\(\s*"([^"]+)""#).unwrap();
    let float_re = Regex::new(r#"bus\.floats\.(?:get|entry|insert)\(\s*"([^"]+)""#).unwrap();
    let string_re = Regex::new(r#"bus\.strings\.(?:get|entry|insert)\(\s*"([^"]+)""#).unwrap();
    let usize_re = Regex::new(r#"bus\.usizes\.(?:get|entry|insert)\(\s*"([^"]+)""#).unwrap();

    let collect = |re: &Regex| -> Vec<String> {
        re.captures_iter(&source_code)
            .filter_map(|c| c.get(1).map(|m| m.as_str().to_owned()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    };

    Ok(ExternalModuleSpec {
        display_name: format!("{} (External)", struct_name),
        id,
        struct_name,
        source_path: path.to_path_buf(),
        event_keys: collect(&event_re),
        bool_keys: collect(&bool_re),
        float_keys: collect(&float_re),
        string_keys: collect(&string_re),
        usize_keys: collect(&usize_re),
        source_code,
    })
}

fn to_pascal_case(s: &str) -> String {
    s.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}
