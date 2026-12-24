//! Any service that implements OpenAI's `/audio/speech` endpoint.

use serde::Deserialize;
use serde_json::json;

use super::{non_blank, TtsError, TtsErrorCode, TtsRequest};

const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";
const PATH: &str = "/audio/speech";
const DEFAULT_MODEL: &str = "gpt-4o-mini-tts";
const MIN_SPEED: f64 = 0.25;
const MAX_SPEED: f64 = 4.0;
const QUOTA_ERROR_CODES: [&str; 2] = ["insufficient_quota", "billing_hard_limit_reached"];

pub fn base_url(configured: Option<&str>) -> Result<String, TtsError> {
    let raw = non_blank(configured).unwrap_or(DEFAULT_BASE_URL);
    let parsed = url::Url::parse(raw).map_err(|_| TtsError::unexpected("base URL is not valid"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(TtsError::unexpected("base URL is not valid"));
    }
    Ok(raw.trim_end_matches('/').to_owned())
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    error: Option<ErrorBody>,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    message: String,
    #[serde(default)]
    code: Option<String>,
}

fn map_error(status: reqwest::StatusCode, body: &str) -> TtsError {
    let error = serde_json::from_str::<ErrorEnvelope>(body).ok().and_then(|envelope| envelope.error);
    let is_quota = error
        .as_ref()
        .and_then(|error| error.code.as_deref())
        .is_some_and(|code| QUOTA_ERROR_CODES.contains(&code));
    if is_quota {
        return TtsError::new(TtsErrorCode::Quota);
    }
    let message = error.map(|error| error.message).unwrap_or_default();
    TtsError::from_status(status, &message)
}

pub async fn synthesize(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    request: &TtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let body = json!({
        "model": request.model_or(DEFAULT_MODEL),
        "input": request.text,
        "voice": request.voice,
        "speed": request.speed.clamp(MIN_SPEED, MAX_SPEED),
        "response_format": "mp3",
    });

    let response = client
        .post(format!("{}{PATH}", base_url.trim_end_matches('/')))
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(map_error(status, &text));
    }
    let audio = response.bytes().await?;
    if audio.is_empty() {
        return Err(TtsError::unexpected("no audio in response"));
    }
    Ok(audio.to_vec())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::tts::test_support::{request, run};
    use crate::tts::Provider;

    async fn error_for(template: ResponseTemplate) -> TtsError {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(template).mount(&server).await;
        run(&server, &request(Provider::Openai)).await.unwrap_err()
    }

    #[test]
    fn base_url_defaults_and_validates() {
        assert_eq!(base_url(None).unwrap(), "https://api.openai.com/v1");
        assert_eq!(base_url(Some("  ")).unwrap(), "https://api.openai.com/v1");
        assert_eq!(base_url(Some("http://localhost:8000/v1/")).unwrap(), "http://localhost:8000/v1");
        assert!(base_url(Some("file:///etc/passwd")).is_err());
        assert!(base_url(Some("not a url")).is_err());
    }

    #[tokio::test]
    async fn sends_bearer_key_and_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/audio/speech"))
            .and(header("authorization", "Bearer test-key"))
            .and(body_partial_json(json!({
                "model": "gpt-4o-mini-tts",
                "input": "hello",
                "voice": "voice-1",
                "speed": 1.5,
                "response_format": "mp3",
            })))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![4u8, 5, 6]))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Openai);
        request.speed = 1.5;
        assert_eq!(run(&server, &request).await.unwrap(), vec![4, 5, 6]);
    }

    #[tokio::test]
    async fn uses_the_given_model() {
        let server = MockServer::start().await;
        Mock::given(body_partial_json(json!({ "model": "tts-1" })))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8]))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Openai);
        request.model = Some("tts-1".into());
        run(&server, &request).await.unwrap();
    }

    #[tokio::test]
    async fn maps_http_statuses() {
        assert_eq!(error_for(ResponseTemplate::new(401)).await.code, TtsErrorCode::AuthFailed);
        assert_eq!(error_for(ResponseTemplate::new(403)).await.code, TtsErrorCode::AuthFailed);
        assert_eq!(error_for(ResponseTemplate::new(402)).await.code, TtsErrorCode::Quota);
        assert_eq!(error_for(ResponseTemplate::new(429)).await.code, TtsErrorCode::RateLimited);
    }

    #[tokio::test]
    async fn quota_error_code_wins_over_the_status() {
        let body = json!({ "error": { "message": "You exceeded your quota", "code": "insufficient_quota" } });
        let error = error_for(ResponseTemplate::new(400).set_body_json(body)).await;
        assert_eq!(error.code, TtsErrorCode::Quota);
    }

    #[tokio::test]
    async fn other_errors_carry_the_server_message() {
        let body = json!({ "error": { "message": "The model does not exist", "code": "model_not_found" } });
        let error = error_for(ResponseTemplate::new(404).set_body_json(body)).await;
        assert_eq!(error.code, TtsErrorCode::Unexpected);
        assert_eq!(error.detail.as_deref(), Some("The model does not exist"));
    }
}
