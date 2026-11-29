use eframe::egui;
use image::{Rgba, RgbaImage};
use std::fs;
use std::path::PathBuf;

pub const DEFAULT_ICON_NAMES: [[&str; 6]; 4] = [
    ["move_up", "move_down", "delete", "duplicate", "nav_bar", "footer_bar"],
    ["side_panel", "window", "grid_12", "split_view", "row", "col"],
    ["scroll", "collapsing", "heading", "button", "switch", "text_input"],
    ["code_editor", "slider", "combo", "image", "list_view", "canvas"],
];

pub struct IconSlicerApp {
    sprite_path: Option<PathBuf>,
    output_dir: PathBuf,
    loaded_image: Option<RgbaImage>,
    preview_texture: Option<egui::TextureHandle>,
    cols: u32,
    rows: u32,
    target_size: u32,
    bg_threshold: f32,
    export_light_variant: bool,
    status: String,
}

impl Default for IconSlicerApp {
    fn default() -> Self {
        Self {
            sprite_path: None,
            output_dir: PathBuf::from("assets/icons"),
            loaded_image: None,
            preview_texture: None,
            cols: 6,
            rows: 4,
            target_size: 32,
            bg_threshold: 55.0,
            export_light_variant: true,
            status: "Load a sprite sheet to preview the slice grid.".to_owned(),
        }
    }
}

impl IconSlicerApp {
    fn load_sprite(&mut self, ctx: &egui::Context, path: PathBuf) {
        match image::open(&path) {
            Ok(dyn_img) => {
                let rgba = dyn_img.to_rgba8();
                let (w, h) = rgba.dimensions();
                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                let tex = ctx.load_texture(
                    "sprite_preview",
                    color_image,
                    egui::TextureOptions::LINEAR,
                );
                self.status = format!("Loaded {} ({}×{} px)", path.display(), w, h);
                self.sprite_path = Some(path);
                self.loaded_image = Some(rgba);
                self.preview_texture = Some(tex);
            }
            Err(e) => {
                self.status = format!("Failed to open image: {}", e);
            }
        }
    }

    fn slice_and_export(&mut self) -> bool {
        let Some(img) = &self.loaded_image else {
            self.status = "No sprite sheet loaded.".to_owned();
            return false;
        };

        let cols = self.cols.max(1);
        let rows = self.rows.max(1);
        let (width, height) = img.dimensions();
        let tile_w = width / cols;
        let tile_h = height / rows;

        if tile_w == 0 || tile_h == 0 {
            self.status = "Grid dimensions exceed image size.".to_owned();
            return false;
        }

        let dark_dir = self.output_dir.join("dark");
        let light_dir = self.output_dir.join("light");

        if let Err(e) = fs::create_dir_all(&dark_dir) {
            self.status = format!("Could not create dark/ folder: {}", e);
            return false;
        }
        if self.export_light_variant {
            if let Err(e) = fs::create_dir_all(&light_dir) {
                self.status = format!("Could not create light/ folder: {}", e);
                return false;
            }
        }

        let mut count = 0;

        for r in 0..rows {
            for c in 0..cols {
                let name = if rows == 4 && cols == 6 {
                    DEFAULT_ICON_NAMES[r as usize][c as usize].to_owned()
                } else {
                    format!("icon_{}_{}", r, c)
                };

                let x_start = c * tile_w;
                let y_start = r * tile_h;

                let mut dark_tile = RgbaImage::new(tile_w, tile_h);
                let mut light_tile = RgbaImage::new(tile_w, tile_h);

                for y in 0..tile_h {
                    for x in 0..tile_w {
                        let Rgba([red, green, blue, alpha]) =
                            *img.get_pixel(x_start + x, y_start + y);
                        let lum =
                            0.2126 * red as f32 + 0.7152 * green as f32 + 0.0722 * blue as f32;

                        if lum < self.bg_threshold {
                            dark_tile.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                            light_tile.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                        } else {
                            // Smooth edge alpha near threshold to reduce jaggedness
                            let edge_alpha =
                                ((lum - self.bg_threshold) / 25.0).clamp(0.0, 1.0);
                            let out_a = (alpha as f32 * edge_alpha) as u8;

                            dark_tile.put_pixel(x, y, Rgba([red, green, blue, out_a]));
                            if self.export_light_variant {
                                // Recolor to charcoal (#2E3440) for light-mode themes
                                light_tile.put_pixel(x, y, Rgba([0x2E, 0x34, 0x40, out_a]));
                            }
                        }
                    }
                }

                let dark_resized = image::imageops::resize(
                    &dark_tile,
                    self.target_size,
                    self.target_size,
                    image::imageops::FilterType::Lanczos3,
                );
                if let Err(e) = dark_resized.save(dark_dir.join(format!("{}.png", name))) {
                    self.status = format!("Error saving {}.png: {}", name, e);
                    return false;
                }

                if self.export_light_variant {
                    let light_resized = image::imageops::resize(
                        &light_tile,
                        self.target_size,
                        self.target_size,
                        image::imageops::FilterType::Lanczos3,
                    );
                    if let Err(e) = light_resized.save(light_dir.join(format!("{}.png", name))) {
                        self.status = format!("Error saving light/{}.png: {}", name, e);
                        return false;
                    }
                }

                count += 1;
            }
        }

        self.status = if self.export_light_variant {
            format!(
                "Exported {} icons to {}/dark and {}/light (Hierarchy icons refreshed!)",
                count,
                self.output_dir.display(),
                self.output_dir.display()
            )
        } else {
            format!(
                "Exported {} icons to {}/dark (Hierarchy icons refreshed!)",
                count,
                self.output_dir.display()
            )
        };
        true
    }

