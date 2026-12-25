//! Text-to-speech through the provider the user configured with their own key.
//! Each provider lives in its own file and exposes the same `synthesize` signature.

mod azure;
mod elevenlabs;
mod minimax;
mod openai;
mod plain_text;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::melotts::{MeloTts, SpeakError};

/// How long one attempt may take for a short line. A normal answer arrives in
/// two or three seconds, so an attempt still open after this is stuck, not slow.
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(4);
/// Longer lines take longer to synthesize, so they get this much more per
/// character beyond `SHORT_LINE_CHARS`, up to `ATTEMPT_TIMEOUT_MAX`.
const SHORT_LINE_CHARS: usize = 20;
const EXTRA_TIMEOUT_PER_CHAR: Duration = Duration::from_millis(80);
const ATTEMPT_TIMEOUT_MAX: Duration = Duration::from_secs(8);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Idle connections are dropped quickly: on a lossy route (a provider abroad)
/// a connection kept from the previous line may be dead without either side
/// noticing, and a request sent on it just hangs.
const POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(15);
const TCP_KEEPALIVE: Duration = Duration::from_secs(15);
const MAX_DETAIL_CHARS: usize = 160;
const LOG_SCOPE: &str = "tts";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Minimax,
    Azure,
    Elevenlabs,
    Openai,
    /// Runs on this computer: no key and no address.
    Melotts,
}

