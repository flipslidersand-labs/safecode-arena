//! 共通 LLM HTTP クライアント。
//!
//! `llm.rs`（レビュー）と `generator.rs`（候補生成）が共有する
//! Claude / Ollama への HTTP 呼び出し基盤。
//! 環境変数の読み取りと JSON の送受信のみ担当し、プロンプト構築・レスポンス解析は
//! 各モジュールに委ねる。

use std::time::Duration;

use ureq::http::Response;
use ureq::Body;

/// LLM バックエンドの種別。
/// `SAFECODE_LLM_BACKEND` 環境変数で切り替える（未設定時は `Claude`）。
/// 第三のバックエンド追加時に compiler がマッチ漏れを検出できる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BackendKind {
    Ollama,
    Claude,
}

impl BackendKind {
    /// 環境変数からバックエンドを決定する。
    pub(crate) fn from_env() -> Self {
        match std::env::var("SAFECODE_LLM_BACKEND")
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "ollama" => BackendKind::Ollama,
            _ => BackendKind::Claude,
        }
    }
}

/// JSON を POST する。
///
/// ureq 3 の既定は 2 系と異なるため、2 系の挙動に合わせて設定する。
/// - 環境変数のプロキシは使わない（3 系は既定で `HTTP_PROXY` 等を読む）
/// - リダイレクトは 4 回まで（2 系の `redirects = 5` は 4 回追従して 5 回目でエラー）
/// - 接続タイムアウトは 30 秒、`timeout` は応答本文の読み取りまでを含む全体の上限
/// - 4xx/5xx は `Error::StatusCode`（3 系の既定 `http_status_as_error`）
/// - POST への 307/308 は再送せず `Error::RedirectFailed`（2 系は 3xx の応答を返していた）
fn send_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &serde_json::Value,
    timeout: Duration,
) -> Result<Response<Body>, ureq::Error> {
    let mut req = ureq::post(url)
        .config()
        .proxy(None)
        .max_redirects(4)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_global(Some(timeout))
        .build()
        .header("content-type", "application/json");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    req.send_json(body)
}

/// 応答本文を JSON として読む。
///
/// 3 系の `Body::read_json` は 10 MiB で打ち切るため、2 系の `into_json`
/// と同じく上限なしで読む。
fn read_json(resp: Response<Body>) -> Option<serde_json::Value> {
    resp.into_body().into_with_config().read_json().ok()
}

/// Claude (Anthropic Messages API) にテキストを送信し、応答テキストを返す。
///
/// - `max_tokens`: 応答の最大トークン数。レビューは 256、候補生成は 4096 が目安。
/// - `ANTHROPIC_API_KEY` が未設定の場合 `None` を返す。
/// - HTTP 5xx を受け取った場合、1 秒待機して 1 回リトライする。
pub(crate) fn post_claude(prompt: &str, max_tokens: u32, timeout: Duration) -> Option<String> {
    let api_key = std::env::var("ANTHROPIC_API_KEY").ok()?;
    let model = std::env::var("ANTHROPIC_MODEL")
        .unwrap_or_else(|_| "claude-haiku-4-5-20251001".to_string());
    let body = serde_json::json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": [{"role": "user", "content": prompt}]
    });
    let headers = [
        ("x-api-key", api_key.as_str()),
        ("anthropic-version", "2023-06-01"),
    ];
    let send = || {
        send_json(
            "https://api.anthropic.com/v1/messages",
            &headers,
            &body,
            timeout,
        )
    };
    let json = read_json(retry_once(send)?)?;
    json["content"][0]["text"].as_str().map(|s| s.to_string())
}

/// Ollama `/api/generate` に JSON フォーマット指定でテキストを送信する（レビュー用）。
///
/// - HTTP 5xx を受け取った場合、1 秒待機して 1 回リトライする。
pub(crate) fn post_ollama_json(prompt: &str, timeout: Duration) -> Option<String> {
    post_ollama_inner(prompt, true, timeout)
}

/// Ollama `/api/generate` に自由形式テキストとして送信する（候補生成用）。
///
/// - HTTP 5xx を受け取った場合、1 秒待機して 1 回リトライする。
pub(crate) fn post_ollama_text(prompt: &str, timeout: Duration) -> Option<String> {
    post_ollama_inner(prompt, false, timeout)
}

/// Ollama `/api/generate` の URL を組み立てる（host 末尾の `/` は除去）。
fn ollama_generate_url(host: &str) -> String {
    let host = host.trim_end_matches('/');
    format!("{host}/api/generate")
}

/// Ollama `/api/generate` のリクエストボディを組み立てる。
fn ollama_body(model: &str, prompt: &str, format_json: bool) -> serde_json::Value {
    let mut body = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false,
    });
    if format_json {
        body["format"] = serde_json::json!("json");
    }
    body
}

