use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs;

mod color32_rgb {
    use eframe::egui::Color32;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(c: &Color32, s: S) -> Result<S::Ok, S::Error> {
        [c.r(), c.g(), c.b()].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Color32, D::Error> {
        let [r, g, b] = <[u8; 3]>::deserialize(d)?;
        Ok(Color32::from_rgb(r, g, b))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub dark_mode: bool,
    #[serde(with = "color32_rgb")]
    pub panel_fill: egui::Color32,
    #[serde(with = "color32_rgb")]
    pub window_fill: egui::Color32,
    #[serde(with = "color32_rgb")]
    pub accent_color: egui::Color32,
    #[serde(with = "color32_rgb")]
    pub widget_bg: egui::Color32,
    #[serde(with = "color32_rgb")]
    pub widget_hovered: egui::Color32,
    #[serde(with = "color32_rgb")]
    pub stroke_color: egui::Color32,
    pub window_rounding: f32,
    pub widget_rounding: f32,
    pub stroke_width: f32,
    #[serde(default)]
    pub custom_font_path: Option<String>,
    #[serde(default)]
    pub custom_font_file: Option<String>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::midnight_dark()
    }
}

impl ThemeConfig {
    pub fn midnight_dark() -> Self {
        Self {
            dark_mode: true,
            panel_fill: egui::Color32::from_rgb(18, 20, 26),
            window_fill: egui::Color32::from_rgb(24, 27, 36),
            accent_color: egui::Color32::from_rgb(88, 166, 255),
            widget_bg: egui::Color32::from_rgb(35, 40, 52),
            widget_hovered: egui::Color32::from_rgb(50, 58, 76),
            stroke_color: egui::Color32::from_rgb(64, 72, 92),
            window_rounding: 8.0,
            widget_rounding: 5.0,
            stroke_width: 1.0,
            custom_font_path: None,
            custom_font_file: None,
        }
    }

    pub fn warm_slate() -> Self {
        Self {
            dark_mode: true,
            panel_fill: egui::Color32::from_rgb(28, 25, 23),
            window_fill: egui::Color32::from_rgb(38, 34, 31),
            accent_color: egui::Color32::from_rgb(234, 148, 76),
            widget_bg: egui::Color32::from_rgb(52, 46, 42),
            widget_hovered: egui::Color32::from_rgb(72, 64, 58),
            stroke_color: egui::Color32::from_rgb(92, 82, 74),
            window_rounding: 6.0,
            widget_rounding: 4.0,
            stroke_width: 1.0,
            custom_font_path: None,
            custom_font_file: None,
        }
    }

    pub fn clean_light() -> Self {
        Self {
            dark_mode: false,
            panel_fill: egui::Color32::from_rgb(245, 246, 248),
            window_fill: egui::Color32::from_rgb(255, 255, 255),
            accent_color: egui::Color32::from_rgb(37, 99, 235),
            widget_bg: egui::Color32::from_rgb(229, 233, 240),
            widget_hovered: egui::Color32::from_rgb(212, 218, 228),
            stroke_color: egui::Color32::from_rgb(190, 198, 210),
            window_rounding: 8.0,
            widget_rounding: 5.0,
            stroke_width: 1.0,
            custom_font_path: None,
            custom_font_file: None,
        }
    }

    pub fn to_visuals(&self) -> egui::Visuals {
        let mut v = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        let border = egui::Stroke::new(self.stroke_width, self.stroke_color);
        let widget_rounding = egui::Rounding::same(self.widget_rounding);

        v.panel_fill = self.panel_fill;
        v.window_fill = self.window_fill;
        v.window_rounding = egui::Rounding::same(self.window_rounding);
        v.window_stroke = border;

        v.selection.bg_fill = self.accent_color;
        v.hyperlink_color = self.accent_color;

        v.widgets.inactive.bg_fill = self.widget_bg;
        v.widgets.inactive.weak_bg_fill = self.widget_bg;
        v.widgets.inactive.bg_stroke = border;
        v.widgets.inactive.rounding = widget_rounding;

        v.widgets.hovered.bg_fill = self.widget_hovered;
        v.widgets.hovered.weak_bg_fill = self.widget_hovered;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(self.stroke_width, self.accent_color);
        v.widgets.hovered.rounding = widget_rounding;

        v.widgets.active.bg_fill = self.accent_color;
        v.widgets.active.weak_bg_fill = self.accent_color;
        v.widgets.active.rounding = widget_rounding;

        v
    }

