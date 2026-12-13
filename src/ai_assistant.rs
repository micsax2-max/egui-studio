use crate::aiep_engine::{AppScene, StudioAiepEngine};
use crate::external_modules::{external_modules_dir, parse_external_module};
use crate::model::sanitize_ident;
use aiep_core::{AiEngine, InspectRequest, RenderOptions};
use eframe::egui;
use serde_json::{json, Value};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AiProvider {
    LocalGemmaAiep,
    OpenAiCompatible,
    Gemini,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LocalLlmRunner {
    MlxLmCli,
    LocalHttpServer,
}

pub enum AiAction {
    SavedMiniModule(String),
    ApplyUiLayout(String),
    ApplyAiepState {
        engine: StudioAiepEngine,
        summary: String,
    },
}

enum InFlightResult {
    Code(Result<String, String>),
    Aiep(Result<AiepTurnOutcome, String>),
}

struct AiepTurnOutcome {
    engine: StudioAiepEngine,
    log: String,
    summary: String,
}

fn detect_local_gemma_model() -> String {
    let rel = Path::new("model/gemma-4-E2B-it-MLX-4bit");
    if rel.is_dir() {
        return rel.display().to_string();
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("model/gemma-4-E2B-it-MLX-4bit");
    if manifest.is_dir() {
        return manifest.display().to_string();
    }
    "model/gemma-4-E2B-it-MLX-4bit".to_owned()
}

fn detect_local_python_bin() -> String {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let home = std::env::var("HOME").unwrap_or_default();
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(".venv/bin/mlx_lm.generate"),
        PathBuf::from(".venv/bin/python3"),
        manifest_dir.join(".venv/bin/mlx_lm.generate"),
        manifest_dir.join(".venv/bin/python3"),
        PathBuf::from("venv/bin/mlx_lm.generate"),
        PathBuf::from("venv/bin/python3"),
        manifest_dir.join("venv/bin/mlx_lm.generate"),
        manifest_dir.join("venv/bin/python3"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(".venv/bin/mlx_lm.generate"));
            candidates.push(dir.join(".venv/bin/python3"));
        }
    }
    candidates.extend([
        PathBuf::from("/opt/homebrew/bin/mlx_lm.generate"),
        PathBuf::from("/opt/homebrew/bin/mlx_lm"),
        PathBuf::from("/usr/local/bin/mlx_lm.generate"),
        PathBuf::from("/usr/local/bin/mlx_lm"),
    ]);
    if !home.is_empty() {
        let h = PathBuf::from(&home);
        candidates.extend([
            h.join(".local/bin/mlx_lm.generate"),
            h.join(".local/bin/mlx_lm"),
            h.join(".venv/bin/python3"),
            h.join("mlx-env/bin/python3"),
            h.join("mlx/bin/python3"),
            h.join("venv/bin/python3"),
        ]);
    }
    candidates.push(PathBuf::from("/opt/homebrew/bin/python3"));
    candidates.push(PathBuf::from("/usr/local/bin/python3"));

    for c in candidates {
        if c.is_file() {
            return c.display().to_string();
        }
    }
    "python3".to_owned()
}

pub struct AiAssistantPanel {
    pub open: bool,
    pub provider: AiProvider,
    pub local_runner: LocalLlmRunner,
    pub local_model_dir: String,
    pub local_python_bin: String,
    pub local_http_endpoint: String,
    pub local_http_model: String,
    pub endpoint: String,
    pub model: String,
    pub api_key: String,
    pub prompt: String,
    pub module_name: String,
    pub response_code: String,
    pub status: String,
    in_flight: Option<Receiver<InFlightResult>>,
}

