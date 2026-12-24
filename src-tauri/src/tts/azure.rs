//! Azure Speech REST: SSML in, MP3 out, one host per region.

use super::{non_blank, TtsError, TtsRequest};

const PATH: &str = "/cognitiveservices/v1";
const OUTPUT_FORMAT: &str = "audio-24khz-48kbitrate-mono-mp3";
const APP_NAME: &str = "StreamerPal";
const DEFAULT_LANGUAGE: &str = "zh-CN";
const MIN_SPEED: f64 = 0.5;
const MAX_SPEED: f64 = 2.0;

pub fn base_url(region: Option<&str>) -> Result<String, TtsError> {
    let region = non_blank(region).ok_or_else(|| TtsError::unexpected("region is missing"))?;
    // The region becomes part of the host name, so only plain region ids are accepted.
    if !region.chars().all(|character| character.is_ascii_alphanumeric()) {
        return Err(TtsError::unexpected("region is not valid"));
    }
    Ok(format!("https://{}.tts.speech.microsoft.com", region.to_ascii_lowercase()))
}

fn escape_xml(text: &str) -> String {
    text.chars().fold(String::with_capacity(text.len()), |mut escaped, character| {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
        escaped
    })
}

/// Voice names start with their locale, for example `zh-CN-XiaoxiaoNeural`.
fn language_of(voice: &str) -> String {
    let parts: Vec<&str> = voice.split('-').collect();
    if parts.len() < 3 {
        return DEFAULT_LANGUAGE.to_owned();
    }
    format!("{}-{}", parts[0], parts[1])
}

/// SSML prosody rate as a change relative to normal speed, for example `+20%`.
fn prosody_rate(speed: f64) -> String {
    let percent = ((speed.clamp(MIN_SPEED, MAX_SPEED) - 1.0) * 100.0).round() as i32;
    format!("{percent:+}%")
}

fn build_ssml(request: &TtsRequest) -> String {
    format!(
        "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='{language}'>\
         <voice name='{voice}'><prosody rate='{rate}'>{text}</prosody></voice></speak>",
        language = escape_xml(&language_of(&request.voice)),
        voice = escape_xml(&request.voice),
        rate = prosody_rate(request.speed),
        text = escape_xml(&request.text),
    )
}

pub async fn synthesize(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    request: &TtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let response = client
        .post(format!("{base_url}{PATH}"))
        .header("Ocp-Apim-Subscription-Key", api_key)
        .header("Content-Type", "application/ssml+xml")
        .header("X-Microsoft-OutputFormat", OUTPUT_FORMAT)
        .header("User-Agent", APP_NAME)
        .body(build_ssml(request))
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        let reason = status.canonical_reason().unwrap_or_default();
        return Err(TtsError::from_status(status, &format!("HTTP {} {reason}", status.as_u16())));
    }
    let audio = response.bytes().await?;
    if audio.is_empty() {
        return Err(TtsError::unexpected("no audio in response"));
    }
    Ok(audio.to_vec())
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{body_string, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::tts::test_support::{request, run};
    use crate::tts::{Provider, TtsErrorCode};

    async fn error_for(status: u16) -> TtsError {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(status)).mount(&server).await;
        run(&server, &request(Provider::Azure)).await.unwrap_err()
    }

    #[test]
    fn builds_the_regional_host() {
        assert_eq!(base_url(Some(" EastAsia ")).unwrap(), "https://eastasia.tts.speech.microsoft.com");
        assert!(base_url(None).is_err());
        assert!(base_url(Some("evil.example.com/x")).is_err());
    }

    #[test]
    fn formats_the_prosody_rate() {
        assert_eq!(prosody_rate(1.0), "+0%");
        assert_eq!(prosody_rate(1.25), "+25%");
        assert_eq!(prosody_rate(0.8), "-20%");
        assert_eq!(prosody_rate(5.0), "+100%");
    }

    #[tokio::test]
    async fn sends_key_format_and_escaped_ssml() {
        let expected = "<speak version='1.0' xmlns='http://www.w3.org/2001/10/synthesis' xml:lang='zh-CN'>\
                        <voice name='zh-CN-XiaoxiaoNeural'><prosody rate='+20%'>a &lt; b &amp; c</prosody></voice></speak>";
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/cognitiveservices/v1"))
            .and(header("Ocp-Apim-Subscription-Key", "test-key"))
            .and(header("Content-Type", "application/ssml+xml"))
            .and(header("X-Microsoft-OutputFormat", "audio-24khz-48kbitrate-mono-mp3"))
            .and(header("User-Agent", "StreamerPal"))
            .and(body_string(expected))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8, 2, 3]))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Azure);
        request.voice = "zh-CN-XiaoxiaoNeural".into();
        request.text = "a < b & c".into();
        request.speed = 1.2;
        assert_eq!(run(&server, &request).await.unwrap(), vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn maps_http_statuses() {
        assert_eq!(error_for(401).await.code, TtsErrorCode::AuthFailed);
        assert_eq!(error_for(403).await.code, TtsErrorCode::AuthFailed);
        assert_eq!(error_for(429).await.code, TtsErrorCode::RateLimited);
        let error = error_for(400).await;
        assert_eq!(error.code, TtsErrorCode::Unexpected);
        assert_eq!(error.detail.as_deref(), Some("HTTP 400 Bad Request"));
    }
}
