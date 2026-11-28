use crate::model::{sanitize_ident, CanvasNode, CargoDependency, PrefabFile, WidgetNode};
use std::fs;
use std::path::{Path, PathBuf};

pub fn prefabs_dir() -> PathBuf {
    PathBuf::from("prefabs")
}

pub fn load_all_prefabs() -> Vec<PrefabFile> {
    let dir = prefabs_dir();
    let mut list = Vec::new();

    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(prefab) = serde_json::from_str::<PrefabFile>(&raw) {
                        list.push(prefab);
                    }
                }
            }
        }
    }

    if list.is_empty() {
        list = builtin_prefabs();
    }

    list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    list
}

pub fn save_prefab(prefab: &PrefabFile) -> Result<PathBuf, String> {
    let dir = prefabs_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create prefabs/: {}", e))?;
    let file_name = format!("{}.json", sanitize_ident(&prefab.name));
    let path = dir.join(file_name);
    let json = serde_json::to_string_pretty(prefab)
        .map_err(|e| format!("Failed to serialize prefab: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write prefab: {}", e))?;
    Ok(path)
}

pub fn delete_prefab_file(name: &str) {
    let path = prefabs_dir().join(format!("{}.json", sanitize_ident(name)));
    if Path::new(&path).exists() {
        let _ = fs::remove_file(path);
    }
}

pub fn builtin_prefabs() -> Vec<PrefabFile> {
    vec![
        PrefabFile {
            name: "File Picker Row".to_owned(),
            description: "Path text input + Browse button (bundles rfd crate)".to_owned(),
            dependencies: vec![CargoDependency {
                crate_name: "rfd".to_owned(),
                version: "0.15".to_owned(),
            }],
            root: CanvasNode {
                id: 1,
                widget: WidgetNode::Horizontal {
                    children: vec![
                        CanvasNode {
                            id: 2,
                            widget: WidgetNode::TextInput {
                                label: "File:".to_owned(),
                                state_var: "selected_file".to_owned(),
                                hint: "Choose a file...".to_owned(),
                                multiline: false,
                                code_editor: false,
                            },
                        },
                        CanvasNode {
                            id: 3,
                            widget: WidgetNode::Button {
                                label: "Browse...".to_owned(),
                                action_fn: "on_browse_file".to_owned(),
                            },
                        },
                    ],
                },
            },
        },
        PrefabFile {
            name: "Media Transport Bar".to_owned(),
            description: "Prev / Play / Pause / Next row with volume slider".to_owned(),
            dependencies: vec![],
            root: CanvasNode {
                id: 1,
                widget: WidgetNode::Horizontal {
                    children: vec![
                        CanvasNode {
                            id: 2,
                            widget: WidgetNode::Button {
                                label: "⏮".to_owned(),
                                action_fn: "on_prev_track".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 3,
                            widget: WidgetNode::Button {
                                label: "▶ Play".to_owned(),
                                action_fn: "on_play".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 4,
                            widget: WidgetNode::Button {
                                label: "⏸ Pause".to_owned(),
                                action_fn: "on_pause".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 5,
                            widget: WidgetNode::Button {
                                label: "⏭".to_owned(),
                                action_fn: "on_next_track".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 6,
                            widget: WidgetNode::Slider {
                                label: "Vol".to_owned(),
                                state_var: "volume".to_owned(),
                                min: 0.0,
                                max: 100.0,
                            },
                        },
                    ],
                },
            },
        },
        PrefabFile {
            name: "About Dialog".to_owned(),
            description: "Floating About window with heading and close button".to_owned(),
            dependencies: vec![],
            root: CanvasNode {
                id: 1,
                widget: WidgetNode::Window {
                    title: "About".to_owned(),
                    open_var: "show_about".to_owned(),
                    children: vec![
                        CanvasNode {
                            id: 2,
                            widget: WidgetNode::Heading {
                                text: "My egui Application".to_owned(),
                            },
                        },
                        CanvasNode {
                            id: 3,
                            widget: WidgetNode::Button {
                                label: "Check Updates".to_owned(),
                                action_fn: "on_check_updates".to_owned(),
                            },
                        },
                    ],
                },
            },
        },
    ]
}
