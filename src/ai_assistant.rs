use crate::external_modules::{external_modules_dir, parse_external_module};
use crate::model::sanitize_ident;
use eframe::egui;
use serde_json::json;
use std::fs;
use std::io::Write;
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
                Return clean, compiling Rust code that fits the DataBus / MiniModule architecture:\n\
                - `pub struct DataBus { pub bools: HashMap<String, bool>, pub floats: HashMap<String, f32>, pub strings: HashMap<String, String>, pub usizes: HashMap<String, usize>, pub events: Vec<String> }`\n\
                - `pub trait MiniModule { fn name(&self) -> &'static str; fn update(&mut self, bus: &mut DataBus); }`\n\
                Use `use super::{DataBus, MiniModule};` when writing a MiniModule. \
                Return a single ```rust code block with minimal commentary.";

            let full_user_msg = format!(
                "Current project context (src/ui_layout.rs):\n```rust\n{}\n```\n\nRequest:\n{}",
                context_snapshot, user_prompt
            );

            let result = match provider {
                AiProvider::OpenAiCompatible => {
                    let body = json!({
                        "model": model,
                        "messages": [
                            { "role": "system", "content": system_prompt },
                            { "role": "user", "content": full_user_msg }
                        ],
                        "temperature": 0.2
                    });
                    post_json_curl(&endpoint, &api_key, false, &body).and_then(|val| {
                        val["choices"][0]["message"]["content"]
                            .as_str()
                            .map(|s| s.to_owned())
                            .ok_or_else(|| {
                                format!("Unexpected OpenAI response format: {}", val)
                            })
                    })
                }
                AiProvider::Gemini => {
                    if api_key.trim().is_empty() {
                        Err("Set a Gemini API Key (or GEMINI_API_KEY env var).".to_owned())
                    } else {
                        let url = format!(
                            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                            model.trim()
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
                                "temperature": 0.2
                            }
                        });
                        post_json_curl(&url, &api_key, true, &body).and_then(|val| {
                            val["candidates"][0]["content"]["parts"][0]["text"]
                                .as_str()
                                .map(|s| s.to_owned())
                                .ok_or_else(|| {
                                    format!("Unexpected Gemini response format: {}", val)
                                })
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
                            ui.selectable_value(
                                &mut self.provider,
                                AiProvider::OpenAiCompatible,
                                "OpenAI / Ollama",
                            );
                            ui.selectable_value(
                                &mut self.provider,
                                AiProvider::Gemini,
                                "Google Gemini",
                            );
                        });

                        ui.horizontal(|ui| {
                            ui.label("Presets:");
                            if ui.small_button("Ollama Local").clicked() {
                                self.provider = AiProvider::OpenAiCompatible;
                                self.endpoint =
                                    "http://localhost:11434/v1/chat/completions".to_owned();
                                self.model = "qwen2.5-coder".to_owned();
                            }
                            if ui.small_button("Gemini 2.5 Flash").clicked() {
                                self.provider = AiProvider::Gemini;
                                self.model = "gemini-2.5-flash".to_owned();
                            }
                            if ui.small_button("OpenAI GPT-4o").clicked() {
                                self.provider = AiProvider::OpenAiCompatible;
                                self.endpoint =
                                    "https://api.openai.com/v1/chat/completions".to_owned();
                                self.model = "gpt-4o-mini".to_owned();
                            }
                        });

                        if self.provider == AiProvider::OpenAiCompatible {
                            ui.horizontal(|ui| {
                                ui.label("Endpoint:");
                                ui.text_edit_singleline(&mut self.endpoint);
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.label("Model:");
                            ui.text_edit_singleline(&mut self.model);
                        });
                        ui.horizontal(|ui| {
                            ui.label("API Key:");
                            ui.add(egui::TextEdit::singleline(&mut self.api_key).password(true));
                        });
                    });

                ui.separator();
                ui.label("What would you like to add, generate, or fix?");
                ui.add(
                    egui::TextEdit::multiline(&mut self.prompt)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );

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
                    ui.separator();
                    ui.label("Module:");
                    ui.add(egui::TextEdit::singleline(&mut self.module_name).desired_width(120.0));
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
                    ui.add(
                        egui::TextEdit::multiline(&mut self.response_code)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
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

    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "-X",
        "POST",
        "--max-time",
        "60",
        "-H",
        "Content-Type: application/json",
    ]);

    if !api_key.trim().is_empty() {
        if is_gemini {
            cmd.args(["-H", &format!("x-goog-api-key: {}", api_key.trim())]);
        } else {
            cmd.args(["-H", &format!("Authorization: Bearer {}", api_key.trim())]);
        }
    }

    cmd.args(["--data-binary", "@-", url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn curl: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| format!("Failed writing request body: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Request failed: {}", e))?;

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
