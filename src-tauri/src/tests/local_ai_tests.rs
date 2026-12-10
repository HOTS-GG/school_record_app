use crate::commands::ai_backend::ChatMsg;
use crate::commands::local_ai::{
    codex_args, codex_prompt, codex_rejected_options, decode_utf8, flatten_messages, parse_claude_auth, parse_claude_output,
    parse_codex_events, parse_codex_models, parse_version, LocalAi,
};

// ── 인코딩 ────────────────────────────────────────────────

#[test]
fn test_decode_utf8_keeps_korean_and_strips_bom() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend("학급 회의에서 의견을 조율함.".as_bytes());
    assert_eq!(decode_utf8(&bytes, "응답").unwrap(), "학급 회의에서 의견을 조율함.");
}

#[test]
fn test_decode_utf8_rejects_cp949_instead_of_garbling() {
    // "한글"의 CP949 바이트 — UTF-8로는 올바르지 않다. 깨진 글자로 넘기지 말고 오류여야 한다.
    let cp949 = [0xC7, 0xD1, 0xB1, 0xDB];
    let err = decode_utf8(&cp949, "Claude 응답").unwrap_err();
    assert!(err.contains("인코딩"), "{err}");
}

// ── 대화 → 요청 변환 ──────────────────────────────────────

#[test]
fn test_flatten_single_user_message_is_passed_as_is() {
    let msgs = [ChatMsg::user("[작성 대상]\n영역: 자율활동")];
    assert_eq!(flatten_messages(&msgs), "[작성 대상]\n영역: 자율활동");
}

#[test]
fn test_flatten_multi_turn_keeps_order_and_roles() {
    let msgs = [
        ChatMsg::user("초안을 써 주세요"),
        ChatMsg::assistant("학급 회의에 참여함."),
        ChatMsg::user("더 짧게 줄여 주세요"),
    ];
    let flat = flatten_messages(&msgs);
    let first = flat.find("초안을 써 주세요").unwrap();
    let second = flat.find("학급 회의에 참여함.").unwrap();
    let third = flat.find("더 짧게 줄여 주세요").unwrap();
    assert!(first < second && second < third);
    assert!(flat.contains("[도우미]") && flat.contains("[사용자]"));
}

#[test]
fn test_flatten_ignores_system_messages() {
    let msgs = [
        ChatMsg { role: "system".into(), content: "지침".into() },
        ChatMsg::user("질문"),
    ];
    assert_eq!(flatten_messages(&msgs), "질문");
}

#[test]
fn test_codex_prompt_contains_system_and_request() {
    let p = codex_prompt("명사형으로 끝낸다", "자율활동 문장을 써라");
    assert!(p.contains("<지침>\n명사형으로 끝낸다\n</지침>"));
    assert!(p.contains("<요청>\n자율활동 문장을 써라\n</요청>"));
}

// ── Claude 출력 ───────────────────────────────────────────

#[test]
fn test_parse_claude_success() {
    let json = r#"{"type":"result","subtype":"success","is_error":false,"result":"  학급 회의에서 안건을 정리함.  ",
        "usage":{"input_tokens":10,"cache_read_input_tokens":200,"cache_creation_input_tokens":30,"output_tokens":40},
        "modelUsage":{"claude-haiku-4-5":{"outputTokens":3},"claude-sonnet-5":{"outputTokens":40}}}"#;
    let out = parse_claude_output(json, "sonnet").unwrap();
    assert_eq!(out.text, "학급 회의에서 안건을 정리함.");
    assert_eq!(out.prompt_tokens, 240);
    assert_eq!(out.completion_tokens, 40);
    assert_eq!(out.total_tokens, 280);
    assert_eq!(out.model, "claude-sonnet-5");
}

#[test]
fn test_parse_claude_finds_result_after_other_lines() {
    let stdout = "warning: something\n{\"type\":\"system\",\"subtype\":\"init\"}\n{\"type\":\"result\",\"is_error\":false,\"result\":\"응답\"}\n";
    let out = parse_claude_output(stdout, "opus").unwrap();
    assert_eq!(out.text, "응답");
    assert_eq!(out.model, "opus");
}

#[test]
fn test_parse_claude_login_error_is_explained() {
    let json = r#"{"type":"result","subtype":"error","is_error":true,"result":"Invalid API key · Please run /login"}"#;
    let err = parse_claude_output(json, "sonnet").unwrap_err();
    assert!(err.contains("로그인"), "{err}");
}

#[test]
fn test_parse_claude_garbage_is_error() {
    assert!(parse_claude_output("not json at all", "sonnet").is_err());
}

