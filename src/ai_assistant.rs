use crate::external_modules::{external_modules_dir, parse_external_module};
use crate::model::sanitize_ident;
use eframe::egui;
use serde_json::json;
use std::fs;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AiProvider {
    OpenAiCompatible,
    Gemini,
}

pub enum AiAction {
    SavedMiniModule(String),
    ApplyUiLayout(String),
}

pub struct AiAssistantPanel {
    pub open: bool,
    pub provider: AiProvider,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub prompt: String,
    pub module_name: String,
    pub response_code: String,
    pub status: String,
    in_flight: Option<Receiver<Result<String, String>>>,
}

impl Default for AiAssistantPanel {
    fn default() -> Self {
        Self {
            open: false,
            provider: AiProvider::OpenAiCompatible,
            endpoint: "http://localhost:11434/v1/chat/completions".to_owned(),
            model: "qwen2.5-coder".to_owned(),
            api_key: String::new(),
            prompt: String::new(),
            module_name: "ai_custom_module".to_owned(),
            response_code: String::new(),
            status: "Describe a complex widget or MiniModule to generate.".to_owned(),
            in_flight: None,
        }
    }
}

impl AiAssistantPanel {
    pub fn prefill_compiler_error(&mut self, error_log: &str) {
        self.open = true;
        self.prompt = format!(
            "Fix the following Rust compiler error(s) in our generated egui project:\n\n{}",
            error_log
        );
        self.status = "Loaded compiler errors from Build & Run Console. Click ⚡ Generate Code."
            .to_owned();
    }

