//! AI 연결 방식 한 곳에서 고르기 — OpenRouter(API 키) / Claude·ChatGPT(로컬 구독 로그인).
//! 생성·작성 도우미·PDF 분석은 모두 여기의 `resolve_backend` + `chat`을 거친다.

use rusqlite::OptionalExtension;
use std::path::PathBuf;
use tauri::AppHandle;

use super::ai::extract_response_text;
use super::local_ai::{self, LocalAi};

pub const DEFAULT_OPENROUTER_MODEL: &str = "anthropic/claude-haiku-4-5";
pub const APP_REFERER: &str = "https://github.com/school-record-app";
pub const APP_TITLE: &str = "School Record App";

// 전역 설정(config.db) 키
pub const KEY_PROVIDER: &str = "ai_provider"; // openrouter | claude | codex
const KEY_OPENROUTER_API_KEY: &str = "claude_api_key";
const KEY_OPENROUTER_MODEL: &str = "ai_model";

#[derive(Clone, Debug)]
pub struct ChatMsg {
    pub role: String,
    pub content: String,
}

impl ChatMsg {
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: "user".to_string(), content: content.into() }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: "assistant".to_string(), content: content.into() }
    }
}

#[derive(Clone, Debug)]
pub struct ChatOutput {
    pub text: String,
    pub model: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
}

pub enum Backend {
    OpenRouter {
        api_key: String,
        model: String,
    },
    Local {
        kind: LocalAi,
        exe: PathBuf,
        root: PathBuf,
        model: Option<String>,
        effort: Option<String>,
    },
}

pub fn read_global(conn: &rusqlite::Connection, key: &str) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT config_value FROM APP_CONFIGS WHERE config_key = ?1",
        rusqlite::params![key],
        |row| row.get(0),
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// 로컬 AI별 모델·노력 설정 키 ("claude_cli_model" 등)
pub fn local_key(kind: LocalAi, what: &str) -> String {
    format!("{}_cli_{what}", kind.id())
}

/// 지금 선택된 연결 방식 ("openrouter" | "claude" | "codex")
pub fn current_provider(conn: &rusqlite::Connection) -> Result<String, String> {
    Ok(non_empty(read_global(conn, KEY_PROVIDER)?).unwrap_or_else(|| "openrouter".to_string()))
}

/// 설정을 읽어 실제로 호출할 대상을 정한다. 준비가 안 됐으면 무엇을 해야 하는지 알려 준다.
pub fn resolve_backend(conn: &rusqlite::Connection, app: &AppHandle) -> Result<Backend, String> {
    let provider = current_provider(conn)?;
    if provider == "openrouter" {
        let api_key = read_global(conn, KEY_OPENROUTER_API_KEY)?
            .map(|s| s.chars().filter(|c| !c.is_whitespace()).collect::<String>())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                "API 키가 설정되지 않았습니다. 설정에서 OpenRouter API 키를 입력하거나, Claude·ChatGPT 로그인 연결을 선택해 주세요."
                    .to_string()
            })?;
        let model = non_empty(read_global(conn, KEY_OPENROUTER_MODEL)?)
            .unwrap_or_else(|| DEFAULT_OPENROUTER_MODEL.to_string());
        return Ok(Backend::OpenRouter { api_key, model });
    }

    let kind = LocalAi::parse(&provider)?;
    let root = local_ai::local_ai_root(app)?;
    let exe = local_ai::find_exe(kind).ok_or_else(|| {
        format!(
            "{}가 이 컴퓨터에 설치되어 있지 않습니다. 설정 → AI 연결의 설치 방법을 따라 설치해 주세요.",
            kind.label()
        )
    })?;
    Ok(Backend::Local {
        kind,
        exe,
        root,
        model: non_empty(read_global(conn, &local_key(kind, "model"))?),
        effort: non_empty(read_global(conn, &local_key(kind, "effort"))?),
    })
}

pub async fn chat(backend: &Backend, system: &str, messages: &[ChatMsg]) -> Result<ChatOutput, String> {
    match backend {
        Backend::OpenRouter { api_key, model } => chat_openrouter(api_key, model, system, messages).await,
        Backend::Local { kind, exe, root, model, effort } => {
            local_ai::chat(*kind, exe, root, model, effort, system, messages).await
        }
    }
}

async fn chat_openrouter(
    api_key: &str,
    model: &str,
    system: &str,
    messages: &[ChatMsg],
) -> Result<ChatOutput, String> {
    let mut api_messages = vec![serde_json::json!({ "role": "system", "content": system })];
    for m in messages {
        api_messages.push(serde_json::json!({ "role": m.role, "content": m.content }));
    }
    let body = serde_json::json!({ "model": model, "messages": api_messages });

    let resp = reqwest::Client::new()
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Content-Type", "application/json")
        .header("HTTP-Referer", APP_REFERER)
        .header("X-Title", APP_TITLE)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("API 요청 실패: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("API 오류 {status}: {text}"));
    }

    let json: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let text = extract_response_text(&json)?;

    Ok(ChatOutput {
        text,
        model: json["model"].as_str().unwrap_or(model).to_string(),
        prompt_tokens: json["usage"]["prompt_tokens"].as_i64().unwrap_or(0),
        completion_tokens: json["usage"]["completion_tokens"].as_i64().unwrap_or(0),
        total_tokens: json["usage"]["total_tokens"].as_i64().unwrap_or(0),
    })
}