    pub fn generate_rust_code(&self) -> String {
        let base = if self.dark_mode {
            "egui::Visuals::dark()"
        } else {
            "egui::Visuals::light()"
        };

        let font_block = if let Some(ref font_file) = self.custom_font_file {
            format!(
                r#"
    // Embed custom TTF/OTF font into the binary
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "custom_font".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/{font_file}")),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "custom_font".to_owned());
    ctx.set_fonts(fonts);
"#
            )
        } else {
            String::new()
        };

        format!(
            r#"// Generated by egui Studio Theme Editor
// Call `theme::apply_theme(&cc.egui_ctx);` in your app's creation callback.

use eframe::egui;

pub fn apply_theme(ctx: &egui::Context) {{
    let mut visuals = {base};

    let border = egui::Stroke::new({sw:.1}_f32, egui::Color32::from_rgb({sr}, {sg}, {sb}));
    let widget_rounding = egui::Rounding::same({wr:.1});

    visuals.panel_fill = egui::Color32::from_rgb({pr}, {pg}, {pb});
    visuals.window_fill = egui::Color32::from_rgb({winr}, {wing}, {winb});
    visuals.window_rounding = egui::Rounding::same({win_round:.1});
    visuals.window_stroke = border;

    let accent = egui::Color32::from_rgb({ar}, {ag}, {ab});
    visuals.selection.bg_fill = accent;
    visuals.hyperlink_color = accent;

    let widget_bg = egui::Color32::from_rgb({bgr}, {bgg}, {bgb});
    visuals.widgets.inactive.bg_fill = widget_bg;
    visuals.widgets.inactive.weak_bg_fill = widget_bg;
    visuals.widgets.inactive.bg_stroke = border;
    visuals.widgets.inactive.rounding = widget_rounding;

    let widget_hovered = egui::Color32::from_rgb({hr}, {hg}, {hb});
    visuals.widgets.hovered.bg_fill = widget_hovered;
    visuals.widgets.hovered.weak_bg_fill = widget_hovered;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new({sw:.1}_f32, accent);
    visuals.widgets.hovered.rounding = widget_rounding;

    visuals.widgets.active.bg_fill = accent;
    visuals.widgets.active.weak_bg_fill = accent;
    visuals.widgets.active.rounding = widget_rounding;

    ctx.set_visuals(visuals);{font_block}}}
"#,
            base = base,
            sw = self.stroke_width,
            sr = self.stroke_color.r(),
            sg = self.stroke_color.g(),
            sb = self.stroke_color.b(),
            wr = self.widget_rounding,
            pr = self.panel_fill.r(),
            pg = self.panel_fill.g(),
            pb = self.panel_fill.b(),
            winr = self.window_fill.r(),
            wing = self.window_fill.g(),
            winb = self.window_fill.b(),
            win_round = self.window_rounding,
            ar = self.accent_color.r(),
            ag = self.accent_color.g(),
            ab = self.accent_color.b(),
            bgr = self.widget_bg.r(),
            bgg = self.widget_bg.g(),
            bgb = self.widget_bg.b(),
            hr = self.widget_hovered.r(),
            hg = self.widget_hovered.g(),
            hb = self.widget_hovered.b(),
            font_block = font_block,
        )
    }
}

pub struct ThemeEditorApp {
    pub config: ThemeConfig,
    pub live_preview: bool,
    applied_font_path: Option<String>,
    status_msg: String,
    sample_check: bool,
    sample_slider: f32,
    sample_text: String,
}

impl Default for ThemeEditorApp {
    fn default() -> Self {
        Self {
            config: ThemeConfig::default(),
            live_preview: true,
            applied_font_path: None,
            status_msg: "Adjust colors, load a custom font, or pick a preset to preview live."
                .to_owned(),
            sample_check: true,
            sample_slider: 0.65,
            sample_text: "Sample input field".to_owned(),
        }
    }
}

impl ThemeEditorApp {
    /// Call this at the top of StudioApp::update so the theme & custom font preview live everywhere.
    pub fn apply_if_enabled(&mut self, ctx: &egui::Context) {
        if self.live_preview {
            ctx.set_visuals(self.config.to_visuals());
        } else {
            ctx.set_visuals(egui::Visuals::dark());
        }

        let desired_font = if self.live_preview {
            self.config.custom_font_path.clone()
        } else {
            None
        };

        if desired_font != self.applied_font_path {
            if let Some(ref path) = desired_font {
                match fs::read(path) {
                    Ok(bytes) => {
                        let mut fonts = egui::FontDefinitions::default();
                        fonts
                            .font_data
                            .insert("custom_font".to_owned(), egui::FontData::from_owned(bytes));
                        fonts
                            .families
                            .entry(egui::FontFamily::Proportional)
                            .or_default()
                            .insert(0, "custom_font".to_owned());
                        ctx.set_fonts(fonts);
                        self.applied_font_path = desired_font;
                    }
                    Err(e) => {
                        self.status_msg = format!("Font load failed: {}", e);
                        self.config.custom_font_path = None;
                        self.config.custom_font_file = None;
                        self.applied_font_path = None;
                    }
                }
            } else {
                ctx.set_fonts(egui::FontDefinitions::default());
                self.applied_font_path = None;
            }
        }
    }

    fn rgb_picker(ui: &mut egui::Ui, label: &str, color: &mut egui::Color32) {
        ui.horizontal(|ui| {
            let mut rgb = [color.r(), color.g(), color.b()];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                *color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            }
            ui.label(label);
        });
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let mut generated = self.config.generate_rust_code();