    fn send_request(&mut self, ctx: &egui::Context, context_code: &str) {
        if self.prompt.trim().is_empty() || self.in_flight.is_some() {
            return;
        }

        let provider = self.provider;
        let endpoint = self.endpoint.clone();
        let model = self.model.clone();
        let api_key = if self.api_key.trim().is_empty() && provider == AiProvider::Gemini {
            std::env::var("GEMINI_API_KEY").unwrap_or_default()
        } else {
            self.api_key.clone()
        };
        let user_prompt = self.prompt.clone();
        let context_snapshot = context_code.to_owned();
        let ctx_clone = ctx.clone();

        let (tx, rx) = mpsc::channel();
        self.in_flight = Some(rx);
        self.status = "Thinking...".to_owned();

        thread::spawn(move || {
            let system_prompt = "You are a Rust and egui 0.29 expert. \
                Return complete, compiling Rust code in a single ```rust code block with minimal commentary. \
                Do NOT claim you already edited files on disk; the user will click 'Apply to ui_layout.rs' or 'Save as MiniModule'. \
                DataBus / MiniModule architecture:\n\
                - `pub struct DataBus { pub bools: HashMap<String, bool>, pub floats: HashMap<String, f32>, pub strings: HashMap<String, String>, pub usizes: HashMap<String, usize>, pub events: Vec<String> }`\n\
                - `pub trait MiniModule { fn name(&self) -> &'static str; fn update(&mut self, bus: &mut DataBus); }`\n\
                Use `use super::{DataBus, MiniModule};` when writing a MiniModule. \
                When updating `src/ui_layout.rs`, return the complete `pub fn render_ui(ctx: &egui::Context, bus: &mut DataBus)` file, keeping `egui::ScrollArea::both()` and updating `ui.allocate_space(...)` to cover any new elements so shrinking the window never cuts off content.";

            let full_user_msg = format!(
                "Current project context (src/ui_layout.rs):\n```rust\n{}\n```\n\nRequest:\n{}",
                context_snapshot, user_prompt
            );

            let result = match provider {
                AiProvider::OpenAiCompatible => {
                    let body = json!({
                        "model": model.trim(),
                        "messages": [
                            { "role": "system", "content": system_prompt },
                            { "role": "user", "content": full_user_msg }
                        ],
                        "temperature": 0.2
                    });
                    post_json_curl(endpoint.trim(), &api_key, false, &body).and_then(|val| {
                        if let Some(msg) = val["error"]["message"].as_str() {
                            return Err(format!("API error: {}", msg));
                        }
                        val["choices"][0]["message"]["content"]
                            .as_str()
                            .map(|s| s.to_owned())
                            .ok_or_else(|| {
                                format!("Unexpected OpenAI response format: {}", val)
                            })
                    })
                }
                AiProvider::Gemini => {
                    let clean_key: String = api_key
                        .chars()
                        .filter(|c| !c.is_whitespace() && !c.is_control())
                        .collect();
                    let clean_model: String = model
                        .chars()
                        .filter(|c| !c.is_whitespace() && !c.is_control())
                        .collect();
                    if clean_key.is_empty() {
                        Err("Set a Gemini API Key (or GEMINI_API_KEY env var).".to_owned())
                    } else if clean_model.is_empty() {
                        Err("Select or enter a Gemini model name.".to_owned())
                    } else {
                        let url = format!(
                            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                            clean_model
                        );
                        let body = json!({
                            "system_instruction": {
                                "parts": [{ "text": system_prompt }]
                            },
                            "contents": [{
                                "role": "user",
                                "parts": [{ "text": full_user_msg }]
                            }],
                            "generationConfig": {
                                "temperature": 0.2,
                                "maxOutputTokens": 8192
                            }
                        });
                        post_json_curl(&url, &clean_key, true, &body).and_then(|val| {
                            if let Some(msg) = val["error"]["message"].as_str() {
                                return Err(format!("Gemini API error: {}", msg));
                            }
                            let candidate = &val["candidates"][0];
                            let parts = candidate["content"]["parts"]
                                .as_array()
                                .ok_or_else(|| {
                                    format!("Unexpected Gemini response format: {}", val)
                                })?;
                            let mut combined = String::new();
                            for part in parts {
                                // Skip internal thinking parts if present
                                if part["thought"].as_bool() == Some(true) {
                                    continue;
                                }
                                if let Some(t) = part["text"].as_str() {
                                    combined.push_str(t);
                                }
                            }
                            if combined.trim().is_empty() {
                                return Err(format!("Gemini returned empty text: {}", val));
                            }
                            if candidate["finishReason"].as_str() == Some("MAX_TOKENS") {
                                combined.push_str("\n// [Note: Output hit maxOutputTokens limit]");
                            }
                            Ok(combined)
                        })
                    }
                }
            };

            let _ = tx.send(result);
            ctx_clone.request_repaint();
        });
    }