    /// Renders Icon Sprite Slicer mode. Returns `true` when new icons were exported
    /// so StudioApp can refresh Design Mode's Hierarchy icon textures immediately.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        let mut exported = false;

        egui::SidePanel::left("slicer_controls")
            .default_width(270.0)
            .show(ctx, |ui| {
                ui.heading("Icon Sprite Slicer");
                ui.separator();

                if ui.button("Open Sprite Sheet...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                    {
                        self.load_sprite(ctx, path);
                    }
                }

                if let Some(path) = &self.sprite_path {
                    ui.label(
                        egui::RichText::new(
                            path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("Loaded"),
                        )
                        .small()
                        .monospace(),
                    );
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Output Folder...").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.output_dir = dir;
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(self.output_dir.display().to_string())
                        .small()
                        .monospace(),
                );

                ui.separator();
                ui.strong("Grid & Output");
                ui.add(egui::Slider::new(&mut self.cols, 1..=12).text("Columns"));
                ui.add(egui::Slider::new(&mut self.rows, 1..=12).text("Rows"));
                ui.add(
                    egui::Slider::new(&mut self.target_size, 16..=128)
                        .text("Icon Size")
                        .suffix(" px"),
                );

                ui.separator();
                ui.strong("Background Removal");
                ui.add(
                    egui::Slider::new(&mut self.bg_threshold, 10.0..=150.0)
                        .text("Luminance Cutoff"),
                );
                ui.checkbox(
                    &mut self.export_light_variant,
                    "Also export Light Mode (#2E3440)",
                );

                ui.separator();
                let ready = self.loaded_image.is_some();
                if ui
                    .add_enabled(ready, egui::Button::new("Slice & Export PNGs"))
                    .clicked()
                {
                    exported = self.slice_and_export();
                }

                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.status).italics());
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let Some(tex) = &self.preview_texture else {
                ui.centered_and_justified(|ui| {
                    ui.label("Click 'Open Sprite Sheet...' to preview your 6×4 icon slice grid.");
                });
                return;
            };

            let tex_size = tex.size_vec2();
            let avail = ui.available_size();
            let scale = (avail.x / tex_size.x).min(avail.y / tex_size.y).min(1.0);
            let display_size = tex_size * scale;

            ui.centered_and_justified(|ui| {
                let response = ui.add(egui::Image::new((tex.id(), display_size)));
                let rect = response.rect;
                let painter = ui.painter();
                let line_stroke =
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(88, 166, 255));

                // Draw outer border
                painter.rect_stroke(rect, 0.0, line_stroke);

                // Draw vertical slice lines
                for c in 1..self.cols {
                    let x = rect.left() + rect.width() * (c as f32 / self.cols as f32);
                    painter.line_segment(
                        [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                        line_stroke,
                    );
                }

                // Draw horizontal slice lines
                for r in 1..self.rows {
                    let y = rect.top() + rect.height() * (r as f32 / self.rows as f32);
                    painter.line_segment(
                        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                        line_stroke,
                    );
                }

                // Overlay target icon names when using the standard 6x4 Hierarchy sheet
                if self.rows == 4 && self.cols == 6 {
                    let cell_w = rect.width() / 6.0;
                    let cell_h = rect.height() / 4.0;
                    for r in 0..4 {
                        for c in 0..6 {
                            let label_pos = egui::pos2(
                                rect.left() + c as f32 * cell_w + 4.0,
                                rect.top() + r as f32 * cell_h + 3.0,
                            );
                            painter.text(
                                label_pos,
                                egui::Align2::LEFT_TOP,
                                DEFAULT_ICON_NAMES[r][c],
                                egui::FontId::monospace(10.0),
                                egui::Color32::from_rgba_unmultiplied(180, 220, 255, 210),
                            );
                        }
                    }
                }
            });
        });

        exported
    }
}
