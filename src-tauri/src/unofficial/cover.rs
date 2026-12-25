//! The cover picture of the logged-in user's live room: what is set, how its
//! review went, and replacing it.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::api::{form_encode, ApiClient, CommandError};
use super::app_sign::{signed_form, STREAMING_CLIENT_APP_KEY, STREAMING_CLIENT_APP_SECRET};
use crate::events::now_ms;
use crate::logs;

const PRE_LIVE_PATH: &str = "/xlive/app-blink/v1/preLive/PreLive";
const PRE_LIVE_UPDATE_PATH: &str = "/xlive/app-blink/v1/preLive/UpdatePreLiveInfo";
const IMAGE_UPLOAD_PATH: &str = "/x/upload/web/image";
const UPLOAD_BUCKET: &str = "live";
const UPLOAD_DIR: &str = "new_room_cover";
const UPLOAD_FILE_NAME: &str = "cover.jpg";
const JPEG_MIME: &str = "image/jpeg";
const JPEG_MAGIC: &[u8] = &[0xff, 0xd8, 0xff];
/// Bilibili publishes no limit; pictures from about 500 KB on have been reported as refused.
const MAX_COVER_BYTES: usize = 256 * 1024;
/// The only host family Bilibili accepts cover addresses from.
const IMAGE_HOST_SUFFIX: &str = ".hdslb.com";
const LOG_SCOPE: &str = "bilibili";

