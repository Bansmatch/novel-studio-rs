use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AiProvider {
    Gemini,
    OpenAiCompatible,
    Claude,
    Ollama,
    LocalOpenAi,
}

impl Default for AiProvider {
    fn default() -> Self {
        Self::Gemini
    }
}

impl AiProvider {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Gemini => "Google Gemini",
            Self::OpenAiCompatible => "OpenAI / 相容格式 (GPT / DeepSeek)",
            Self::Claude => "Anthropic Claude",
            Self::Ollama => "本機 Ollama（免 Key）",
            Self::LocalOpenAi => "本機 OpenAI 相容（LM Studio / locmodel · 免 Key）",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            Self::Gemini => "gemini-2.5-flash",
            Self::OpenAiCompatible => "gpt-4o-mini",
            Self::Claude => "claude-3-5-sonnet-latest",
            Self::Ollama => "locmodel",
            Self::LocalOpenAi => "locmodel",
        }
    }

    pub fn default_base_url(&self) -> &'static str {
        match self {
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::OpenAiCompatible => "https://api.openai.com/v1",
            Self::Claude => "https://api.anthropic.com",
            Self::Ollama => "http://localhost:11434",
            Self::LocalOpenAi => "http://localhost:1234/v1",
        }
    }

    pub fn needs_api_key(&self) -> bool {
        !matches!(self, Self::Ollama | Self::LocalOpenAi)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiConfig {
    pub provider: AiProvider,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub temperature: f32,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Gemini,
            api_key: String::new(),
            model: AiProvider::Gemini.default_model().to_string(),
            base_url: AiProvider::Gemini.default_base_url().to_string(),
            temperature: 0.75,
        }
    }
}

pub fn config_file_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("novel-studio-rs")
            .join("api_config.json"),
    )
}

pub fn load_api_config() -> ApiConfig {
    let Some(path) = config_file_path() else {
        return ApiConfig::default();
    };
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(cfg) = serde_json::from_str::<ApiConfig>(&raw) {
            return cfg;
        }
    }
    ApiConfig::default()
}

pub fn save_api_config(cfg: &ApiConfig) -> Result<(), String> {
    let path = config_file_path().ok_or_else(|| "無法取得本機設定目錄".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("建立目錄失敗：{e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化失敗：{e}"))?;
    std::fs::write(path, json).map_err(|e| format!("寫入失敗：{e}"))
}

pub fn call_ai(cfg: &ApiConfig, system_context: &str, user_prompt: &str) -> Result<String, String> {
    let model = if cfg.model.trim().is_empty() {
        cfg.provider.default_model().to_string()
    } else {
        cfg.model.trim().to_string()
    };
    let base = if cfg.base_url.trim().is_empty() {
        cfg.provider.default_base_url().trim_end_matches('/').to_string()
    } else {
        cfg.base_url.trim().trim_end_matches('/').to_string()
    };

    match cfg.provider {
        AiProvider::Gemini => {
            if cfg.api_key.trim().is_empty() {
                return Err("請先輸入 Gemini API Key".to_string());
            }
            let url = format!(
                "{base}/v1beta/models/{model}:generateContent?key={}",
                cfg.api_key.trim()
            );
            let combined = if system_context.trim().is_empty() {
                user_prompt.to_string()
            } else {
                format!("{system_context}\n\n---\n\n{user_prompt}")
            };
            let body = serde_json::json!({
                "contents": [{
                    "parts": [{ "text": combined }]
                }],
                "generationConfig": {
                    "temperature": cfg.temperature
                }
            });
            let resp = ureq::post(&url)
                .set("Content-Type", "application/json")
                .send_json(body)
                .map_err(format_ureq_error)?;
            let val: serde_json::Value = resp
                .into_json()
                .map_err(|e| format!("解析 Gemini 回應失敗：{e}"))?;
            val["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| format!("Gemini 回應格式異常：{val}"))
        }
        AiProvider::OpenAiCompatible | AiProvider::LocalOpenAi => {
            if cfg.provider.needs_api_key() && cfg.api_key.trim().is_empty() {
                return Err("請先輸入 API Key".to_string());
            }
            let url = format!("{base}/chat/completions");
            let mut messages = Vec::new();
            if !system_context.trim().is_empty() {
                messages.push(serde_json::json!({
                    "role": "system",
                    "content": system_context
                }));
            }
            messages.push(serde_json::json!({
                "role": "user",
                "content": user_prompt
            }));
            let body = serde_json::json!({
                "model": model,
                "messages": messages,
                "temperature": cfg.temperature
            });
            let mut req = ureq::post(&url).set("Content-Type", "application/json");
            if !cfg.api_key.trim().is_empty() {
                req = req.set("Authorization", &format!("Bearer {}", cfg.api_key.trim()));
            }
            let resp = req.send_json(body).map_err(format_ureq_error)?;
            let val: serde_json::Value = resp
                .into_json()
                .map_err(|e| format!("解析 API 回應失敗：{e}"))?;
            val["choices"][0]["message"]["content"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| format!("API 回應格式異常：{val}"))
        }
        AiProvider::Claude => {
            if cfg.api_key.trim().is_empty() {
                return Err("請先輸入 Anthropic API Key".to_string());
            }
            let url = format!("{base}/v1/messages");
            let body = serde_json::json!({
                "model": model,
                "max_tokens": 4096,
                "temperature": cfg.temperature,
                "system": system_context,
                "messages": [{
                    "role": "user",
                    "content": user_prompt
                }]
            });
            let resp = ureq::post(&url)
                .set("Content-Type", "application/json")
                .set("x-api-key", cfg.api_key.trim())
                .set("anthropic-version", "2023-06-01")
                .send_json(body)
                .map_err(format_ureq_error)?;
            let val: serde_json::Value = resp
                .into_json()
                .map_err(|e| format!("解析 Claude 回應失敗：{e}"))?;
            val["content"][0]["text"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| format!("Claude 回應格式異常：{val}"))
        }
        AiProvider::Ollama => {
            let url = format!("{base}/api/chat");
            let mut messages = Vec::new();
            if !system_context.trim().is_empty() {
                messages.push(serde_json::json!({
                    "role": "system",
                    "content": system_context
                }));
            }
            messages.push(serde_json::json!({
                "role": "user",
                "content": user_prompt
            }));
            let body = serde_json::json!({
                "model": model,
                "stream": false,
                "messages": messages,
                "options": {
                    "temperature": cfg.temperature
                }
            });
            let resp = ureq::post(&url)
                .set("Content-Type", "application/json")
                .send_json(body)
                .map_err(format_ureq_error)?;
            let val: serde_json::Value = resp
                .into_json()
                .map_err(|e| format!("解析 Ollama 回應失敗：{e}"))?;
            val["message"]["content"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| format!("Ollama 回應格式異常：{val}"))
        }
    }
}

fn format_ureq_error(err: ureq::Error) -> String {
    match err {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            format!("HTTP {code} 錯誤：{body}")
        }
        ureq::Error::Transport(t) => format!("網路連線錯誤：{t}"),
    }
}
