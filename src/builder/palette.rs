use super::*;

impl VisualBuilderApp {
    pub(super) fn render_palette(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("Select a container to nest widgets inside it.")
                .small()
                .italics(),
        );
        ui.add_space(4.0);

        ui.strong("Root Containers");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Top Nav Bar").clicked() {
                self.add_widget(WidgetNode::TopMenuBar {
                    brand: "My App".to_owned(),
                    menus: vec![
                        MenuSpec {
                            title: "File".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Open...".to_owned(),
                                    action_fn: "file.pick_file".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Save".to_owned(),
                                    action_fn: "io.write".to_owned(),
                                },
                            ],
                        },
                        MenuSpec {
                            title: "Edit".to_owned(),
                            items: vec![
                                MenuItemSpec {
                                    label: "Copy".to_owned(),
                                    action_fn: "clip.copy".to_owned(),
                                },
                                MenuItemSpec {
                                    label: "Paste".to_owned(),
                                    action_fn: "clip.paste".to_owned(),
                                },
                            ],
                        },
                    ],
                    quick_actions: vec![MenuItemSpec {
                        label: "▶ Run".to_owned(),
                        action_fn: "shell.run".to_owned(),
                    }],
                    right_actions: vec![MenuItemSpec {
                        label: "⚙ Settings".to_owned(),
                        action_fn: "settings.toggle".to_owned(),
                    }],
                });
            }
            if ui.button("+ Footer Bar").clicked() {
                self.add_widget(WidgetNode::BottomBar {
                    left_text: "Ready".to_owned(),
                    status_var: "io.status".to_owned(),
                    right_text: "UTF-8  |  egui Studio".to_owned(),
                    actions: vec![MenuItemSpec {
                        label: "💾 Save".to_owned(),
                        action_fn: "config.save".to_owned(),
                    }],
                });
            }
            if ui
                .button("+ SidePanel")
                .on_hover_text("Add a docked Left/Right SidePanel under the Top Nav Bar")
                .clicked()
            {
                let n = self.next_id;
                self.add_widget(WidgetNode::SidePanel {
                    id: format!("side_panel_{}", n),
                    is_left: true,
                    default_width: 220.0,
                    children: Vec::new(),
                });
                self.preview_log = "Added Left SidePanel under the Top Nav Bar.".to_owned();
            }
            if ui.button("+ Window").clicked() {
                let n = self.next_id;
                let open_var = format!("show_window_{}", n);
                self.preview_bus.bools.insert(open_var.clone(), true);
                self.add_widget(WidgetNode::Window {
                    title: format!("Window {}", n),
                    open_var,
                    children: Vec::new(),
                });
            }
        });

        ui.add_space(4.0);
        ui.strong("Layout");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Horizontal").clicked() {
                self.add_widget(WidgetNode::Horizontal {
                    children: Vec::new(),
                });
            }
            if ui.button("+ Vertical").clicked() {
                self.add_widget(WidgetNode::Vertical {
                    children: Vec::new(),
                });
            }
            if ui.button("+ ScrollArea").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::ScrollArea {
                    id: format!("scroll_{}", n),
                    vertical: true,
                    horizontal: false,
                    max_height: 240.0,
                    children: Vec::new(),
                });
            }
            if ui.button("+ Grid").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Grid {
                    id: format!("grid_{}", n),
                    num_columns: 2,
                    striped: true,
                    children: Vec::new(),
                });
            }
            if ui
                .button("+ Split View")
                .on_hover_text("Add a Left|Right or Top/Bottom split container")
                .clicked()
            {
                let p1_id = self.alloc_id();
                let p2_id = self.alloc_id();
                let mut p1 = CanvasNode::new(
                    p1_id,
                    WidgetNode::GridRow12 {
                        gap: 8.0,
                        show_guides: true,
                        children: Vec::new(),
                    },
                );
                p1.col_span = 12;
                let mut p2 = CanvasNode::new(
                    p2_id,
                    WidgetNode::GridRow12 {
                        gap: 8.0,
                        show_guides: true,
                        children: Vec::new(),
                    },
                );
                p2.col_span = 12;
                let n = self.next_id;
                self.add_widget(WidgetNode::SplitView {
                    id: format!("split_{}", n),
                    vertical_split: true,
                    ratio: 0.5,
                    gap: 10.0,
                    show_guides: true,
                    children: vec![p1, p2],
                });
            }
            if ui.button("+ Collapsing").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::CollapsingHeader {
                    title: format!("Section {}", n),
                    default_open: true,
                    children: Vec::new(),
                });
            }
        });

        ui.add_space(4.0);
        ui.strong("Widgets");
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Heading").clicked() {
                self.add_widget(WidgetNode::Heading {
                    text: "Section Title".to_owned(),
                });
            }
            if ui.button("+ Button").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Button {
                    label: format!("Button {}", n),
                    action_fn: format!("on_button_{}", n),
                });
            }
            if ui.button("+ Switch").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Switch {
                    label: format!("Option {}", n),
                    state_var: format!("option_{}", n),
                });
            }
            if ui.button("+ Text Input").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::TextInput {
                    label: format!("Field {}", n),
                    state_var: format!("input_{}", n),
                    hint: "Type here...".to_owned(),
                    multiline: false,
                    code_editor: false,
                });
            }
            if ui.button("+ Code Editor").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::TextInput {
                    label: String::new(),
                    state_var: format!("code_{}", n),
                    hint: "// Write code here...".to_owned(),
                    multiline: true,
                    code_editor: true,
                });
            }
            if ui.button("+ Slider").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Slider {
                    label: format!("Value {}", n),
                    state_var: format!("slider_{}", n),
                    min: 0.0,
                    max: 100.0,
                });
            }
            if ui.button("+ ComboBox").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::ComboBox {
                    label: format!("Choice {}", n),
                    state_var: format!("choice_{}", n),
                    options: vec!["Option A".to_owned(), "Option B".to_owned()],
                });
            }
            if ui.button("+ Image").clicked() {
                let default_id = self
                    .assets
                    .iter()
                    .find(|a| a.kind == AssetKind::Image)
                    .map(|a| a.id.clone())
                    .unwrap_or_default();
                self.add_widget(WidgetNode::Image {
                    asset_id: default_id,
                    max_width: 240.0,
                    max_height: 0.0,
                    rounding: 6.0,
                });
            }
            if ui.button("+ ListView").clicked() {
                self.add_widget(WidgetNode::ListView {
                    label: "Items".to_owned(),
                    items_var: "list.items".to_owned(),
                    selected_var: "list.selected".to_owned(),
                    on_select_event: "list.item_clicked".to_owned(),
                    max_height: 180.0,
                });
            }
            if ui.button("+ Canvas").clicked() {
                let n = self.next_id;
                self.add_widget(WidgetNode::Canvas {
                    id: format!("canvas_{}", n),
                    commands_var: "canvas.commands".to_owned(),
                    click_event: "canvas.clicked".to_owned(),
                    height: 240.0,
                    show_grid: true,
                });
            }
            if ui.button("+ Analog Clock").clicked() {
                self.add_widget(WidgetNode::AnalogClock {
                    tz_var: "clock.tz_offset".to_owned(),
                    diameter: 220.0,
                    show_tz_control: true,
                });
            }
        });
    }

    fn import_asset_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Assets (Images, Fonts, Audio)",
                &["png", "jpg", "jpeg", "webp", "svg", "ttf", "otf", "wav", "ogg", "mp3"],
            )
            .pick_file()
        {
            let file_name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default();
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("asset");
            let mut id = sanitize_ident(stem);
            let mut suffix = 2usize;
            while self.assets.iter().any(|a| a.id == id) {
                id = format!("{}_{}", sanitize_ident(stem), suffix);
                suffix += 1;
            }
            let kind = AssetKind::from_extension(ext);
            self.assets.push(AssetEntry {
                id: id.clone(),
                kind,
                source_path: path.display().to_string(),
                file_name: file_name.clone(),
            });
            self.preview_log = format!("Imported asset '{}' ({}).", id, file_name);
        }
    }

    pub(super) fn render_assets_panel(&mut self, ui: &mut egui::Ui, theme: &mut ThemeConfig) {
        ui.horizontal(|ui| {
            if ui.button("+ Import Asset...").clicked() {
                self.import_asset_dialog();
            }
        });
        ui.label(
            egui::RichText::new("PNG/JPG/WebP/SVG, TTF/OTF fonts, WAV/OGG/MP3 audio.")
                .small()
                .italics(),
        );
        ui.add_space(4.0);

        let mut remove_idx = None;
        let mut add_image_id: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("assets_list_scroll")
            .max_height(250.0)
            .show(ui, |ui| {
                for (idx, asset) in self.assets.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(asset.kind.badge());
                            ui.text_edit_singleline(&mut asset.id);
                            if ui.small_button("✕").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                        ui.label(egui::RichText::new(&asset.file_name).small().monospace());
                        ui.horizontal(|ui| match asset.kind {
                            AssetKind::Image => {
                                if ui.small_button("+ Add to Canvas").clicked() {
                                    add_image_id = Some(asset.id.clone());
                                }
                            }
                            AssetKind::Font => {
                                if ui.small_button("Apply to Theme").clicked() {
                                    theme.custom_font_path = Some(asset.source_path.clone());
                                    theme.custom_font_file = Some(asset.file_name.clone());
                                }
                            }
                            AssetKind::Audio => {
                                ui.label(
                                    egui::RichText::new(format!("assets/{}", asset.file_name))
                                        .small()
                                        .italics(),
                                );
                            }
                        });
                    });
                }
            });

        if let Some(id) = add_image_id {
            self.add_widget(WidgetNode::Image {
                asset_id: id,
                max_width: 240.0,
                max_height: 0.0,
                rounding: 6.0,
            });
        }
        if let Some(idx) = remove_idx {
            let removed = self.assets.remove(idx);
            self.preview_textures.remove(&removed.source_path);
        }
    }

    pub(super) fn render_prefabs_library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Right-click any node below to save it as a prefab.")
                    .small()
                    .italics(),
            );
            if ui.small_button("🔄").on_hover_text("Reload prefabs/").clicked() {
                self.prefabs = load_all_prefabs();
            }
        });
        ui.add_space(4.0);

        let mut drop_idx = None;
        let mut delete_name: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("prefabs_list_scroll")
            .max_height(210.0)
            .show(ui, |ui| {
                for (idx, prefab) in self.prefabs.iter().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.strong(&prefab.name);
                            if ui.small_button("+ Drop").clicked() {
                                drop_idx = Some(idx);
                            }
                            if ui.small_button("✕").on_hover_text("Delete prefab file").clicked() {
                                delete_name = Some(prefab.name.clone());
                            }
                        });
                        if !prefab.description.is_empty() {
                            ui.label(egui::RichText::new(&prefab.description).small());
                        }
                        if !prefab.dependencies.is_empty() {
                            let deps: Vec<String> = prefab
                                .dependencies
                                .iter()
                                .map(|d| format!("{}={}", d.crate_name, d.version))
                                .collect();
                            ui.label(
                                egui::RichText::new(format!("Cargo: {}", deps.join(", ")))
                                    .small()
                                    .monospace(),
                            );
                        }
                    });
                }
            });

        if let Some(idx) = drop_idx {
            let prefab = self.prefabs[idx].clone();
            self.drop_prefab(&prefab);
        }
        if let Some(name) = delete_name {
            delete_prefab_file(&name);
            self.prefabs = load_all_prefabs();
        }

        if !self.extra_deps.is_empty() {
            ui.add_space(4.0);
            ui.strong("Bundled Cargo.toml Crates");
            let mut remove_dep = None;
            for (idx, dep) in self.extra_deps.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{} = \"{}\"", dep.crate_name, dep.version));
                    if ui.small_button("✕").clicked() {
                        remove_dep = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove_dep {
                self.extra_deps.remove(idx);
            }
        }
    }

    fn import_external_module_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Rust Source", &["rs"])
            .pick_file()
        {
            match import_external_module(&path) {
                Ok(spec) => {
                    if !self.enabled_modules.contains(&spec.id) {
                        self.enabled_modules.push(spec.id.clone());
                    }
                    self.external_modules = load_external_modules();
                    self.preview_log = format!(
                        "Imported external module '{}' into modules_lib/ ({} event(s), {} string key(s)).",
                        spec.display_name,
                        spec.event_keys.len(),
                        spec.string_keys.len()
                    );
                }
                Err(err) => {
                    self.preview_log = format!("External module import failed: {}", err);
                }
            }
        }
    }

    pub(super) fn render_modules_manager(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .small_button("📥 Import .rs Module")
                .on_hover_text("Import any .rs snippet into modules_lib/ as a reusable external MiniModule")
                .clicked()
            {
                self.import_external_module_dialog();
            }
            if ui
                .small_button("🔄")
                .on_hover_text("Reload modules_lib/")
                .clicked()
            {
                self.external_modules = load_external_modules();
            }
        });
        ui.add_space(4.0);

        let mut changed = false;
        egui::ScrollArea::vertical()
            .id_salt("modules_manager_scroll")
            .max_height(260.0)
            .show(ui, |ui| {
                for category in ModuleCategory::ALL {
                    ui.add_space(4.0);
                    ui.strong(category.label());
                    for spec in MODULE_CATALOG.iter().filter(|m| m.category == category) {
                        let mut is_enabled = self.enabled_modules.iter().any(|id| id == spec.id);
                        ui.group(|ui| {
                            if ui
                                .checkbox(
                                    &mut is_enabled,
                                    egui::RichText::new(spec.display_name).strong(),
                                )
                                .changed()
                            {
                                if is_enabled {
                                    self.enabled_modules.push(spec.id.to_owned());
                                } else {
                                    self.enabled_modules.retain(|id| id != spec.id);
                                }
                                changed = true;
                            }
                            ui.label(egui::RichText::new(spec.description).small());
                            if !spec.dependencies.is_empty() {
                                let crates: Vec<&str> =
                                    spec.dependencies.iter().map(|(k, _)| *k).collect();
                                ui.label(
                                    egui::RichText::new(format!("Cargo: {}", crates.join(", ")))
                                        .small()
                                        .monospace(),
                                );
                            }
                            if !spec.event_keys.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Events: {}",
                                        spec.event_keys.join(", ")
                                    ))
                                    .small()
                                    .monospace(),
                                );
                            }
                            let mut data_keys = Vec::new();
                            data_keys.extend_from_slice(spec.string_keys);
                            data_keys.extend_from_slice(spec.float_keys);
                            data_keys.extend_from_slice(spec.bool_keys);
                            if !data_keys.is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("Keys: {}", data_keys.join(", ")))
                                        .small()
                                        .monospace(),
                                );
                            }
                        });
                    }
                }
            });

        if changed {
            self.rebuild_live_modules();
            self.preview_log = format!(
                "Active MiniModules: {} enabled.",
                self.enabled_modules.len()
            );
        }
    }

    pub(super) fn render_module_manager_window(&mut self, ctx: &egui::Context) {
        if !self.show_module_manager {
            return;
        }

        let mut open = self.show_module_manager;
        let mut changed = false;

        egui::Window::new("MiniModule Manager")
            .open(&mut open)
            .default_width(440.0)
            .default_height(500.0)
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(
                            "Enable built-in engines or import custom .rs snippets into modules_lib/:",
                        )
                        .italics(),
                    );
                    if ui.button("📥 Import .rs Snippet").clicked() {
                        self.import_external_module_dialog();
                    }
                });
                ui.separator();

                let externals_snapshot = self.external_modules.clone();
                egui::ScrollArea::vertical()
                    .id_salt("module_manager_window_scroll")
                    .show(ui, |ui| {
                        for category in ModuleCategory::ALL {
                            ui.add_space(4.0);
                            ui.strong(category.label());
                            for spec in MODULE_CATALOG.iter().filter(|m| m.category == category) {
                                let mut enabled = self.enabled_modules.iter().any(|id| id == spec.id);
                                ui.group(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut enabled,
                                            egui::RichText::new(spec.display_name).strong(),
                                        )
                                        .changed()
                                    {
                                        if enabled {
                                            self.enabled_modules.push(spec.id.to_owned());
                                        } else {
                                            self.enabled_modules.retain(|id| id != spec.id);
                                        }
                                        changed = true;
                                    }
                                    ui.label(egui::RichText::new(spec.description).small());

                                    if enabled {
                                        let mut all_keys = Vec::new();
                                        all_keys.extend(spec.event_keys.iter().copied());
                                        all_keys.extend(spec.bool_keys.iter().copied());
                                        all_keys.extend(spec.float_keys.iter().copied());
                                        all_keys.extend(spec.string_keys.iter().copied());
                                        all_keys.extend(spec.usize_keys.iter().copied());

                                        if !all_keys.is_empty() {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Keys: {}",
                                                    all_keys.join(", ")
                                                ))
                                                .monospace()
                                                .small(),
                                            );
                                        }
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        }

                        if !externals_snapshot.is_empty() {
                            ui.add_space(6.0);
                            ui.strong("6. Imported External Modules (modules_lib/)");
                            for ext in &externals_snapshot {
                                let mut enabled = self.enabled_modules.iter().any(|id| id == &ext.id);
                                ui.group(|ui| {
                                    if ui
                                        .checkbox(
                                            &mut enabled,
                                            egui::RichText::new(&ext.display_name).strong(),
                                        )
                                        .changed()
                                    {
                                        if enabled {
                                            self.enabled_modules.push(ext.id.clone());
                                        } else {
                                            self.enabled_modules.retain(|id| id != &ext.id);
                                        }
                                        changed = true;
                                    }
                                    ui.label(
                                        egui::RichText::new(ext.source_path.display().to_string())
                                            .small()
                                            .italics(),
                                    );
                                    if enabled {
                                        let mut all_keys = Vec::new();
                                        all_keys.extend(ext.event_keys.iter().cloned());
                                        all_keys.extend(ext.bool_keys.iter().cloned());
                                        all_keys.extend(ext.float_keys.iter().cloned());
                                        all_keys.extend(ext.string_keys.iter().cloned());
                                        all_keys.extend(ext.usize_keys.iter().cloned());
                                        if !all_keys.is_empty() {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Keys: {}",
                                                    all_keys.join(", ")
                                                ))
                                                .monospace()
                                                .small(),
                                            );
                                        }
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        }
                    });
            });

        self.show_module_manager = open;
        if changed {
            self.rebuild_live_modules();
            self.preview_log = format!(
                "Active MiniModules: {} enabled.",
                self.enabled_modules.len()
            );
        }
    }

    pub(super) fn render_prefab_save_modal(&mut self, ctx: &egui::Context) {
        let Some(modal) = &mut self.prefab_modal else {
            return;
        };

        let mut do_save = false;
        let mut do_cancel = false;

        egui::Window::new("Save Subtree as Prefab")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Prefab Name:");
                ui.text_edit_singleline(&mut modal.name);
                ui.label("Description:");
                ui.text_edit_singleline(&mut modal.description);
                ui.label("Optional Cargo.toml Dependencies (one per line, e.g. `rfd = 0.15`):");
                ui.text_edit_multiline(&mut modal.deps_text);

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        do_cancel = true;
                    }
                    if ui.button("💾 Save to prefabs/").clicked() {
                        do_save = true;
                    }
                });
            });

        if do_save {
            if let Some(modal) = self.prefab_modal.take() {
                let mut dependencies = Vec::new();
                for line in modal.deps_text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        let crate_name = k.trim().to_owned();
                        let version = v.trim().trim_matches('"').to_owned();
                        if !crate_name.is_empty() && !version.is_empty() {
                            dependencies.push(CargoDependency {
                                crate_name,
                                version,
                            });
                        }
                    }
                }
                let prefab = PrefabFile {
                    name: if modal.name.trim().is_empty() {
                        "Custom Prefab".to_owned()
                    } else {
                        modal.name.trim().to_owned()
                    },
                    description: modal.description.trim().to_owned(),
                    dependencies,
                    root: modal.node,
                };
                match save_prefab(&prefab) {
                    Ok(path) => {
                        self.prefabs = load_all_prefabs();
                        self.left_tab = LeftTab::Prefabs;
                        self.preview_log = format!("Saved prefab to {}", path.display());
                    }
                    Err(err) => {
                        self.preview_log = err;
                    }
                }
            }
        } else if do_cancel {
            self.prefab_modal = None;
        }
    }

}
