//! MiniMax T2A v2 over HTTP. Errors arrive as HTTP 200 with `base_resp.status_code`.

use serde::Deserialize;
use serde_json::json;

use serde_json::{Map, Value};

use super::{non_blank, Pronunciation, Site, TtsError, TtsErrorCode, TtsRequest, VoiceModify};

const CN_BASE_URL: &str = "https://api.minimax.cn";
const INTL_BASE_URL: &str = "https://api.minimax.io";
const PATH: &str = "/v1/t2a_v2";
const DEFAULT_MODEL: &str = "speech-2.8-turbo";
const MIN_SPEED: f64 = 0.5;
const MAX_SPEED: f64 = 2.0;

const MAX_PITCH: i32 = 12;
const MAX_MODIFY: i32 = 100;
/// Emotions every speech model accepts.
const EMOTIONS: [&str; 7] = ["happy", "sad", "angry", "fearful", "disgusted", "surprised", "calm"];
/// Emotions only some model series accept, with the series named in the model id.
const SERIES_EMOTIONS: [(&str, &[&str]); 2] = [("fluent", &["2.6", "2.8"]), ("whisper", &["2.6"])];
const SOUND_EFFECTS: [&str; 4] = ["spacious_echo", "auditorium_echo", "lofi_telephone", "robotic"];
const STATUS_INVALID_PARAMETERS: i64 = 2013;
const MAX_PRONUNCIATIONS: usize = 50;
const MAX_WORD_CHARS: usize = 40;
const MAX_READING_CHARS: usize = 80;
/// Separates the word from its reading in a dictionary rule, so neither may contain it.
const RULE_SEPARATOR: char = '/';

const STATUS_OK: i64 = 0;
/// 1004 not authorized, 2049 invalid API key.
const AUTH_STATUS_CODES: [i64; 2] = [1004, 2049];
/// Too many requests or tokens per minute: passes by itself.
const RATE_LIMIT_STATUS_CODES: [i64; 5] = [1002, 1039, 2045, 2046, 2062];
/// No balance or credit (1008, 2053), usage limit reached (2056, 2067).
const QUOTA_STATUS_CODES: [i64; 4] = [1008, 2053, 2056, 2067];
/// This text was refused: flagged input or output (1026, 1027), too many
/// unreadable characters (1042), nothing to read (2014).
const REJECTED_STATUS_CODES: [i64; 4] = [1026, 1027, 1042, 2014];

/// Mainland and international accounts are separate: a key only works on its own host.
pub fn base_url(site: Option<Site>) -> &'static str {
    match site.unwrap_or_default() {
        Site::Cn => CN_BASE_URL,
        Site::Intl => INTL_BASE_URL,
    }
}

#[derive(Deserialize)]
struct Envelope {
    data: Option<AudioData>,
    base_resp: Option<BaseResp>,
}

#[derive(Deserialize)]
struct AudioData {
    audio: Option<String>,
}

#[derive(Deserialize)]
struct BaseResp {
    status_code: i64,
    #[serde(default)]
    status_msg: String,
}

fn map_status_code(base: &BaseResp) -> TtsError {
    let code = base.status_code;
    let error = if AUTH_STATUS_CODES.contains(&code) {
        TtsError::new(TtsErrorCode::AuthFailed)
    } else if RATE_LIMIT_STATUS_CODES.contains(&code) {
        TtsError::new(TtsErrorCode::RateLimited)
    } else if QUOTA_STATUS_CODES.contains(&code) {
        TtsError::new(TtsErrorCode::Quota)
    } else if REJECTED_STATUS_CODES.contains(&code) {
        TtsError::new(TtsErrorCode::Rejected)
    } else {
        TtsError::unexpected(&format!("{code} {}", base.status_msg))
    };
    error.with_server_code(code)
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

/// The emotion to send, or `None` when it is blank, unknown, or not offered by this model.
fn usable_emotion<'a>(emotion: Option<&'a str>, model: &str) -> Option<&'a str> {
    let emotion = non_blank(emotion)?;
    if EMOTIONS.contains(&emotion) {
        return Some(emotion);
    }
    let (_, series) = SERIES_EMOTIONS.iter().find(|(name, _)| *name == emotion)?;
    series.iter().any(|marker| model.contains(marker)).then_some(emotion)
}

/// The `voice_modify` object, or `None` when nothing in it changes the voice.
fn voice_modify_body(modify: Option<&VoiceModify>) -> Option<Value> {
    let modify = modify?;
    let mut fields = Map::new();
    for (name, value) in [("pitch", modify.pitch), ("intensity", modify.intensity), ("timbre", modify.timbre)] {
        let value = value.clamp(-MAX_MODIFY, MAX_MODIFY);
        if value != 0 {
            fields.insert(name.to_owned(), json!(value));
        }
    }
    if let Some(effect) = non_blank(modify.sound_effect.as_deref()).filter(|effect| SOUND_EFFECTS.contains(effect)) {
        fields.insert("sound_effects".to_owned(), json!(effect));
    }
    (!fields.is_empty()).then_some(Value::Object(fields))
}