const AUDIT_REJECTED: i64 = -1;
const AUDIT_REVIEWING: i64 = 0;
const AUDIT_PASSED: i64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CoverReview {
    Passed,
    Reviewing,
    Rejected,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverInfo {
    /// Empty while the room has no cover.
    pub url: String,
    pub review: CoverReview,
    /// Why the cover was rejected, in Bilibili's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Bilibili's notice when the title or cover currently keeps the room from going live.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_blocked: Option<String>,
}

#[derive(Default, Deserialize)]
struct PreLiveData {
    #[serde(default)]
    cover: Option<RawCover>,
    #[serde(default)]
    cover_title_start_live_intercept: Option<RawIntercept>,
}

#[derive(Deserialize)]
struct RawCover {
    #[serde(default)]
    url: String,
    #[serde(default, rename = "auditStatus")]
    audit_status: Option<i64>,
    #[serde(default, rename = "auditReason")]
    audit_reason: Option<String>,
}

#[derive(Deserialize)]
struct RawIntercept {
    /// Sent as a boolean or a number.
    #[serde(default)]
    need_intercept: Value,
    #[serde(default)]
    intercept_toast: Option<String>,
}

#[derive(Deserialize)]
struct UploadData {
    location: String,
}

fn review_from(status: Option<i64>) -> CoverReview {
    match status {
        Some(AUDIT_PASSED) => CoverReview::Passed,
        Some(AUDIT_REVIEWING) => CoverReview::Reviewing,
        Some(AUDIT_REJECTED) => CoverReview::Rejected,
        _ => CoverReview::Unknown,
    }
}

/// An https address on Bilibili's image host, or `None` for anything else.
fn image_url(raw: &str) -> Option<String> {
    let absolute = if raw.starts_with("//") { format!("https:{raw}") } else { raw.to_owned() };
    let mut url = url::Url::parse(&absolute).ok()?;
    if url.scheme() == "http" {
        url.set_scheme("https").ok()?;
    }
    let is_image_host = url.host_str().is_some_and(|host| host.ends_with(IMAGE_HOST_SUFFIX));
    (url.scheme() == "https" && is_image_host).then(|| url.to_string())
}

impl From<PreLiveData> for CoverInfo {
    fn from(data: PreLiveData) -> Self {
        let start_blocked = data
            .cover_title_start_live_intercept
            .filter(|notice| notice.need_intercept == true || notice.need_intercept.as_i64().is_some_and(|flag| flag != 0))
            .map(|notice| notice.intercept_toast.unwrap_or_default());
        let Some(cover) = data.cover else {
            return Self { url: String::new(), review: CoverReview::Unknown, reason: None, start_blocked };
        };
        Self {
            url: image_url(&cover.url).unwrap_or_default(),
            review: review_from(cover.audit_status),
            reason: cover.audit_reason.filter(|reason| !reason.is_empty()),
            start_blocked,
        }
    }
}

pub async fn fetch_cover(client: &ApiClient) -> Result<CoverInfo, CommandError> {
    let query = signed_form(
        &[
            ("area", "true"),
            ("cover", "true"),
            ("coverVertical", "true"),
            ("liveDirectionType", "0"),
            ("mobi_app", "pc_link"),
            ("schedule", "true"),
            ("title", "true"),
            ("ts", &(now_ms() / 1000).to_string()),
        ],
        STREAMING_CLIENT_APP_KEY,
        STREAMING_CLIENT_APP_SECRET,
    );
    let data: PreLiveData = client
        .get(&client.endpoints().live, PRE_LIVE_PATH, &query, None)
        .await?
        .into_data()?;
    Ok(data.into())
}

fn decode_jpeg(encoded: &str) -> Result<Vec<u8>, CommandError> {
    let bytes = BASE64.decode(encoded).map_err(|_| CommandError::unexpected("cover is not valid base64"))?;
    if !bytes.starts_with(JPEG_MAGIC) {
        return Err(CommandError::unexpected("cover is not a JPEG"));
    }
    if bytes.len() > MAX_COVER_BYTES {
        return Err(CommandError::unexpected(format!("cover is too large: {} bytes", bytes.len())));
    }
    Ok(bytes)
}

async fn upload_image(client: &ApiClient, jpeg: Vec<u8>) -> Result<String, CommandError> {
    let form = Form::new()
        .text("bucket", UPLOAD_BUCKET)
        .text("dir", UPLOAD_DIR)
        .part("file", Part::bytes(jpeg).file_name(UPLOAD_FILE_NAME).mime_str(JPEG_MIME)?);
    let query = form_encode(&[("csrf", client.csrf())]);
    let uploaded: UploadData = client
        .post_multipart(&client.endpoints().main, IMAGE_UPLOAD_PATH, &query, form)
        .await?
        .into_data()?;
    image_url(&uploaded.location).ok_or_else(|| CommandError::unexpected("unexpected picture address"))
}

/// Uploads the picture and makes it the room's cover. Nothing is retried: a
/// second attempt is a second submission to Bilibili's review.
pub async fn update_cover(client: &ApiClient, encoded: &str) -> Result<CoverInfo, CommandError> {
    let url = upload_image(client, decode_jpeg(encoded)?).await?;
    let body = form_encode(&[
        ("platform", "web"),
        ("mobi_app", "web"),
        ("build", "1"),
        ("cover", &url),
        ("coverVertical", ""),
        ("liveDirectionType", "1"),
        ("csrf", client.csrf()),
        ("csrf_token", client.csrf()),
        ("visit_id", ""),
    ]);
    client
        .post_form(&client.endpoints().live, PRE_LIVE_UPDATE_PATH, body)
        .await?
        .into_result()?;
    logs::info(LOG_SCOPE, "room cover submitted");
    // The cover is submitted by now, so a failed or outdated lookup must not read as a failure.
    match fetch_cover(client).await {
        Ok(cover) if cover.url == url => Ok(cover),
        _ => Ok(CoverInfo { url, review: CoverReview::Unknown, reason: None, start_blocked: None }),
    }
}

#[tauri::command]
pub async fn cover_info() -> Result<CoverInfo, CommandError> {
    fetch_cover(&ApiClient::from_keychain()?).await
}

/// `image` is a base64-encoded JPEG, already cropped and compressed.
#[tauri::command]
pub async fn cover_update(image: String) -> Result<CoverInfo, CommandError> {
    update_cover(&ApiClient::from_keychain()?, &image).await
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{body_string_contains, method, path, query_param};
    use wiremock::{Mock, MockServer};

    use super::*;
    use crate::unofficial::api::test_support::{test_client, TEST_CSRF};
    use crate::unofficial::api::ErrorCode;
    use crate::unofficial::room::test_support::{failure, ok};

    const UPLOADED: &str = "https://i0.hdslb.com/bfs/live/new_room_cover/new.jpg";

    fn jpeg(length: usize) -> String {
        let mut bytes = JPEG_MAGIC.to_vec();
        bytes.resize(length, 0);
        BASE64.encode(bytes)
    }

    /// The body holds a picture, so the text matchers, which want UTF-8, never match it.
    fn is_cover_form(request: &wiremock::Request) -> bool {
        let body = String::from_utf8_lossy(&request.body);
        ["name=\"bucket\"", UPLOAD_DIR, "name=\"file\"; filename=\"cover.jpg\""].iter().all(|part| body.contains(part))
    }

    async fn mount_upload(server: &MockServer) {
        Mock::given(method("POST"))
            .and(path(IMAGE_UPLOAD_PATH))
            .and(query_param("csrf", TEST_CSRF))
            .and(is_cover_form)
            // The upload answers with a plain http address.
            .respond_with(ok(json!({ "location": UPLOADED.replace("https", "http") })))
            .expect(1)
            .mount(server)
            .await;
    }

    async fn mount_update(server: &MockServer, answer: wiremock::ResponseTemplate, times: u64) {
        Mock::given(method("POST"))
            .and(path(PRE_LIVE_UPDATE_PATH))
            .and(body_string_contains("cover=https%3A%2F%2Fi0.hdslb.com%2Fbfs%2Flive%2Fnew_room_cover%2Fnew.jpg"))
            .and(body_string_contains(format!("csrf={TEST_CSRF}")))
            .respond_with(answer)
            .expect(times)
            .mount(server)
            .await;
    }

    async fn mount_pre_live(server: &MockServer, data: Value) {
        Mock::given(method("GET"))
            .and(path(PRE_LIVE_PATH))
            .and(query_param("appkey", STREAMING_CLIENT_APP_KEY))
            .respond_with(ok(data))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn rejected_cover_is_reported_with_its_reason() {
        let server = MockServer::start().await;
        let data = json!({
            "cover": { "url": "http://i0.hdslb.com/a.jpg", "auditStatus": -1, "auditReason": "blurry" },
            "cover_title_start_live_intercept": { "need_intercept": 1, "intercept_toast": "change the cover" }
        });
        mount_pre_live(&server, data).await;
        let cover = fetch_cover(&test_client(&server.uri())).await.unwrap();
        let expected = CoverInfo {
            url: "https://i0.hdslb.com/a.jpg".into(),
            review: CoverReview::Rejected,
            reason: Some("blurry".into()),
            start_blocked: Some("change the cover".into()),
        };
        assert_eq!(cover, expected);
        assert_eq!(serde_json::to_value(&cover).unwrap()["startBlocked"], "change the cover");
    }

    #[tokio::test]
    async fn room_without_a_cover_is_not_an_error() {
        let server = MockServer::start().await;
        mount_pre_live(&server, json!({ "cover": null })).await;
        let cover = fetch_cover(&test_client(&server.uri())).await.unwrap();
        assert_eq!((cover.url.as_str(), cover.review), ("", CoverReview::Unknown));
    }

    #[tokio::test]
    async fn update_uploads_then_submits_and_reports_the_review() {
        let server = MockServer::start().await;
        mount_upload(&server).await;
        mount_update(&server, ok(json!({})), 1).await;
        mount_pre_live(&server, json!({ "cover": { "url": UPLOADED, "auditStatus": 0, "auditReason": "" } })).await;
        let cover = update_cover(&test_client(&server.uri()), &jpeg(2000)).await.unwrap();
        assert_eq!((cover.url.as_str(), cover.review, cover.reason), (UPLOADED, CoverReview::Reviewing, None));
    }

    #[tokio::test]
    async fn outdated_lookup_does_not_claim_the_new_cover_passed() {
        let server = MockServer::start().await;
        mount_upload(&server).await;
        mount_update(&server, ok(json!({})), 1).await;
        mount_pre_live(&server, json!({ "cover": { "url": "https://i0.hdslb.com/old.jpg", "auditStatus": 1 } })).await;
        let cover = update_cover(&test_client(&server.uri()), &jpeg(2000)).await.unwrap();
        assert_eq!((cover.url.as_str(), cover.review), (UPLOADED, CoverReview::Unknown));
    }

    #[tokio::test]
    async fn refused_cover_keeps_the_server_message() {
        let server = MockServer::start().await;
        mount_upload(&server).await;
        mount_update(&server, failure(1008, "cover refused", json!({})), 1).await;
        let error = update_cover(&test_client(&server.uri()), &jpeg(2000)).await.unwrap_err();
        assert_eq!(error, CommandError::unexpected("cover refused"));
    }

    #[tokio::test]
    async fn failed_upload_never_touches_the_room() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(IMAGE_UPLOAD_PATH))
            .respond_with(failure(-101, "not logged in", Value::Null))
            .mount(&server)
            .await;
        mount_update(&server, ok(json!({})), 0).await;
        let error = update_cover(&test_client(&server.uri()), &jpeg(2000)).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::LoginExpired);
    }

    #[test]
    fn only_small_jpegs_are_accepted() {
        assert!(decode_jpeg(&jpeg(MAX_COVER_BYTES)).is_ok());
        assert!(decode_jpeg(&jpeg(MAX_COVER_BYTES + 1)).is_err());
        assert!(decode_jpeg(&BASE64.encode(b"\x89PNG")).is_err());
        assert!(decode_jpeg("not base64!").is_err());
    }

    #[test]
    fn only_bilibili_image_addresses_are_accepted() {
        assert_eq!(image_url("//i0.hdslb.com/a.jpg").as_deref(), Some("https://i0.hdslb.com/a.jpg"));
        for other in ["https://example.test/a.jpg", "https://hdslb.com.example.test/a.jpg", "javascript:alert(1)", ""] {
            assert_eq!(image_url(other), None);
        }
    }
}