impl Default for AiAssistantPanel {
    fn default() -> Self {
        Self {
            open: false,
            provider: AiProvider::LocalGemmaAiep,
            local_runner: LocalLlmRunner::LocalHttpServer,
            local_model_dir: detect_local_gemma_model(),
            local_python_bin: detect_local_python_bin(),
            local_http_endpoint: "http://127.0.0.1:1234/v1/chat/completions".to_owned(),
            local_http_model: "local-model".to_owned(),
            endpoint: "http://localhost:11434/v1/chat/completions".to_owned(),
            model: "qwen2.5-coder".to_owned(),
            api_key: String::new(),
            prompt: String::new(),
            module_name: "ai_custom_module".to_owned(),
            response_code: String::new(),
            status: "Local Gemma-4 E2B (AIEP) ready — describe a UI change to edit the canvas live."
                .to_owned(),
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
                AiProvider::LocalGemmaAiep => {
                    Err("Use the AIEP closed loop for Local Gemma-4.".to_owned())
                }
            };

            let _ = tx.send(InFlightResult::Code(result));
            ctx_clone.request_repaint();
        });
    }

    /// Runs a closed-loop AIEP session against the local Gemma-4 E2B model on a background thread:
    /// 1. System prompt = compact `StudioAiepEngine::schema()`
    /// 2. User turn = goal + compact `InspectEnvelope` (no full Rust files)
    /// 3. Executes returned JSON via `aiep_core::pipe::run_pipe_io` / `render_scene`
    /// 4. If parse error or `InspectEnvelope.warnings` is non-empty, runs at most 2 repair turns.
    fn send_aiep_request(&mut self, ctx: &egui::Context, mut engine: StudioAiepEngine) {
        if self.prompt.trim().is_empty() || self.in_flight.is_some() {
            return;
        }
        let goal = self.prompt.clone();
        let runner = self.local_runner;
        let model_arg = match runner {
            LocalLlmRunner::MlxLmCli => self.local_model_dir.clone(),
            LocalLlmRunner::LocalHttpServer => self.local_http_model.clone(),
        };
        let python_bin = self.local_python_bin.clone();
        let http_endpoint = self.local_http_endpoint.clone();
        let ctx_clone = ctx.clone();

        let (tx, rx) = mpsc::channel();
        self.in_flight = Some(rx);
        self.status = "Running Local Gemma-4 E2B AIEP loop...".to_owned();

        thread::spawn(move || {
            let result = run_gemma_aiep_closed_loop(
                &mut engine,
                &goal,
                runner,
                &model_arg,
                &python_bin,
                &http_endpoint,
            )
            .map(|(log, summary)| AiepTurnOutcome {
                engine,
                log,
                summary,
            });
            let _ = tx.send(InFlightResult::Aiep(result));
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

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        active_code_context: &str,
        aiep_snapshot: &StudioAiepEngine,
    ) -> Option<AiAction> {
        let mut action = None;

        // Poll background thread without blocking the UI
        if let Some(rx) = &self.in_flight {
            if let Ok(result) = rx.try_recv() {
                match result {
                    InFlightResult::Code(Ok(text)) => {
                        self.response_code = text;
                        self.status =
                            "Ready. Review the code below before copying or saving as a MiniModule."
                                .to_owned();
                    }
                    InFlightResult::Code(Err(err)) => {
                        self.status = err;
                    }
                    InFlightResult::Aiep(Ok(outcome)) => {
                        self.response_code = outcome.log;
                        self.status = format!("AIEP applied: {}", outcome.summary);
                        action = Some(AiAction::ApplyAiepState {
                            engine: outcome.engine,
                            summary: outcome.summary,
                        });
                    }
                    InFlightResult::Aiep(Err(err)) => {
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
            .default_width(580.0)
            .default_height(560.0)
            .resizable(true)
            .show(ctx, |ui| {
                egui::CollapsingHeader::new("API & Local Model Settings")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Provider:");
                            ui.selectable_value(
                                &mut self.provider,
                                AiProvider::LocalGemmaAiep,
                                "Local Gemma-4 (AIEP)",
                            );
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

                        if self.provider == AiProvider::LocalGemmaAiep {
                            ui.horizontal(|ui| {
                                ui.label("Runner:");
                                ui.selectable_value(
                                    &mut self.local_runner,
                                    LocalLlmRunner::LocalHttpServer,
                                    "LM Studio / Local Server",
                                );
                                ui.selectable_value(
                                    &mut self.local_runner,
                                    LocalLlmRunner::MlxLmCli,
                                    "MLX-LM CLI",
                                );
                            });
                            if self.local_runner == LocalLlmRunner::LocalHttpServer {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Presets:");
                                    if ui.small_button("LM Studio (:1234)").clicked() {
                                        self.local_http_endpoint =
                                            "http://127.0.0.1:1234/v1/chat/completions".to_owned();
                                        self.local_http_model = "local-model".to_owned();
                                    }
                                    if ui.small_button("Ollama (:11434)").clicked() {
                                        self.local_http_endpoint =
                                            "http://127.0.0.1:11434/v1/chat/completions".to_owned();
                                        self.local_http_model = "gemma4:e2b".to_owned();
                                    }
                                    if ui.small_button("MLX Server (:8080)").clicked() {
                                        self.local_http_endpoint =
                                            "http://127.0.0.1:8080/v1/chat/completions".to_owned();
                                        self.local_http_model = "default_model".to_owned();
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Server URL:");
                                    let out =
                                        egui::TextEdit::singleline(&mut self.local_http_endpoint)
                                            .desired_width(275.0)
                                            .show(ui);
                                    attach_text_context_menu(
                                        ui,
                                        &out,
                                        &mut self.local_http_endpoint,
                                        true,
                                    );
                                    if ui
                                        .small_button("Detect Model")
                                        .on_hover_text(
                                            "Query /v1/models on your running LM Studio / local server",
                                        )
                                        .clicked()
                                    {
                                        match fetch_first_local_model(&self.local_http_endpoint) {
                                            Ok(id) => {
                                                self.local_http_model = id.clone();
                                                self.status =
                                                    format!("Detected loaded model: {id}");
                                            }
                                            Err(err) => {
                                                self.status = err;
                                            }
                                        }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Model ID:");
                                    let out =
                                        egui::TextEdit::singleline(&mut self.local_http_model)
                                            .desired_width(260.0)
                                            .show(ui);
                                    attach_text_context_menu(
                                        ui,
                                        &out,
                                        &mut self.local_http_model,
                                        true,
                                    );
                                });
                            } else {
                                ui.horizontal(|ui| {
                                    ui.label("Model Dir:");
                                    let out = egui::TextEdit::singleline(&mut self.local_model_dir)
                                        .desired_width(280.0)
                                        .show(ui);
                                    attach_text_context_menu(
                                        ui,
                                        &out,
                                        &mut self.local_model_dir,
                                        true,
                                    );
                                    if ui.small_button("Browse...").clicked() {
                                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                            self.local_model_dir = dir.display().to_string();
                                        }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Python / MLX Bin:");
                                    let out =
                                        egui::TextEdit::singleline(&mut self.local_python_bin)
                                            .desired_width(220.0)
                                            .show(ui);
                                    attach_text_context_menu(
                                        ui,
                                        &out,
                                        &mut self.local_python_bin,
                                        true,
                                    );
                                    if ui.small_button("Browse...").clicked() {
                                        if let Some(file) = rfd::FileDialog::new().pick_file() {
                                            self.local_python_bin = file.display().to_string();
                                        }
                                    }
                                });
                                let exists = Path::new(&self.local_model_dir).is_dir();
                                let msg = if exists {
                                    format!("Model folder found: {}", self.local_model_dir)
                                } else {
                                    format!("Model folder not found: {}", self.local_model_dir)
                                };
                                ui.label(egui::RichText::new(msg).small().italics());
                            }
                        } else {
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
                                    _ => &[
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
                        }
                    });

                ui.separator();
                let prompt_hint = if self.provider == AiProvider::LocalGemmaAiep {
                    "Describe a UI edit for Gemma-4 E2B (e.g. 'Add a green Start button at x=24, y=380' or 'Switch to emerald_night theme'):"
                } else {
                    "What would you like to add, generate, or fix?"
                };
                ui.label(prompt_hint);
                let prompt_out = egui::TextEdit::multiline(&mut self.prompt)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .show(ui);
                attach_text_context_menu(ui, &prompt_out, &mut self.prompt, true);

                ui.horizontal_wrapped(|ui| {
                    let busy = self.in_flight.is_some();
                    if self.provider == AiProvider::LocalGemmaAiep {
                        if ui
                            .add_enabled(!busy, egui::Button::new("⚡ Run Gemma-4 (AIEP)"))
                            .on_hover_text(
                                "Send goal + compact InspectEnvelope to local Gemma-4 E2B and apply AIEP JSON live on canvas",
                            )
                            .clicked()
                        {
                            self.send_aiep_request(ctx, aiep_snapshot.clone());
                        }
                        if ui
                            .add_enabled(
                                !self.response_code.trim().is_empty(),
                                egui::Button::new("▶ Apply AIEP JSON"),
                            )
                            .on_hover_text("Execute the JSON command/scene in the box below directly via AIEP pipe")
                            .clicked()
                        {
                            let mut eng = aiep_snapshot.clone();
                            match execute_aiep_json(&mut eng, &self.response_code) {
                                Ok(env) => {
                                    let summary = format!(
                                        "{} nodes, {} warning(s)",
                                        env.nodes.len(),
                                        env.warnings.len()
                                    );
                                    self.status = format!("Applied AIEP JSON: {}", summary);
                                    action = Some(AiAction::ApplyAiepState {
                                        engine: eng,
                                        summary,
                                    });
                                }
                                Err(err) => {
                                    self.status = format!("AIEP JSON error: {}", err);
                                }
                            }
                        }
                    } else if ui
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
                        self.status = "Copied to clipboard.".to_owned();
                    }
                    if self.provider != AiProvider::LocalGemmaAiep {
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
        "180",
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

fn extract_json_object(raw: &str) -> Result<String, String> {
    let stripped = if let Some(s) = raw.find("```json") {
        let rest = &raw[s + 7..];
        rest.find("```").map(|e| rest[..e].trim()).unwrap_or(rest.trim())
    } else if let Some(s) = raw.find("```") {
        let rest = &raw[s + 3..];
        let rest = rest.strip_prefix('\n').unwrap_or(rest);
        rest.find("```").map(|e| rest[..e].trim()).unwrap_or(rest.trim())
    } else {
        raw.trim()
    };

    let start = stripped
        .find('{')
        .ok_or_else(|| "Model did not return a JSON object.".to_owned())?;
    let end = stripped
        .rfind('}')
        .ok_or_else(|| "Incomplete JSON object in model output.".to_owned())?;
    if end < start {
        return Err("Malformed JSON braces in model output.".to_owned());
    }
    Ok(stripped[start..=end].to_owned())
}

/// Executes one AIEP JSON object (either a `{"cmd": ...}` pipe command or a full `AppScene`)
/// against `engine` and returns the resulting `InspectEnvelope`.
fn execute_aiep_json(
    engine: &mut StudioAiepEngine,
    raw: &str,
) -> Result<aiep_core::InspectEnvelope, String> {
    let json_str = extract_json_object(raw)?;
    let val: Value =
        serde_json::from_str(&json_str).map_err(|e| format!("Invalid JSON: {e}"))?;

    if val.get("cmd").is_some() {
        // Run through AIEP's standard NDJSON pipe protocol
        let compact = serde_json::to_string(&val).map_err(|e| e.to_string())?;
        let line = format!("{compact}\n");
        let mut out = Vec::new();
        aiep_core::pipe::run_pipe_io(engine, Cursor::new(line.as_bytes()), &mut out)
            .map_err(|e| format!("AIEP pipe error: {e}"))?;
        let resp_str = String::from_utf8(out).map_err(|e| e.to_string())?;
        let resp: Value = serde_json::from_str(resp_str.trim())
            .map_err(|e| format!("AIEP pipe parse error: {e}"))?;
        if resp.get("ok") != Some(&Value::Bool(true)) {
            let msg = resp
                .pointer("/error/message")
                .and_then(|v| v.as_str())
                .unwrap_or("AIEP command rejected");
            return Err(msg.to_owned());
        }
        engine
            .inspect(&InspectRequest::default())
            .map_err(|e| format!("inspect failed: {e}"))
    } else if val.get("widgets").is_some() {
        let scene: AppScene =
            serde_json::from_value(val).map_err(|e| format!("Invalid AppScene JSON: {e}"))?;
        engine
            .render_scene(scene, &RenderOptions::default())
            .map_err(|e| format!("render_scene failed: {e}"))
    } else {
        Err("JSON must be either a Command ({\"cmd\": ...}) or a Scene ({\"widgets\": [...]})".to_owned())
    }
}

fn fetch_first_local_model(chat_endpoint: &str) -> Result<String, String> {
    let models_url = if let Some(idx) = chat_endpoint.find("/v1/") {
        format!("{}/v1/models", &chat_endpoint[..idx])
    } else {
        "http://127.0.0.1:1234/v1/models".to_owned()
    };
    let output = Command::new("curl")
        .args(["-sS", "--http1.1", "--max-time", "5", &models_url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Failed to query {models_url}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not reach {models_url} — make sure LM Studio's Local Server is started."
        ));
    }
    let val: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Invalid /v1/models JSON: {e}"))?;
    val["data"][0]["id"]
        .as_str()
        .map(|s| s.to_owned())
        .ok_or_else(|| "No model currently loaded in LM Studio.".to_owned())
}

fn call_local_gemma(
    runner: LocalLlmRunner,
    model_dir: &str,
    python_bin: &str,
    http_endpoint: &str,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String, String> {
    match runner {
        LocalLlmRunner::LocalHttpServer => {
            let body = json!({
                "model": model_dir,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ],
                "temperature": 0.1,
                "max_tokens": 1024
            });
            post_json_curl(http_endpoint.trim(), "", false, &body).and_then(|val| {
                if let Some(msg) = val["error"]["message"].as_str() {
                    return Err(format!("Local server error: {msg}"));
                }
                let content = val["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or("");
                if content.trim().is_empty() {
                    let reason = val["choices"][0]["finish_reason"]
                        .as_str()
                        .unwrap_or("unknown");
                    if reason == "length" {
                        return Err(
                            "Model ran out of max_tokens while thinking (content was empty). \
                             Tip: disable Thinking in LM Studio or increase context/max_tokens."
                                .to_owned(),
                        );
                    }
                    return Err(format!("Local server returned empty content: {val}"));
                }
                Ok(content.to_owned())
            })
        }
        LocalLlmRunner::MlxLmCli => {
            if !Path::new(model_dir).is_dir() {
                return Err(format!(
                    "Local model directory not found: {model_dir}. Check API & Local Model Settings."
                ));
            }
            let combined_prompt = format!("{user_prompt}\nReturn ONLY one JSON object.");
            let bin = python_bin.trim();
            let bin_name = Path::new(bin)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(bin);

            let run_with_prefix = |prefix: &[&str]| -> Result<std::process::Output, String> {
                let mut cmd = Command::new(bin);
                cmd.env("HF_HUB_OFFLINE", "1")
                    .env("TRANSFORMERS_OFFLINE", "1")
                    .env("PYTHONWARNINGS", "ignore")
                    .args(prefix)
                    .args([
                        "--model",
                        model_dir,
                        "--system-prompt",
                        system_prompt,
                        "--prompt",
                        &combined_prompt,
                        "--max-tokens",
                        "512",
                        "--temp",
                        "0.1",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                cmd.output()
                    .map_err(|e| format!("Failed to launch `{bin}`: {e}"))
            };

            let output = if bin_name == "mlx_lm.generate" {
                run_with_prefix(&[])?
            } else if bin_name == "mlx_lm" {
                run_with_prefix(&["generate"])?
            } else {
                // Modern mlx-lm uses `python3 -m mlx_lm generate`; older versions used `python3 -m mlx_lm.generate`
                let first = run_with_prefix(&["-m", "mlx_lm", "generate"])?;
                if first.status.success() {
                    first
                } else {
                    let err1 = String::from_utf8_lossy(&first.stderr);
                    if err1.contains("No module named")
                        || err1.contains("Error finding module specification")
                        || err1.contains("unrecognized arguments")
                    {
                        let second = run_with_prefix(&["-m", "mlx_lm.generate"])?;
                        if second.status.success() {
                            second
                        } else {
                            let err2 = String::from_utf8_lossy(&second.stderr);
                            if err2.contains("No module named")
                                || err2.contains("Error finding module specification")
                            {
                                return Err(format!(
                                    "`mlx_lm` is not installed in `{bin}`.\n\
                                     Fix options:\n\
                                     1) Click 'Browse...' next to Python / MLX Bin and select your venv's python3 or mlx_lm.generate\n\
                                     2) Install it: `pip3 install mlx-lm`\n\
                                     3) Or switch Runner to 'Local HTTP Server' (e.g. mlx_lm.server / LM Studio / Ollama)"
                                ));
                            }
                            return Err(format!("MLX-LM failed ({}): {}", second.status, err2.trim()));
                        }
                    } else {
                        return Err(format!("MLX-LM failed ({}): {}", first.status, err1.trim()));
                    }
                }
            };

            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(format!("MLX-LM failed ({}): {}", output.status, err.trim()));
            }
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        }
    }
}

/// Closed-loop AIEP agent: sends compact `schema()` + `InspectEnvelope` to Gemma-4 E2B,
/// executes over AIEP pipe, and caps self-repair to at most 2 retries if warnings/errors occur.
fn run_gemma_aiep_closed_loop(
    engine: &mut StudioAiepEngine,
    goal: &str,
    runner: LocalLlmRunner,
    model_dir: &str,
    python_bin: &str,
    http_endpoint: &str,
) -> Result<(String, String), String> {
    let schema = engine.schema();
    let initial_env = engine
        .inspect(&InspectRequest::default())
        .map_err(|e| format!("inspect failed: {e}"))?;
    let compact_nodes: Vec<Value> = initial_env
        .nodes
        .iter()
        .map(|n| {
            json!({
                "id": n.id,
                "kind": n.kind,
                "label": n.metrics["label"],
                "bounds": n.bounds,
            })
        })
        .collect();
    let initial_json = serde_json::to_string(&json!({
        "summary": initial_env.summary,
        "nodes": compact_nodes,
        "warnings": initial_env.warnings,
    }))
    .unwrap_or_default();

    let mut turn_prompt = format!(
        "Goal: {goal}\nState: {initial_json}\nBe brief. Output ONLY ONE valid AIEP JSON object."
    );
    let mut trace = String::new();
    let max_attempts = 3usize; // 1 initial + up to 2 repair attempts

    for attempt in 1..=max_attempts {
        let raw = call_local_gemma(
            runner,
            model_dir,
            python_bin,
            http_endpoint,
            schema,
            &turn_prompt,
        )?;

        match execute_aiep_json(engine, &raw) {
            Ok(env) => {
                let cmd_clean = extract_json_object(&raw).unwrap_or_else(|_| raw.trim().to_owned());
                trace.push_str(&format!("// Turn {attempt} command:\n{cmd_clean}\n"));
                if env.warnings.is_empty() || attempt == max_attempts {
                    let env_pretty = serde_json::to_string_pretty(&env).unwrap_or_default();
                    trace.push_str(&format!("\n// InspectEnvelope:\n{env_pretty}\n"));
                    let summary = format!(
                        "{} nodes, {} warning(s) ({} turn{})",
                        env.nodes.len(),
                        env.warnings.len(),
                        attempt,
                        if attempt == 1 { "" } else { "s" }
                    );
                    return Ok((trace, summary));
                }
                // Feed ONLY the warnings + compact envelope back for bounded self-repair
                let warn_list = env.warnings.join("; ");
                let compact_env = serde_json::to_string(&env).unwrap_or_default();
                turn_prompt = format!(
                    "Repair warnings from previous command: {warn_list}\nLatest InspectEnvelope:\n{compact_env}\nReturn ONE AIEP JSON command to fix the warning."
                );
            }
            Err(err) => {
                trace.push_str(&format!("// Turn {attempt} error: {err}\n"));
                if attempt == max_attempts {
                    return Err(format!("AIEP loop failed after {max_attempts} turns: {err}"));
                }
                turn_prompt = format!(
                    "Previous output failed AIEP validation: {err}\nGoal: {goal}\nReturn ONLY one valid JSON object matching the schema."
                );
            }
        }
    }
    Err("AIEP closed loop ended unexpectedly.".to_owned())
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