fn post_ollama_inner(prompt: &str, format_json: bool, timeout: Duration) -> Option<String> {
    let host =
        std::env::var("OLLAMA_HOST").unwrap_or_else(|_| "http://localhost:11434".to_string());
    let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "qwen2.5-coder:7b".to_string());
    let body = ollama_body(&model, prompt, format_json);
    let url = ollama_generate_url(&host);
    let send = || send_json(&url, &[], &body, timeout);
    let json = read_json(retry_once(send)?)?;
    json["response"].as_str().map(|s| s.to_string())
}

/// HTTP 5xx 時に 1 秒待機して 1 回リトライする。
/// 成功または 4xx/ネットワークエラー時はそのまま返す。
/// HTTP 5xx 時に 1 秒待機して 1 回リトライする。
/// 成功または 4xx/ネットワークエラー時はそのまま返す。
// ureq::Error は 272 bytes だが内部ヘルパーのため boxing を避け lint を抑制する。
fn retry_once<T, F>(f: F) -> Option<T>
where
    F: Fn() -> Result<T, ureq::Error>,
{
    retry_once_with_delay(f, Duration::from_secs(1))
}

/// `retry_once` の本体。待機時間を注入可能にしてテストで短縮する。
fn retry_once_with_delay<T, F>(f: F, delay: Duration) -> Option<T>
where
    F: Fn() -> Result<T, ureq::Error>,
{
    match f() {
        Ok(r) => Some(r),
        Err(ureq::Error::StatusCode(code)) if code >= 500 => {
            eprintln!("[llm_client] HTTP {code} — retrying after 1s");
            std::thread::sleep(delay);
            match f() {
                Ok(r) => Some(r),
                Err(e) => {
                    eprintln!("[llm_client] retry failed: {e}");
                    None
                }
            }
        }
        Err(e) => {
            eprintln!("[llm_client] request failed: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::Mutex;

    /// 環境変数を触るテストの直列化用。
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    const NO_DELAY: Duration = Duration::from_millis(0);

    fn with_backend_env(value: Option<&str>) -> BackendKind {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = std::env::var("SAFECODE_LLM_BACKEND").ok();
        match value {
            Some(v) => std::env::set_var("SAFECODE_LLM_BACKEND", v),
            None => std::env::remove_var("SAFECODE_LLM_BACKEND"),
        }
        let kind = BackendKind::from_env();
        match prev {
            Some(v) => std::env::set_var("SAFECODE_LLM_BACKEND", v),
            None => std::env::remove_var("SAFECODE_LLM_BACKEND"),
        }
        kind
    }

    fn status(code: u16) -> Result<(), ureq::Error> {
        if code >= 400 {
            Err(ureq::Error::StatusCode(code))
        } else {
            Ok(())
        }
    }

    #[test]
    fn from_env_unset_is_claude() {
        assert_eq!(with_backend_env(None), BackendKind::Claude);
    }

    #[test]
    fn from_env_ollama_case_insensitive() {
        assert_eq!(with_backend_env(Some("ollama")), BackendKind::Ollama);
        assert_eq!(with_backend_env(Some("OLLAMA")), BackendKind::Ollama);
        assert_eq!(with_backend_env(Some("Ollama")), BackendKind::Ollama);
    }

    #[test]
    fn from_env_unknown_or_empty_is_claude() {
        assert_eq!(with_backend_env(Some("gpt")), BackendKind::Claude);
        assert_eq!(with_backend_env(Some("")), BackendKind::Claude);
        assert_eq!(with_backend_env(Some("claude")), BackendKind::Claude);
    }

    #[test]
    fn retry_success_calls_once() {
        let n = Cell::new(0u32);
        let r = retry_once_with_delay(
            || {
                n.set(n.get() + 1);
                status(200)
            },
            NO_DELAY,
        );
        assert!(r.is_some());
        assert_eq!(n.get(), 1);
    }

    #[test]
    fn retry_5xx_then_success_calls_twice() {
        let n = Cell::new(0u32);
        let r = retry_once_with_delay(
            || {
                n.set(n.get() + 1);
                if n.get() == 1 {
                    status(503)
                } else {
                    status(200)
                }
            },
            NO_DELAY,
        );
        assert!(r.is_some());
        assert_eq!(n.get(), 2);
    }

    #[test]
    fn retry_5xx_twice_returns_none_after_two_calls() {
        let n = Cell::new(0u32);
        let r = retry_once_with_delay(
            || {
                n.set(n.get() + 1);
                status(503)
            },
            NO_DELAY,
        );
        assert!(r.is_none());
        assert_eq!(n.get(), 2);
    }

    #[test]
    fn retry_boundary_500_retries_499_does_not() {
        let n = Cell::new(0u32);
        let _ = retry_once_with_delay(
            || {
                n.set(n.get() + 1);
                status(500)
            },
            NO_DELAY,
        );
        assert_eq!(n.get(), 2);

        n.set(0);
        let _ = retry_once_with_delay(
            || {
                n.set(n.get() + 1);
                status(499)
            },
            NO_DELAY,
        );
        assert_eq!(n.get(), 1);
    }

    #[test]
    fn retry_4xx_is_not_retried() {
        for code in [400u16, 401, 404, 429] {
            let n = Cell::new(0u32);
            let r = retry_once_with_delay(
                || {
                    n.set(n.get() + 1);
                    status(code)
                },
                NO_DELAY,
            );
            assert!(r.is_none(), "code {code}");
            assert_eq!(n.get(), 1, "code {code}");
        }
    }

    #[test]
    fn retry_network_error_is_not_retried() {
        let n = Cell::new(0u32);
        let r = retry_once_with_delay(
            || {
                n.set(n.get() + 1);
                Err::<(), _>(ureq::Error::from(std::io::Error::other("boom")))
            },
            NO_DELAY,
        );
        assert!(r.is_none());
        assert_eq!(n.get(), 1);
    }

    /// ローカルで 1 接続だけ受け、`response` を返すサーバー。
    fn serve_once(response: Vec<u8>, delay: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // リクエストを読み切ってから返す（未読のまま閉じると RST になる）。
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut len = 0;
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                line.clear();
            }
            reader.read_exact(&mut vec![0; len]).unwrap();
            std::thread::sleep(delay);
            let _ = stream.write_all(&response);
        });
        url
    }

    fn http(status_line: &str, extra: &str, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status_line}\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    fn post(url: &str, timeout: Duration) -> Result<Response<Body>, ureq::Error> {
        send_json(url, &[], &serde_json::json!({}), timeout)
    }

    const TIMEOUT: Duration = Duration::from_secs(10);

    #[test]
    fn send_4xx_and_5xx_are_status_errors() {
        for (line, code) in [("404 Not Found", 404), ("503 Unavailable", 503)] {
            let url = serve_once(http(line, "", "{}"), NO_DELAY);
            let err = post(&url, TIMEOUT).unwrap_err();
            assert!(matches!(err, ureq::Error::StatusCode(c) if c == code));
        }
    }

    #[test]
    fn send_timeout_covers_waiting_for_response() {
        let url = serve_once(http("200 OK", "", "{}"), Duration::from_secs(5));
        let err = post(&url, Duration::from_millis(200)).unwrap_err();
        assert!(matches!(err, ureq::Error::Timeout(_)), "{err:?}");
    }

    #[test]
    fn send_does_not_resend_post_on_307() {
        let url = serve_once(
            http("307 Temporary Redirect", "location: /next\r\n", "{}"),
            NO_DELAY,
        );
        // 2 系は 307 の応答をそのまま返し、3 系はエラーにする。どちらも再送しない。
        let err = post(&url, TIMEOUT).unwrap_err();
        assert!(matches!(err, ureq::Error::RedirectFailed), "{err:?}");
    }

    #[test]
    fn read_json_has_no_10mib_limit() {
        let text = "a".repeat(11 * 1024 * 1024);
        let body = format!("{{\"response\":\"{text}\"}}");
        let url = serve_once(http("200 OK", "", &body), NO_DELAY);
        let json = read_json(post(&url, TIMEOUT).unwrap()).unwrap();
        assert_eq!(json["response"].as_str().map(str::len), Some(text.len()));
    }

    #[test]
    fn ollama_url_strips_trailing_slashes() {
        assert_eq!(
            ollama_generate_url("http://h:11434/"),
            "http://h:11434/api/generate"
        );
        assert_eq!(
            ollama_generate_url("http://h:11434"),
            "http://h:11434/api/generate"
        );
        // trim_end_matches は連続する `/` もすべて除去する
        assert_eq!(
            ollama_generate_url("http://h:11434//"),
            "http://h:11434/api/generate"
        );
    }

    #[test]
    fn ollama_body_json_format_sets_format() {
        let b = ollama_body("m", "p", true);
        assert_eq!(b["format"], "json");
        assert_eq!(b["model"], "m");
        assert_eq!(b["prompt"], "p");
        assert_eq!(b["stream"], false);
    }

    #[test]
    fn ollama_body_text_has_no_format() {
        let b = ollama_body("m", "p", false);
        assert!(b.get("format").is_none());
        assert_eq!(b["stream"], false);
    }
}