#[test]
fn test_parse_claude_auth_status() {
    let (ok, account, detail) =
        parse_claude_auth(r#"{"loggedIn":true,"authMethod":"claude.ai","email":"t@example.com","subscriptionType":"max"}"#);
    assert!(ok);
    assert_eq!(account.as_deref(), Some("t@example.com"));
    assert_eq!(detail.as_deref(), Some("max"));

    let (ok, account, _) = parse_claude_auth(r#"{"loggedIn":false,"authMethod":"none"}"#);
    assert!(!ok);
    assert!(account.is_none());

    assert!(!parse_claude_auth("Not logged in").0);
}

// ── Codex 출력 ────────────────────────────────────────────

#[test]
fn test_parse_codex_events_usage_and_message() {
    let stdout = concat!(
        "{\"type\":\"thread.started\",\"thread_id\":\"x\"}\n",
        "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"모둠 활동을 이끎.\"}}\n",
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":120,\"cached_input_tokens\":100,\"output_tokens\":15}}\n",
    );
    let ev = parse_codex_events(stdout);
    assert_eq!(ev.prompt_tokens, 120);
    assert_eq!(ev.completion_tokens, 15);
    assert_eq!(ev.last_message.as_deref(), Some("모둠 활동을 이끎."));
    assert!(ev.error.is_none());
}

#[test]
fn test_parse_codex_events_error() {
    let stdout = "{\"type\":\"error\",\"message\":\"usage limit reached\"}\nnot json\n";
    let ev = parse_codex_events(stdout);
    assert_eq!(ev.error.as_deref(), Some("usage limit reached"));
}

#[test]
fn test_parse_codex_models_tolerates_shapes() {
    let wrapped = r#"{"models":[
        {"slug":"gpt-6.2-sol","display_name":"GPT-6.2 Sol","description":"everyday",
         "default_reasoning_level":"medium",
         "supported_reasoning_levels":[{"effort":"low"},{"effort":"medium"},{"effort":"high"}],"visibility":"list"},
        {"slug":"internal-model","visibility":"hide"},
        {"slug":"gpt-6.2-sol","display_name":"dup"}
    ]}"#;
    let models = parse_codex_models(wrapped).unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "gpt-6.2-sol");
    assert_eq!(models[0].label, "GPT-6.2 Sol");
    assert_eq!(models[0].efforts, vec!["low", "medium", "high"]);
    assert_eq!(models[0].default_effort.as_deref(), Some("medium"));

    let bare = r#"[{"id":"gpt-6.1-terra","supported_reasoning_efforts":["low","high"]}]"#;
    let models = parse_codex_models(bare).unwrap();
    assert_eq!(models[0].label, "gpt-6.1-terra");
    assert_eq!(models[0].efforts, vec!["low", "high"]);

    assert!(parse_codex_models("[]").is_none());
    assert!(parse_codex_models("oops").is_none());
}

// ── 기타 ─────────────────────────────────────────────────

#[test]
fn test_parse_version() {
    assert_eq!(parse_version("2.1.341 (Claude Code)").as_deref(), Some("2.1.341"));
    assert_eq!(parse_version("codex-cli 0.175.0").as_deref(), Some("0.175.0"));
    assert!(parse_version("unknown").is_none());
}

#[test]
fn test_local_ai_parse() {
    assert_eq!(LocalAi::parse("claude").unwrap(), LocalAi::Claude);
    assert_eq!(LocalAi::parse("codex").unwrap(), LocalAi::Codex);
    assert!(LocalAi::parse("openrouter").is_err());
}

// ── ChatGPT 호출 인자 ─────────────────────────────────────

#[test]
fn test_codex_args_are_ascii_and_read_prompt_from_stdin() {
    let args = codex_args(true, Some("gpt-6-luna"), Some("model_reasoning_effort=high"));
    // 한글 지침·요청이 명령줄에 실리면 Windows 코드페이지에서 깨질 수 있다
    assert!(args.iter().all(|a| a.is_ascii()));
    assert_eq!(args.first(), Some(&"exec"));
    assert_eq!(args.last(), Some(&"-"));
    assert!(args.windows(2).any(|w| w == ["-m", "gpt-6-luna"]));
    assert!(args.windows(2).any(|w| w == ["-c", "model_reasoning_effort=high"]));
    assert!(args.windows(2).any(|w| w == ["-c", "model_instructions_file=system.txt"]));
    assert!(args.windows(2).any(|w| w == ["--sandbox", "read-only"]));
}

#[test]
fn test_codex_args_fallback_drops_version_specific_options() {
    let args = codex_args(false, None, None);
    assert_eq!(args, vec!["exec", "--skip-git-repo-check", "--sandbox", "read-only", "--json", "-o", "answer.txt", "-"]);
}

#[test]
fn test_codex_rejected_options_detects_only_option_errors() {
    assert!(codex_rejected_options(
        "Error: unknown configuration field `features.shell_tool` for -c/--config."
    ));
    assert!(codex_rejected_options("error: unexpected argument '--ignore-user-config' found"));
    // 모델·한도 오류는 다시 시도해도 같으므로 해당하지 않는다
    assert!(!codex_rejected_options("The 'x' model is not supported when using Codex with a ChatGPT account."));
    assert!(!codex_rejected_options(""));
}