    fn save_as_minimodule(&mut self) -> Option<AiAction> {
        let code = extract_rust_code(&self.response_code);
        if code.trim().is_empty() {
            self.status = "No code to save yet.".to_owned();
            return None;
        }

        let id = sanitize_ident(&self.module_name);
        let dir = external_modules_dir();
        if let Err(e) = fs::create_dir_all(&dir) {
            self.status = format!("Failed to create modules_lib/: {}", e);
            return None;
        }

        let path = dir.join(format!("{}.rs", id));
        if let Err(e) = fs::write(&path, &code) {
            self.status = format!("Failed to write {}: {}", path.display(), e);
            return None;
        }

        match parse_external_module(&path) {
            Ok(spec) => {
                self.status = format!(
                    "Saved MiniModule '{}' to {} ({} events, {} string keys).",
                    spec.struct_name,
                    path.display(),
                    spec.event_keys.len(),
                    spec.string_keys.len()
                );
                Some(AiAction::SavedMiniModule(spec.id))
            }
            Err(e) => {
                self.status = format!("Saved file, but parse failed: {}", e);
                None
            }
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, active_code_context: &str) -> Option<AiAction> {
        let mut action = None;

        // Poll background thread without blocking the UI
        if let Some(rx) = &self.in_flight {
            if let Ok(result) = rx.try_recv() {
                match result {
                    Ok(text) => {
                        self.response_code = text;
                        self.status =
                            "Ready. Review the code below before copying or saving as a MiniModule."
                                .to_owned();
                    }
                    Err(err) => {
                        self.status = err;
                    }
                }
                self.in_flight = None;
            }
        }

        if !self.open {
            return None;
        }

        let mut is_open = self.open;
        egui::Window::new("✨ AI Code Assistant")
            .open(&mut is_open)
            .default_width(560.0)
            .default_height(540.0)
            .resizable(true)
            .show(ctx, |ui| {
                egui::CollapsingHeader::new("API Settings")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Provider:");
                            if ui
                                .selectable_value(
                                    &mut self.provider,
                                    AiProvider::OpenAiCompatible,
                                    "OpenAI / Ollama",
                                )
                                .clicked()
                                && self.model.starts_with("gemini-")
                            {
                                self.model = "qwen2.5-coder".to_owned();
                            }
                            if ui
                                .selectable_value(
                                    &mut self.provider,
                                    AiProvider::Gemini,
                                    "Google Gemini",
                                )
                                .clicked()
                                && !self.model.starts_with("gemini-")
                            {
                                self.model = "gemini-4-hydrogen".to_owned();
                            }
                        });

                        ui.horizontal_wrapped(|ui| {
                            ui.label("Presets:");
                            if ui.small_button("Ollama Local").clicked() {
                                self.provider = AiProvider::OpenAiCompatible;
                                self.endpoint =
                                    "http://localhost:11434/v1/chat/completions".to_owned();
                                self.model = "qwen2.5-coder".to_owned();
                            }
                            if ui.small_button("Gemini 4 Hydrogen").clicked() {
                                self.provider = AiProvider::Gemini;
                                self.model = "gemini-4-hydrogen".to_owned();
                            }
                            if ui.small_button("Gemini 4 Carbon").clicked() {
                                self.provider = AiProvider::Gemini;
                                self.model = "gemini-4-carbon".to_owned();
                            }
                            if ui.small_button("Gemini 3.8 Flash").clicked() {
                                self.provider = AiProvider::Gemini;
                                self.model = "gemini-3.8-flash".to_owned();
                            }
                            if ui.small_button("OpenAI").clicked() {
                                self.provider = AiProvider::OpenAiCompatible;
                                self.endpoint =
                                    "https://api.openai.com/v1/chat/completions".to_owned();
                                self.model = "gpt-4o-mini".to_owned();
                            }
                        });

                        if self.provider == AiProvider::OpenAiCompatible {
                            ui.horizontal(|ui| {
                                ui.label("Endpoint:");
                                let out = egui::TextEdit::singleline(&mut self.endpoint).show(ui);
                                attach_text_context_menu(ui, &out, &mut self.endpoint, true);
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.label("Model:");
                            let out = egui::TextEdit::singleline(&mut self.model)
                                .desired_width(210.0)
                                .show(ui);
                            attach_text_context_menu(ui, &out, &mut self.model, true);
                            let model_choices: &[(&str, &str)] = match self.provider {
                                AiProvider::Gemini => &[
                                    ("gemini-4-hydrogen", "Gemini 4 Hydrogen (Fast Coding)"),
                                    ("gemini-4-argon", "Gemini 4 Argon (Efficient Reasoning)"),
                                    ("gemini-4-neon", "Gemini 4 Neon (Fast Frontier)"),
                                    ("gemini-4-carbon", "Gemini 4 Carbon (Strongest Reasoning)"),
                                    ("gemini-3.8-flash", "Gemini 3.8 Flash (Flash Coding)"),
                                    ("gemini-3.5-flash-lite", "Gemini 3.5 Flash-Lite (Lightweight)"),
                                ],
                                AiProvider::OpenAiCompatible => &[
                                    ("qwen2.5-coder", "qwen2.5-coder (Ollama)"),
                                    ("gpt-4o-mini", "gpt-4o-mini (OpenAI)"),
                                    ("gpt-4o", "gpt-4o (OpenAI)"),
                                    ("o3-mini", "o3-mini (OpenAI)"),
                                ],
                            };
                            egui::ComboBox::from_id_salt("ai_model_picker")
                                .selected_text("▾ Models")
                                .width(92.0)
                                .show_ui(ui, |ui| {
                                    for &(id, label) in model_choices {
                                        if ui.selectable_label(self.model == id, label).clicked() {
                                            self.model = id.to_owned();
                                        }
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("API Key:");
                            let out = egui::TextEdit::singleline(&mut self.api_key)
                                .password(true)
                                .show(ui);
                            attach_text_context_menu(ui, &out, &mut self.api_key, true);
                        });
                    });

                ui.separator();
                ui.label("What would you like to add, generate, or fix?");
                let prompt_out = egui::TextEdit::multiline(&mut self.prompt)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                attach_text_context_menu(ui, &prompt_out, &mut self.prompt, true);

                ui.horizontal_wrapped(|ui| {
                    let busy = self.in_flight.is_some();
                    if ui
                        .add_enabled(!busy, egui::Button::new("⚡ Generate Code"))
                        .clicked()
                    {
                        self.send_request(ctx, active_code_context);
                    }
                    if busy {
                        ui.spinner();
                    }
                    if ui.button("📋 Copy").clicked() && !self.response_code.is_empty() {
                        ctx.copy_text(extract_rust_code(&self.response_code));
                        self.status = "Copied Rust code to clipboard.".to_owned();
                    }
                    if ui
                        .add_enabled(
                            !self.response_code.trim().is_empty(),
                            egui::Button::new("📥 Apply & Run ui_layout.rs"),
                        )
                        .on_hover_text(
                            "Write the generated Rust code directly to src/ui_layout.rs and launch the app",
                        )
                        .clicked()
                    {
                        let code = extract_rust_code(&self.response_code);
                        if !code.trim().is_empty() {
                            action = Some(AiAction::ApplyUiLayout(code));
                            self.status = "Applied generated code to src/ui_layout.rs.".to_owned();
                        }
                    }
                    ui.separator();
                    ui.label("Module:");
                    let mod_out = egui::TextEdit::singleline(&mut self.module_name)
                        .desired_width(120.0)
                        .show(ui);
                    attach_text_context_menu(ui, &mod_out, &mut self.module_name, true);
                    if ui
                        .add_enabled(
                            !self.response_code.trim().is_empty(),
                            egui::Button::new("💾 Save as MiniModule"),
                        )
                        .clicked()
                    {
                        action = self.save_as_minimodule();
                    }
                });

                ui.label(egui::RichText::new(&self.status).italics());
                ui.separator();

                egui::ScrollArea::both().show(ui, |ui| {
                    let code_out = egui::TextEdit::multiline(&mut self.response_code)
                        .code_editor()
                        .desired_rows(14)
                        .desired_width(f32::INFINITY)
                        .show(ui);
                    attach_text_context_menu(ui, &code_out, &mut self.response_code, true);
                });
            });

        self.open = is_open;
        action
    }
}

fn post_json_curl(
    url: &str,
    api_key: &str,
    is_gemini: bool,
    body: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let payload = serde_json::to_string(body).map_err(|e| format!("Serialize error: {}", e))?;

    // Write payload to a temp file so macOS libcurl 8.7.1 has an exact Content-Length
    // (piping via `--data-binary @-` over HTTP/2 can trigger `curl: (43)` on macOS).
    let tmp_path = std::env::temp_dir().join(format!(
        "egui_studio_ai_req_{}.json",
        std::process::id()
    ));
    fs::write(&tmp_path, payload.as_bytes())
        .map_err(|e| format!("Failed writing temp request body: {}", e))?;

    let clean_key: String = api_key
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect();

    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "--http1.1",
        "-X",
        "POST",
        "--max-time",
        "60",
        "-H",
        "Content-Type: application/json",
    ]);

    if !clean_key.is_empty() {
        if is_gemini {
            cmd.args(["-H", &format!("x-goog-api-key: {}", clean_key)]);
        } else {
            cmd.args(["-H", &format!("Authorization: Bearer {}", clean_key)]);
        }
    }

    let data_arg = format!("@{}", tmp_path.display());
    cmd.args(["--data-binary", &data_arg, url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run curl: {}", e));
    let _ = fs::remove_file(&tmp_path);
    let output = output?;

    if !output.status.success() {
        return Err(format!(
            "HTTP request failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .map_err(|e| format!("JSON parse error: {}", e))
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Attaches a native-style right-click context menu (Cut, Copy, Paste, Select All)
/// to any `egui::TextEdit` output, complementing native left-drag text selection.
pub fn attach_text_context_menu(
    ui: &egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    text: &mut String,
    allow_edit: bool,
) {
    let ctx = ui.ctx().clone();
    let id = output.response.id;
    let cursor_range = output.cursor_range;
    let mut state = output.state.clone();

    output.response.context_menu(|ui| {
        let sel_bounds = cursor_range.map(|r| {
            let [lo, hi] = r.sorted_cursors();
            (lo.ccursor.index, hi.ccursor.index)
        });
        let has_selection = sel_bounds.is_some_and(|(lo, hi)| hi > lo);

        if allow_edit {
            if ui
                .add_enabled(has_selection, egui::Button::new("Cut"))
                .clicked()
            {
                if let Some((lo, hi)) = sel_bounds {
                    let b_lo = char_to_byte_idx(text, lo);
                    let b_hi = char_to_byte_idx(text, hi);
                    let selected = text[b_lo..b_hi].to_owned();
                    ctx.copy_text(selected.clone());
                    if let Ok(mut cb) = arboard::Clipboard::new() {
                        let _ = cb.set_text(selected);
                    }
                    text.replace_range(b_lo..b_hi, "");
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(lo),
                    )));
                    state.clone().store(&ctx, id);
                    ctx.memory_mut(|m| m.request_focus(id));
                }
                ui.close_menu();
            }
        }

        if ui.button("Copy").clicked() {
            let copied = if let Some((lo, hi)) = sel_bounds.filter(|(lo, hi)| hi > lo) {
                let b_lo = char_to_byte_idx(text, lo);
                let b_hi = char_to_byte_idx(text, hi);
                text[b_lo..b_hi].to_owned()
            } else {
                text.clone()
            };
            ctx.copy_text(copied.clone());
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set_text(copied);
            }
            ui.close_menu();
        }

        if allow_edit && ui.button("Paste").clicked() {
            if let Ok(mut cb) = arboard::Clipboard::new() {
                if let Ok(clip) = cb.get_text() {
                    let clip_chars = clip.chars().count();
                    let (lo, hi) = sel_bounds.unwrap_or_else(|| {
                        let end = text.chars().count();
                        (end, end)
                    });
                    let b_lo = char_to_byte_idx(text, lo);
                    let b_hi = char_to_byte_idx(text, hi);
                    text.replace_range(b_lo..b_hi, &clip);
                    let new_pos = lo + clip_chars;
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(new_pos),
                    )));
                    state.clone().store(&ctx, id);
                    ctx.memory_mut(|m| m.request_focus(id));
                }
            }
            ui.close_menu();
        }

        ui.separator();

        if ui.button("Select All").clicked() {
            let len = text.chars().count();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(len),
            )));
            state.store(&ctx, id);
            ctx.memory_mut(|m| m.request_focus(id));
            ui.close_menu();
        }
    });
}

fn extract_rust_code(raw: &str) -> String {
    if let Some(start) = raw.find("```rust") {
        let rest = &raw[start + 7..];
        if let Some(end) = rest.find("```") {
            return rest[..end].trim().to_owned();
        }
    }
    if let Some(start) = raw.find("```") {
        let rest = &raw[start + 3..];
        let rest = rest.strip_prefix('\n').unwrap_or(rest);
        if let Some(end) = rest.find("```") {
            return rest[..end].trim().to_owned();
        }
    }
    raw.trim().to_owned()
}