pub fn model_of(request: &TtsRequest) -> &str {
    request.model_or(DEFAULT_MODEL)
}

/// One dictionary rule, or `None` for an entry that cannot be sent as written.
/// A bad entry is skipped so that it never costs the whole line.
fn pronunciation_rule(entry: &Pronunciation) -> Option<String> {
    let (word, reading) = (entry.word.trim(), entry.reading.trim());
    let is_usable = |text: &str, max: usize| {
        !text.is_empty() && text.chars().count() <= max && !text.contains(RULE_SEPARATOR) && !text.contains(char::is_control)
    };
    (is_usable(word, MAX_WORD_CHARS) && is_usable(reading, MAX_READING_CHARS)).then(|| format!("{word}{RULE_SEPARATOR}{reading}"))
}

fn pronunciation_rules(entries: Option<&[Pronunciation]>) -> Vec<String> {
    entries.unwrap_or_default().iter().filter_map(pronunciation_rule).take(MAX_PRONUNCIATIONS).collect()
}

/// The request body. With `with_tuning` off it is the plain request every
/// model accepts; the second value says whether any tuning went in.
fn request_body(request: &TtsRequest, with_tuning: bool) -> (Value, bool) {
    let model = request.model_or(DEFAULT_MODEL);
    let mut voice = json!({
        "voice_id": request.voice,
        "speed": request.speed.clamp(MIN_SPEED, MAX_SPEED),
    });
    let marked = request.marked_text.as_deref().filter(|marked| with_tuning && *marked != request.text);
    let mut body = json!({
        "model": model,
        "text": marked.unwrap_or(&request.text),
        "stream": false,
        "output_format": "hex",
        "audio_setting": { "format": "mp3", "sample_rate": 32000, "bitrate": 128000, "channel": 1 },
    });
    let mut is_tuned = marked.is_some();
    if with_tuning {
        let rules = pronunciation_rules(request.pronunciations.as_deref());
        if !rules.is_empty() {
            body["pronunciation_dict"] = json!({ "tone": rules });
            is_tuned = true;
        }
        if let Some(emotion) = usable_emotion(request.emotion.as_deref(), model) {
            voice["emotion"] = json!(emotion);
            is_tuned = true;
        }
        if let Some(pitch) = request.pitch.map(|pitch| pitch.clamp(-MAX_PITCH, MAX_PITCH)).filter(|pitch| *pitch != 0) {
            voice["pitch"] = json!(pitch);
            is_tuned = true;
        }
        if let Some(modify) = voice_modify_body(request.voice_modify.as_ref()) {
            body["voice_modify"] = modify;
            is_tuned = true;
        }
    }
    body["voice_setting"] = voice;
    (body, is_tuned)
}

/// A line must be read even when the model or the voice refuses the tuning,
/// so a request the server calls invalid is sent once more without it.
pub async fn synthesize(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    request: &TtsRequest,
) -> Result<Vec<u8>, TtsError> {
    let (body, is_tuned) = request_body(request, true);
    let result = send(client, base_url, api_key, request, &body).await;
    let is_refused_tuning =
        is_tuned && matches!(&result, Err(error) if error.server_code == Some(STATUS_INVALID_PARAMETERS));
    if !is_refused_tuning {
        return result;
    }
    crate::logs::warn("tts", "minimax refused the voice tuning, reading the line without it");
    send(client, base_url, api_key, request, &request_body(request, false).0).await
}