// ── 실물 시험 (평소에는 건너뜀) ────────────────────────────
// 실제 CLI를 내려받고 로그인된 계정으로 호출한다. 네트워크와 구독 사용량이 들므로
// `cargo test live_ -- --ignored --nocapture --test-threads=1` 로만 돌린다.

mod live {
    use crate::commands::ai_backend::ChatMsg;
    use crate::commands::local_ai::{
        catalog_of, chat, find_exe, install, status_of, summarize_pdf_with_claude, LocalAi,
    };
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// 앱이 쓰는 폴더와 같은 곳 — 시험에서 받은 파일을 앱이 그대로 쓴다
    fn root() -> PathBuf {
        let dir = match std::env::var_os("LOCAL_AI_LIVE_ROOT") {
            Some(p) => PathBuf::from(p),
            None => PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA"))
                .join("com.luminousky.school-record-app")
                .join("local-ai"),
        };
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn env_opt(name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }

    async fn install_and_report(kind: LocalAi) {
        let root = root();
        let last = AtomicU64::new(0);
        let progress = move |stage: &str, downloaded: u64, total: u64| {
            let mb = downloaded / (20 * 1024 * 1024);
            if stage != "downloading" || last.swap(mb, Ordering::SeqCst) != mb {
                println!("[{stage}] {downloaded} / {total}");
            }
        };
        install(kind, &root, &progress).await.expect("install");
        println!("exe = {:?}", find_exe(kind, &root));
        println!("{:#?}", status_of(kind, &root).await);
    }

    #[tokio::test]
    #[ignore]
    async fn live_install_claude() {
        install_and_report(LocalAi::Claude).await;
    }

    #[tokio::test]
    #[ignore]
    async fn live_install_codex() {
        install_and_report(LocalAi::Codex).await;
    }

    #[tokio::test]
    #[ignore]
    async fn live_status() {
        let root = root();
        for kind in [LocalAi::Claude, LocalAi::Codex] {
            println!("exe = {:?}", find_exe(kind, &root));
            println!("{:#?}", status_of(kind, &root).await);
            let catalog = catalog_of(kind, &root).await;
            println!("catalog live={} efforts={:?}", catalog.live, catalog.efforts);
            for m in &catalog.models {
                println!("  {} | {} | {} | {:?} | {:?}", m.id, m.label, m.description, m.efforts, m.default_effort);
            }
        }
    }

    async fn chat_once(kind: LocalAi) {
        let root = root();
        let exe = find_exe(kind, &root).expect("not installed");
        let system = "당신은 고등학교 교사의 학교생활기록부 작성을 돕는 조수다. \
                      결과 문장만 출력한다. 문장은 '~함.', '~임.'처럼 명사형으로 끝낸다.";
        let messages = vec![ChatMsg::user(
            "다음 관찰 내용을 한 문장(공백 포함 60자 안팎)으로 다듬어 주세요.\n\
             관찰: 모둠 토의에서 “왜 그럴까?”를 자주 묻고, 친구 의견을 표로 정리함 — 끝까지 책임감 있게 발표 준비를 마침.",
        )];
        let started = std::time::Instant::now();
        let out = chat(kind, &exe, &root, &env_opt("LIVE_MODEL"), &env_opt("LIVE_EFFORT"), system, &messages)
            .await
            .expect("chat");
        println!("--- {} ({} ms) ---", out.model, started.elapsed().as_millis());
        println!("{}", out.text);
        println!("tokens: in {} / out {} / total {}", out.prompt_tokens, out.completion_tokens, out.total_tokens);
        assert!(!out.text.trim().is_empty());
        assert!(out.text.chars().any(|c| ('가'..='힣').contains(&c)), "한글이 없습니다");
        assert!(!out.text.contains('\u{FFFD}'), "깨진 글자가 있습니다");
    }

    #[tokio::test]
    #[ignore]
    async fn live_chat_claude() {
        chat_once(LocalAi::Claude).await;
    }

    #[tokio::test]
    #[ignore]
    async fn live_chat_codex() {
        chat_once(LocalAi::Codex).await;
    }

    #[tokio::test]
    #[ignore]
    async fn live_pdf_claude() {
        let root = root();
        let exe = find_exe(LocalAi::Claude, &root).expect("not installed");
        let pdf = PathBuf::from(std::env::var_os("LIVE_PDF").expect("LIVE_PDF"));
        let out = summarize_pdf_with_claude(
            &exe,
            &root,
            &env_opt("LIVE_MODEL"),
            &env_opt("LIVE_EFFORT"),
            &pdf,
            "이 문서의 핵심 내용을 한국어 세 문장으로 요약해 주세요.",
        )
        .await
        .expect("pdf");
        println!("--- {} ---\n{}", out.model, out.text);
        assert!(!out.text.contains('\u{FFFD}'));
    }
}