impl Provider {
    fn id(self) -> &'static str {
        match self {
            Self::Minimax => "minimax",
            Self::Azure => "azure",
            Self::Elevenlabs => "elevenlabs",
            Self::Openai => "openai",
            Self::Melotts => "melotts",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Site {
    #[default]
    Cn,
    Intl,
}

fn normal_speed() -> f64 {
    1.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsRequest {
    pub provider: Provider,
    pub text: String,
    pub voice: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "normal_speed")]
    pub speed: f64,
    #[serde(default)]
    pub site: Option<Site>,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    /// MiniMax only: a fixed emotion; absent lets the model choose from the text.
    #[serde(default)]
    pub emotion: Option<String>,
    /// MiniMax only: semitone-like steps, -12 to 12.
    #[serde(default)]
    pub pitch: Option<i32>,
    /// MiniMax only: voice colouring applied after synthesis.
    #[serde(default)]
    pub voice_modify: Option<VoiceModify>,
    /// The line split into the streamer's sentence and what viewers wrote.
    /// When present it replaces `text`.
    #[serde(default)]
    pub segments: Option<Vec<plain_text::TextSegment>>,
    /// MiniMax only: how to say certain words.
    #[serde(default)]
    pub pronunciations: Option<Vec<Pronunciation>>,
    /// `text` with the streamer's pauses and sound tags; filled in here, never by the caller.
    #[serde(skip)]
    pub marked_text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Pronunciation {
    pub word: String,
    pub reading: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceModify {
    /// Each from -100 to 100; 0 leaves the voice as it is.
    #[serde(default)]
    pub pitch: i32,
    #[serde(default)]
    pub intensity: i32,
    #[serde(default)]
    pub timbre: i32,
    #[serde(default)]
    pub sound_effect: Option<String>,
}

impl TtsRequest {
    /// The model the user typed, or the provider's default when it is blank.
    fn model_or<'a>(&'a self, fallback: &'a str) -> &'a str {
        non_blank(self.model.as_deref()).unwrap_or(fallback)
    }
}

fn non_blank(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TtsErrorCode {
    NoKey,
    AuthFailed,
    /// No credit left, or a usage limit that will not lift by waiting a moment.
    Quota,
    /// Too many requests just now; the same request works again shortly.
    RateLimited,
    /// The provider refused this one text (flagged content, unreadable characters);
    /// other lines are not affected.
    Rejected,
    /// The voice on this computer is still starting, or is not running.
    NotRunning,
    /// This computer was too busy to finish the line in time.
    TooSlow,
    Network,
    Unexpected,
}

/// Serializes as `{ "code": string, "detail"?: string }`.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct TtsError {
    pub code: TtsErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The provider's own status number, for the log only: it says what went
    /// wrong without repeating any text.
    #[serde(skip)]
    pub server_code: Option<i64>,
}

impl TtsError {
    fn new(code: TtsErrorCode) -> Self {
        Self { code, detail: None, server_code: None }
    }

    fn unexpected(detail: &str) -> Self {
        Self { code: TtsErrorCode::Unexpected, detail: short_detail(detail), server_code: None }
    }

    fn with_server_code(self, server_code: i64) -> Self {
        Self { server_code: Some(server_code), ..self }
    }

    /// Maps a failed HTTP status; `message` is what the server said, if anything.
    fn from_status(status: StatusCode, message: &str) -> Self {
        let error = match status.as_u16() {
            401 | 403 => Self::new(TtsErrorCode::AuthFailed),
            402 => Self::new(TtsErrorCode::Quota),
            429 => Self::new(TtsErrorCode::RateLimited),
            code => {
                let detail = if message.trim().is_empty() { format!("HTTP {code}") } else { message.to_owned() };
                Self::unexpected(&detail)
            }
        };
        error.with_server_code(i64::from(status.as_u16()))
    }
}

impl From<SpeakError> for TtsError {
    fn from(error: SpeakError) -> Self {
        Self::new(match error {
            SpeakError::NotRunning => TtsErrorCode::NotRunning,
            SpeakError::TooSlow => TtsErrorCode::TooSlow,
            SpeakError::Refused => TtsErrorCode::Rejected,
        })
    }
}

impl From<reqwest::Error> for TtsError {
    fn from(_: reqwest::Error) -> Self {
        Self::new(TtsErrorCode::Network)
    }
}

fn short_detail(message: &str) -> Option<String> {
    let single_line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.is_empty() {
        return None;
    }
    Some(single_line.chars().take(MAX_DETAIL_CHARS).collect())
}

/// HTTP/1.1 on purpose: a request that times out takes its connection with
/// it, while a hung HTTP/2 connection would be reused for the next lines too.
fn new_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(ATTEMPT_TIMEOUT_MAX)
        .connect_timeout(CONNECT_TIMEOUT)
        .pool_idle_timeout(POOL_IDLE_TIMEOUT)
        .tcp_keepalive(TCP_KEEPALIVE)
        .http1_only()
        .build()
        .unwrap_or_default()
}

fn http_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(new_http_client)
}

fn attempt_timeout(text: &str) -> Duration {
    let extra_chars = text.chars().count().saturating_sub(SHORT_LINE_CHARS);
    let extra = EXTRA_TIMEOUT_PER_CHAR.saturating_mul(u32::try_from(extra_chars).unwrap_or(u32::MAX));
    ATTEMPT_TIMEOUT.saturating_add(extra).min(ATTEMPT_TIMEOUT_MAX)
}

/// One attempt, given up after `limit`. Giving up drops the request, so an
/// answer that arrives later goes nowhere and cannot be played.
async fn attempt(
    client: &reqwest::Client,
    base_url: Option<&str>,
    api_key: &str,
    request: &TtsRequest,
    limit: Duration,
) -> Result<Vec<u8>, TtsError> {
    tokio::time::timeout(limit, synthesize(client, base_url, api_key, request))
        .await
        .unwrap_or_else(|_| Err(TtsError::new(TtsErrorCode::Network)))
}

/// One more attempt on a brand-new connection when the first never got an
/// answer. A stuck connection is the usual cause, and a second connection
/// usually gets through. Answers from the provider, errors included, are final.
/// Whatever happens, the caller gets exactly one result for the line.
async fn synthesize_with_retry(
    client: &reqwest::Client,
    base_url: Option<&str>,
    api_key: &str,
    request: &TtsRequest,
    limit: Duration,
) -> (Result<Vec<u8>, TtsError>, bool) {
    let first = attempt(client, base_url, api_key, request, limit).await;
    if !matches!(&first, Err(error) if error.code == TtsErrorCode::Network) {
        return (first, false);
    }
    (attempt(&new_http_client(), base_url, api_key, request, limit).await, true)
}

/// `base_url` overrides the provider's real host; tests point it at a mock server.
async fn synthesize(
    client: &reqwest::Client,
    base_url: Option<&str>,
    api_key: &str,
    request: &TtsRequest,
) -> Result<Vec<u8>, TtsError> {
    match request.provider {
        Provider::Minimax => {
            let base_url = base_url.unwrap_or_else(|| minimax::base_url(request.site));
            minimax::synthesize(client, base_url, api_key, request).await
        }
        Provider::Azure => {
            let base_url = match base_url {
                Some(url) => url.to_owned(),
                None => azure::base_url(request.region.as_deref())?,
            };
            azure::synthesize(client, &base_url, api_key, request).await
        }
        Provider::Elevenlabs => {
            let base_url = base_url.unwrap_or(elevenlabs::BASE_URL);
            elevenlabs::synthesize(client, base_url, api_key, request).await
        }
        Provider::Openai => {
            let base_url = match base_url {
                Some(url) => url.to_owned(),
                None => openai::base_url(request.base_url.as_deref())?,
            };
            openai::synthesize(client, &base_url, api_key, request).await
        }
        Provider::Melotts => Err(TtsError::unexpected("not a web service")),
    }
}

fn load_api_key(provider: Provider) -> Result<String, TtsError> {
    let account = format!("tts.{}", provider.id());
    match crate::secrets::load(&account) {
        Ok(Some(key)) if !key.trim().is_empty() => Ok(key.trim().to_owned()),
        Ok(_) => Err(TtsError::new(TtsErrorCode::NoKey)),
        Err(_) => Err(TtsError::unexpected("keychain")),
    }
}

#[tauri::command]
pub async fn tts_synthesize(
    melotts: tauri::State<'_, MeloTts>,
    request: TtsRequest,
) -> Result<tauri::ipc::Response, TtsError> {
    let provider = request.provider.id();
    let is_local = request.provider == Provider::Melotts;
    let api_key = if is_local {
        String::new()
    } else {
        load_api_key(request.provider).inspect_err(|error| {
            crate::logs::warn(LOG_SCOPE, &format!("{provider} not started: {:?}", error.code));
        })?
    };

    let started = Instant::now();
    // What is read comes from viewers: nothing they wrote may act as markup for the provider.
    let readable = match request.segments.as_deref() {
        Some(segments) if !segments.is_empty() => {
            plain_text::for_segments(request.provider, minimax::model_of(&request), segments)
        }
        _ => {
            let plain = plain_text::for_provider(request.provider, &request.text);
            plain_text::ReadableText { marked: plain.clone(), plain }
        }
    };
    let request = TtsRequest { text: readable.plain, marked_text: Some(readable.marked), ..request };
    let limit = attempt_timeout(&request.text);
    let (result, was_retried) = if is_local {
        // No connection can get stuck here, so one longer wait takes the place of the second attempt.
        (melotts.speak(&request.text, request.speed, limit * 2).await.map_err(TtsError::from), false)
    } else {
        synthesize_with_retry(http_client(), None, &api_key, &request, limit).await
    };
    let elapsed_ms = started.elapsed().as_millis();
    if was_retried {
        crate::logs::warn(LOG_SCOPE, &format!("{provider}: no answer on the first connection, tried a new one"));
    }
    // Never log the text being read or the server's message: both can contain chat content.
    match &result {
        Ok(audio) => crate::logs::info(
            LOG_SCOPE,
            &format!("{provider} ok, {} bytes in {elapsed_ms} ms", audio.len()),
        ),
        Err(error) => {
            let server_code = error.server_code.map(|code| format!(" (server code {code})")).unwrap_or_default();
            crate::logs::warn(LOG_SCOPE, &format!("{provider} failed: {:?}{server_code} in {elapsed_ms} ms", error.code));
        }
    }
    result.map(tauri::ipc::Response::new)
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub fn request(provider: Provider) -> TtsRequest {
        TtsRequest {
            provider,
            text: "hello".into(),
            voice: "voice-1".into(),
            model: None,
            speed: 1.0,
            site: None,
            group_id: None,
            region: None,
            base_url: None,
            emotion: None,
            pitch: None,
            voice_modify: None,
            segments: None,
            pronunciations: None,
            marked_text: None,
        }
    }

    pub async fn run(server: &wiremock::MockServer, request: &TtsRequest) -> Result<Vec<u8>, TtsError> {
        synthesize(&reqwest::Client::new(), Some(&server.uri()), "test-key", request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_deserializes_from_camel_case() {
        let request: TtsRequest = serde_json::from_value(serde_json::json!({
            "provider": "minimax",
            "text": "hi",
            "voice": "v",
            "speed": 1.2,
            "site": "intl",
            "groupId": "g1"
        }))
        .unwrap();
        assert_eq!(request.provider, Provider::Minimax);
        assert_eq!(request.site, Some(Site::Intl));
        assert_eq!(request.group_id.as_deref(), Some("g1"));
        assert_eq!(request.model, None);
    }

    #[test]
    fn error_serializes_as_code_and_optional_detail() {
        let plain = serde_json::to_value(TtsError::new(TtsErrorCode::NoKey)).unwrap();
        assert_eq!(plain, serde_json::json!({ "code": "noKey" }));
        let detailed = serde_json::to_value(TtsError::unexpected("bad\n voice")).unwrap();
        assert_eq!(detailed, serde_json::json!({ "code": "unexpected", "detail": "bad voice" }));
    }

    #[test]
    fn maps_http_statuses_to_codes() {
        let code = |status: u16| TtsError::from_status(StatusCode::from_u16(status).unwrap(), "").code;
        assert_eq!(code(401), TtsErrorCode::AuthFailed);
        assert_eq!(code(403), TtsErrorCode::AuthFailed);
        assert_eq!(code(402), TtsErrorCode::Quota);
        assert_eq!(code(429), TtsErrorCode::RateLimited);
        assert_eq!(code(500), TtsErrorCode::Unexpected);
        let error = TtsError::from_status(StatusCode::BAD_GATEWAY, "");
        assert_eq!(error.detail.as_deref(), Some("HTTP 502"));
    }

    #[test]
    fn detail_is_cut_to_a_short_message() {
        let error = TtsError::unexpected(&"x".repeat(500));
        assert_eq!(error.detail.unwrap().chars().count(), MAX_DETAIL_CHARS);
    }

    #[tokio::test]
    async fn unreachable_host_maps_to_network() {
        let request = test_support::request(Provider::Openai);
        let error = synthesize(&reqwest::Client::new(), Some("http://127.0.0.1:1"), "k", &request)
            .await
            .unwrap_err();
        assert_eq!(error.code, TtsErrorCode::Network);
    }

    fn openai_request() -> TtsRequest {
        serde_json::from_value(serde_json::json!({ "provider": "openai", "text": "hi", "voice": "alloy" })).unwrap()
    }

    #[tokio::test]
    async fn a_connection_that_dies_without_an_answer_is_retried_on_a_new_one() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            // First connection: closed without a word, like a route that dropped it.
            let (first, _) = listener.accept().await.unwrap();
            drop(first);
            let (mut second, _) = listener.accept().await.unwrap();
            let mut buffer = [0u8; 2048];
            let _ = second.read(&mut buffer).await;
            let answer = "HTTP/1.1 200 OK\r\ncontent-type: audio/mpeg\r\ncontent-length: 3\r\nconnection: close\r\n\r\nmp3";
            second.write_all(answer.as_bytes()).await.unwrap();
        });
        let (result, was_retried) =
            synthesize_with_retry(&new_http_client(), Some(&base), "key", &openai_request(), ATTEMPT_TIMEOUT).await;
        assert!(was_retried);
        assert_eq!(result.unwrap(), b"mp3");
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_late_answer_to_the_first_attempt_is_dropped_so_the_line_is_heard_once() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        fn answer(body: &str) -> String {
            format!("HTTP/1.1 200 OK\r\ncontent-type: audio/mpeg\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len())
        }

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.unwrap();
            let (mut second, _) = listener.accept().await.unwrap();
            let mut buffer = [0u8; 2048];
            let _ = second.read(&mut buffer).await;
            second.write_all(answer("second").as_bytes()).await.unwrap();
            // The first connection answers only now, after the retry was served.
            tokio::time::sleep(Duration::from_millis(150)).await;
            let _ = first.write_all(answer("first-late").as_bytes()).await;
        });
        let limit = Duration::from_millis(300);
        let (result, was_retried) = synthesize_with_retry(&new_http_client(), Some(&base), "key", &openai_request(), limit).await;
        assert!(was_retried);
        assert_eq!(result.unwrap(), b"second");
        server.await.unwrap();
    }

    #[test]
    fn short_lines_get_four_seconds_and_long_lines_a_little_more() {
        assert_eq!(attempt_timeout("hello"), Duration::from_secs(4));
        assert_eq!(attempt_timeout(&"字".repeat(20)), Duration::from_secs(4));
        assert_eq!(attempt_timeout(&"字".repeat(45)), Duration::from_secs(6));
        assert_eq!(attempt_timeout(&"字".repeat(500)), ATTEMPT_TIMEOUT_MAX);
    }

    #[tokio::test]
    async fn an_answer_from_the_provider_is_final_even_when_it_is_an_error() {
        use wiremock::matchers::method;
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(429)).expect(1).mount(&server).await;
        let (result, was_retried) =
            synthesize_with_retry(&new_http_client(), Some(&server.uri()), "key", &openai_request(), ATTEMPT_TIMEOUT).await;
        assert!(!was_retried);
        assert_eq!(result.unwrap_err().code, TtsErrorCode::RateLimited);
    }
}