async fn send(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    request: &TtsRequest,
    body: &Value,
) -> Result<Vec<u8>, TtsError> {
    let mut builder = client.post(format!("{base_url}{PATH}")).bearer_auth(api_key).json(body);
    if let Some(group_id) = non_blank(request.group_id.as_deref()) {
        builder = builder.query(&[("GroupId", group_id)]);
    }

    let response = builder.send().await?;
    let status = response.status();
    let text = response.text().await?;
    let envelope = serde_json::from_str::<Envelope>(&text).ok();
    let base = envelope.as_ref().and_then(|envelope| envelope.base_resp.as_ref());

    if !status.is_success() {
        let message = base.map(|base| base.status_msg.as_str()).unwrap_or_default();
        return Err(TtsError::from_status(status, message));
    }
    if let Some(base) = base.filter(|base| base.status_code != STATUS_OK) {
        return Err(map_status_code(base));
    }

    envelope
        .and_then(|envelope| envelope.data)
        .and_then(|data| data.audio)
        .and_then(|audio| decode_hex(&audio))
        .filter(|bytes| !bytes.is_empty())
        .ok_or_else(|| TtsError::unexpected("no audio in response"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{body_partial_json, header, method, path, query_param, query_param_is_missing};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::tts::test_support::{request, run};
    use crate::tts::Provider;

    fn ok_body() -> serde_json::Value {
        json!({ "data": { "audio": "494433ff", "status": 2 }, "base_resp": { "status_code": 0, "status_msg": "success" } })
    }

    fn error_body(code: i64) -> serde_json::Value {
        json!({ "base_resp": { "status_code": code, "status_msg": "something failed" } })
    }

    async fn error_for(template: ResponseTemplate) -> TtsError {
        let server = MockServer::start().await;
        Mock::given(method("POST")).respond_with(template).mount(&server).await;
        run(&server, &request(Provider::Minimax)).await.unwrap_err()
    }

    #[test]
    fn picks_the_host_by_site() {
        assert_eq!(base_url(None), "https://api.minimax.cn");
        assert_eq!(base_url(Some(Site::Cn)), "https://api.minimax.cn");
        assert_eq!(base_url(Some(Site::Intl)), "https://api.minimax.io");
    }

    #[test]
    fn decodes_hex_and_rejects_garbage() {
        assert_eq!(decode_hex("00ff10"), Some(vec![0, 255, 16]));
        assert_eq!(decode_hex("0"), None);
        assert_eq!(decode_hex("zz"), None);
    }

    #[tokio::test]
    async fn sends_bearer_key_and_body_without_group_id() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/t2a_v2"))
            .and(query_param_is_missing("GroupId"))
            .and(header("authorization", "Bearer test-key"))
            .and(body_partial_json(json!({
                "model": "speech-2.8-turbo",
                "text": "hello",
                "stream": false,
                "output_format": "hex",
                "voice_setting": { "voice_id": "voice-1", "speed": 1.0 },
                "audio_setting": { "format": "mp3" },
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body()))
            .expect(1)
            .mount(&server)
            .await;

        let audio = run(&server, &request(Provider::Minimax)).await.unwrap();
        assert_eq!(audio, vec![0x49, 0x44, 0x33, 0xff]);
    }

    #[tokio::test]
    async fn sends_group_id_model_and_clamped_speed_when_given() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/t2a_v2"))
            .and(query_param("GroupId", "group-42"))
            .and(body_partial_json(json!({ "model": "speech-2.8-hd", "voice_setting": { "speed": 2.0 } })))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body()))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Minimax);
        request.group_id = Some(" group-42 ".into());
        request.model = Some("speech-2.8-hd".into());
        request.speed = 9.0;
        run(&server, &request).await.unwrap();
    }

    #[tokio::test]
    async fn blank_group_id_is_not_sent() {
        let server = MockServer::start().await;
        Mock::given(query_param_is_missing("GroupId"))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body()))
            .expect(1)
            .mount(&server)
            .await;

        let mut request = request(Provider::Minimax);
        request.group_id = Some("  ".into());
        run(&server, &request).await.unwrap();
    }

    #[tokio::test]
    async fn maps_body_status_codes() {
        for code in [1004, 2049] {
            let error = error_for(ResponseTemplate::new(200).set_body_json(error_body(code))).await;
            assert_eq!(error.code, TtsErrorCode::AuthFailed, "status_code {code}");
        }
        for code in [1008, 2053, 2056] {
            let error = error_for(ResponseTemplate::new(200).set_body_json(error_body(code))).await;
            assert_eq!(error.code, TtsErrorCode::Quota, "status_code {code}");
        }
        for code in [1002, 1039, 2045] {
            let error = error_for(ResponseTemplate::new(200).set_body_json(error_body(code))).await;
            assert_eq!(error.code, TtsErrorCode::RateLimited, "status_code {code}");
        }
        for code in [1026, 1027, 1042] {
            let error = error_for(ResponseTemplate::new(200).set_body_json(error_body(code))).await;
            assert_eq!(error.code, TtsErrorCode::Rejected, "status_code {code}");
            assert_eq!(error.server_code, Some(code));
        }
        let error = error_for(ResponseTemplate::new(200).set_body_json(error_body(2013))).await;
        assert_eq!(error.code, TtsErrorCode::Unexpected);
        assert_eq!(error.detail.as_deref(), Some("2013 something failed"));
    }

    #[tokio::test]
    async fn maps_http_statuses() {
        assert_eq!(error_for(ResponseTemplate::new(401)).await.code, TtsErrorCode::AuthFailed);
        assert_eq!(error_for(ResponseTemplate::new(429)).await.code, TtsErrorCode::RateLimited);
        assert_eq!(error_for(ResponseTemplate::new(500)).await.code, TtsErrorCode::Unexpected);
    }

    #[tokio::test]
    async fn missing_or_broken_audio_is_unexpected() {
        let no_audio = json!({ "data": {}, "base_resp": { "status_code": 0 } });
        let error = error_for(ResponseTemplate::new(200).set_body_json(no_audio)).await;
        assert_eq!(error.code, TtsErrorCode::Unexpected);
        let error = error_for(ResponseTemplate::new(200).set_body_string("not json")).await;
        assert_eq!(error.code, TtsErrorCode::Unexpected);
    }

    fn tuned_request() -> TtsRequest {
        TtsRequest {
            emotion: Some("happy".into()),
            pitch: Some(3),
            voice_modify: Some(VoiceModify { pitch: 0, intensity: -20, timbre: 150, sound_effect: Some("robotic".into()) }),
            ..request(Provider::Minimax)
        }
    }

    #[test]
    fn an_untuned_request_has_exactly_the_body_it_always_had() {
        let (body, is_tuned) = request_body(&request(Provider::Minimax), true);
        assert!(!is_tuned);
        assert_eq!(body["voice_setting"], json!({ "voice_id": "voice-1", "speed": 1.0 }));
        assert!(body.get("voice_modify").is_none());
        let zeroes = TtsRequest {
            emotion: Some(" ".into()),
            pitch: Some(0),
            voice_modify: Some(VoiceModify::default()),
            ..request(Provider::Minimax)
        };
        assert_eq!(request_body(&zeroes, true).0, body);
    }

    #[test]
    fn tuning_goes_into_the_body_within_the_documented_ranges() {
        let (body, is_tuned) = request_body(&tuned_request(), true);
        assert!(is_tuned);
        assert_eq!(body["voice_setting"]["emotion"], "happy");
        assert_eq!(body["voice_setting"]["pitch"], 3);
        assert_eq!(body["voice_modify"], json!({ "intensity": -20, "timbre": 100, "sound_effects": "robotic" }));
    }

    #[test]
    fn an_emotion_the_model_does_not_offer_is_left_out() {
        assert_eq!(usable_emotion(Some("whisper"), "speech-2.8-turbo"), None);
        assert_eq!(usable_emotion(Some("whisper"), "speech-2.6-hd"), Some("whisper"));
        assert_eq!(usable_emotion(Some("fluent"), "speech-2.8-turbo"), Some("fluent"));
        assert_eq!(usable_emotion(Some("fluent"), "speech-02-hd"), None);
        assert_eq!(usable_emotion(Some("made-up"), "speech-2.8-turbo"), None);
        assert_eq!(usable_emotion(Some("calm"), "speech-01-turbo"), Some("calm"));
    }

    #[tokio::test]
    async fn a_line_is_read_without_tuning_when_the_server_refuses_it() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(body_partial_json(json!({ "voice_setting": { "emotion": "happy" } })))
            .respond_with(ResponseTemplate::new(200).set_body_json(error_body(2013)))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_partial_json(json!({ "voice_setting": { "voice_id": "voice-1" } })))
            .respond_with(ResponseTemplate::new(200).set_body_json(ok_body()))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(run(&server, &tuned_request()).await.unwrap(), vec![0x49, 0x44, 0x33, 0xff]);
    }

    #[test]
    fn a_dictionary_entry_that_cannot_be_sent_is_skipped() {
        let entry = |word: &str, reading: &str| Pronunciation { word: word.into(), reading: reading.into() };
        let entries = [
            entry("omg", "oh my god"),
            entry(" \u{5904}\u{7406} ", "(chu3)(li3)"),
            entry("a/b", "x"),
            entry("", "x"),
            entry("word", " "),
            entry("line", "one\ntwo"),
        ];
        assert_eq!(pronunciation_rules(Some(&entries)), ["omg/oh my god", "\u{5904}\u{7406}/(chu3)(li3)"]);
        let request = TtsRequest { pronunciations: Some(entries.to_vec()), ..request(Provider::Minimax) };
        let (body, is_tuned) = request_body(&request, true);
        assert!(is_tuned);
        assert_eq!(body["pronunciation_dict"]["tone"].as_array().unwrap().len(), 2);
        assert!(request_body(&request, false).0.get("pronunciation_dict").is_none());
    }

    #[test]
    fn the_streamers_markup_is_sent_only_with_tuning() {
        let request = TtsRequest { marked_text: Some("hello <#0.50#>there".into()), ..request(Provider::Minimax) };
        let (tuned, is_tuned) = request_body(&request, true);
        assert!(is_tuned);
        assert_eq!(tuned["text"], "hello <#0.50#>there");
        assert_eq!(request_body(&request, false).0["text"], "hello");
    }
}
