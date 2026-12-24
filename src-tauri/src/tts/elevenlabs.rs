//! ElevenLabs text-to-speech: the voice id is part of the path, MP3 bytes come back.

use serde::Deserialize;
use serde_json::json;

use super::{TtsError, TtsRequest};

pub const BASE_URL: &str = "https://api.elevenlabs.io";
const DEFAULT_MODEL: &str = "eleven_multilingual_v2";
const OUTPUT_FORMAT: &str = "mp3_44100_128";
const MIN_SPEED: f64 = 0.7;
const MAX_SPEED: f64 = 1.2;

#[derive(Deserialize)]
struct ErrorEnvelope {
    detail: Option<ErrorDetail>,
}

#[derive(Deserialize)]
struct ErrorDetail {
    #[serde(default)]
    message: String,
}

fn error_message(body: &str) -> String {
    serde_json::from_str::<ErrorEnvelope>(body)
        .ok()
        .and_then(|envelope| envelope.detail)
        .map(|detail| detail.message)
        .unwrap_or_default()
}

pub async fn synthesize(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    request: &TtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let voice_id = urlencoding::encode(request.voice.trim());
    let body = json!({
        "text": request.text,
        "model_id": request.model_or(DEFAULT_MODEL),
        "voice_settings": { "speed": request.speed.clamp(MIN_SPEED, MAX_SPEED) },
    });

    let response = client
        .post(format!("{base_url}/v1/text-to-speech/{voice_id}"))
        .query(&[("output_format", OUTPUT_FORMAT)])
        .header("xi-api-key", api_key)
        .json(&body)
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(TtsError::from_status(status, &error_message(&text)));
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
    use wiremock::matchers::{body_partial_json, header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::tts::test_support::{request, run};
    use crate::tts::{Provider, TtsErrorCode};

    async fn error_for(template: ResponseTemplate) -> TtsError {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(template).mount(&server).await;
        run(&server, &request(Provider::Elevenlabs)).await.unwrap_err()
    }

    #[tokio::test]
    async fn sends_key_header_voice_path_and_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/text-to-speech/voice-1"))
            .and(query_param("output_format", "mp3_44100_128"))
            .and(header("xi-api-key", "test-key"))
            .and(body_partial_json(json!({
                "text": "hello",
                "model_id": "eleven_multilingual_v2",
                "voice_settings": { "speed": 1.2 },
            })))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![9u8, 8, 7]))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Elevenlabs);
        request.speed = 1.8;
        assert_eq!(run(&server, &request).await.unwrap(), vec![9, 8, 7]);
    }

    #[tokio::test]
    async fn uses_the_given_model() {
        let server = MockServer::start().await;
        Mock::given(body_partial_json(json!({ "model_id": "eleven_flash_v2_5" })))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8]))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Elevenlabs);
        request.model = Some("eleven_flash_v2_5".into());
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
    async fn other_errors_carry_the_server_message() {
        let body = json!({ "detail": { "type": "not_found", "code": "voice_not_found", "message": "Voice was not found" } });
        let error = error_for(ResponseTemplate::new(404).set_body_json(body)).await;
        assert_eq!(error.code, TtsErrorCode::Unexpected);
        assert_eq!(error.detail.as_deref(), Some("Voice was not found"));
    }
}