        // Left Panel: Controls & Presets
        egui::SidePanel::left("theme_controls_panel")
            .default_width(300.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Global Visuals");
                    ui.checkbox(&mut self.live_preview, "Live Preview Across Studio");
                    ui.separator();

                    ui.strong("Presets");
                    ui.horizontal(|ui| {
                        let keep_path = self.config.custom_font_path.clone();
                        let keep_file = self.config.custom_font_file.clone();
                        if ui.button("Midnight").clicked() {
                            self.config = ThemeConfig::midnight_dark();
                            self.config.custom_font_path = keep_path;
                            self.config.custom_font_file = keep_file;
                        } else if ui.button("Warm Slate").clicked() {
                            self.config = ThemeConfig::warm_slate();
                            self.config.custom_font_path = keep_path;
                            self.config.custom_font_file = keep_file;
                        } else if ui.button("Clean Light").clicked() {
                            self.config = ThemeConfig::clean_light();
                            self.config.custom_font_path = keep_path;
                            self.config.custom_font_file = keep_file;
                        }
                    });
                    ui.add_space(6.0);

                    ui.checkbox(&mut self.config.dark_mode, "Dark Base Mode");
                    ui.separator();

                    ui.strong("Typography (Custom TTF / OTF)");
                    ui.horizontal(|ui| {
                        if ui.button("🔤 Load Font...").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Fonts", &["ttf", "otf"])
                                .pick_file()
                            {
                                let file_name = path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string();
                                self.config.custom_font_path = Some(path.display().to_string());
                                self.config.custom_font_file = Some(file_name.clone());
                                self.status_msg = format!("Loaded custom font '{}'.", file_name);
                            }
                        }
                        if self.config.custom_font_file.is_some()
                            && ui.button("✕ Reset").clicked()
                        {
                            self.config.custom_font_path = None;
                            self.config.custom_font_file = None;
                            self.status_msg = "Reverted to default egui font.".to_owned();
                        }
                    });
                    if let Some(ref fname) = self.config.custom_font_file {
                        ui.label(egui::RichText::new(format!("Active: {}", fname)).small().monospace());
                    } else {
                        ui.label(egui::RichText::new("Active: Default Proportional").small().italics());
                    }
                    ui.separator();

                    ui.strong("Surface & Accent Colors");
                    Self::rgb_picker(ui, "Panel Background", &mut self.config.panel_fill);
                    Self::rgb_picker(ui, "Window Background", &mut self.config.window_fill);
                    Self::rgb_picker(ui, "Accent / Selection", &mut self.config.accent_color);
                    Self::rgb_picker(ui, "Widget Fill", &mut self.config.widget_bg);
                    Self::rgb_picker(ui, "Widget Hovered", &mut self.config.widget_hovered);
                    Self::rgb_picker(ui, "Border / Stroke", &mut self.config.stroke_color);

                    ui.separator();
                    ui.strong("Geometry");
                    ui.add(
                        egui::Slider::new(&mut self.config.window_rounding, 0.0..=20.0)
                            .text("Window Rounding")
                            .suffix(" px"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.config.widget_rounding, 0.0..=16.0)
                            .text("Widget Rounding")
                            .suffix(" px"),
                    );
                    ui.add(
                        egui::Slider::new(&mut self.config.stroke_width, 0.0..=3.0)
                            .step_by(0.5)
                            .text("Border Width")
                            .suffix(" px"),
                    );

                    ui.separator();
                    ui.strong("Live Widget Sample");
                    ui.group(|ui| {
                        ui.checkbox(&mut self.sample_check, "Sample Toggle");
                        ui.add(egui::Slider::new(&mut self.sample_slider, 0.0..=1.0).text("Level"));
                        ui.text_edit_singleline(&mut self.sample_text);
                        let _ = ui.button("Primary Action");
                    });
                });
            });

        // Center Panel: Generated theme.rs Preview & Export
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Exported src/theme.rs");
                ui.separator();

                if ui.button("📋 Copy Code").clicked() {
                    ctx.copy_text(generated.clone());
                    self.status_msg = "Copied apply_theme(ctx) to clipboard.".to_owned();
                }

                if ui.button("💾 Save as theme.rs...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("theme.rs")
                        .add_filter("Rust Source", &["rs"])
                        .save_file()
                    {
                        match fs::write(&path, &generated) {
                            Ok(_) => {
                                self.status_msg = format!("Saved theme to {}", path.display());
                            }
                            Err(err) => {
                                self.status_msg = format!("Failed to save: {}", err);
                            }
                        }
                    }
                }
            });

            ui.label(egui::RichText::new(&self.status_msg).italics());
            ui.separator();

            egui::ScrollArea::both().show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut generated)
                        .code_editor()
                        .desired_width(f32::INFINITY),
                );
            });
        });
    }
}
