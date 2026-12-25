//! Authenticated HTTP client for Bilibili's web interfaces, and the error
//! type every command in this module returns.

use std::sync::Mutex;

use reqwest::header::{HeaderMap, CONTENT_TYPE, COOKIE, REFERER, USER_AGENT};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::login::{self, LoginCookies, BROWSER_USER_AGENT};
use crate::logs;

const LIVE_API_BASE: &str = "https://api.live.bilibili.com";
const MAIN_API_BASE: &str = "https://api.bilibili.com";
const LIVE_REFERER: &str = "https://live.bilibili.com";
const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
const REQUEST_TIMEOUT_SECS: u64 = 15;
const LOG_SCOPE: &str = "bilibili";

const CODE_OK: i64 = 0;
const CODE_NOT_LOGGED_IN: i64 = -101;
const CODE_CSRF_REJECTED: i64 = -111;
const CODE_LIVE_AUTH_FAILED: i64 = 3;
const CODE_LIVE_TOKEN_INVALID: i64 = 65530;
const CODE_NEED_FACE_AUTH: i64 = 60024;
/// "This start needs identity verification": the same face check, asked per start.
const CODE_NEED_FACE_AUTH_THIS_START: i64 = 60043;
const CODE_AREA_UNAVAILABLE: i64 = 60009;
const CODE_REQUEST_BLOCKED: i64 = -412;
const CODE_OVER_LIMIT: i64 = -509;
const CODE_TOO_FREQUENT: i64 = -799;
const HTTP_STATUS_BLOCKED: u16 = 412;
const HTTP_STATUS_TOO_MANY: u16 = 429;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    Network,
    NotLoggedIn,
    LoginExpired,
    NeedFaceAuth,
    AreaNotAllowed,
    RateLimited,
    Unexpected,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::NotLoggedIn => "notLoggedIn",
            Self::LoginExpired => "loginExpired",
            Self::NeedFaceAuth => "needFaceAuth",
            Self::AreaNotAllowed => "areaNotAllowed",
            Self::RateLimited => "rateLimited",
            Self::Unexpected => "unexpected",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: ErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CommandError {
    pub fn new(code: ErrorCode) -> Self {
        Self { code, detail: None }
    }

    pub fn with_detail(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self { code, detail: Some(detail.into()) }
    }

    pub fn unexpected(detail: impl Into<String>) -> Self {
        Self::with_detail(ErrorCode::Unexpected, detail)
    }
}

impl From<reqwest::Error> for CommandError {
    fn from(error: reqwest::Error) -> Self {
        // The URL can carry signed query parameters, so it stays out of the log.
        logs::warn(LOG_SCOPE, &format!("request failed: {}", error.without_url()));
        Self::new(ErrorCode::Network)
    }
}

/// Base URLs of the two API hosts; tests point both at a mock server.
#[derive(Clone, Debug)]
pub struct Endpoints {
    pub live: String,
    pub main: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self { live: LIVE_API_BASE.to_owned(), main: MAIN_API_BASE.to_owned() }
    }
}

/// The `{ code, message, data }` envelope every interface answers with.
#[derive(Debug, Deserialize)]
pub struct ApiResponse {
    pub code: i64,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    msg: Option<String>,
    #[serde(default)]
    pub data: Value,
}

impl ApiResponse {
    fn server_message(&self) -> String {
        [&self.message, &self.msg]
            .into_iter()
            .flatten()
            .find(|text| !text.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("code {}", self.code))
    }

    pub fn into_result(self) -> Result<Value, CommandError> {
        if self.code == CODE_OK {
            return Ok(self.data);
        }
        Err(map_error_code(self.code, &self.server_message(), &self.data))
    }

    pub fn into_data<T: DeserializeOwned>(self) -> Result<T, CommandError> {
        serde_json::from_value(self.into_result()?)
            .map_err(|error| CommandError::unexpected(format!("unreadable response: {error}")))
    }
}

pub fn map_error_code(code: i64, message: &str, data: &Value) -> CommandError {
    match code {
        CODE_NOT_LOGGED_IN | CODE_CSRF_REJECTED | CODE_LIVE_AUTH_FAILED
        | CODE_LIVE_TOKEN_INVALID => CommandError::new(ErrorCode::LoginExpired),
        CODE_NEED_FACE_AUTH | CODE_NEED_FACE_AUTH_THIS_START => CommandError {
            code: ErrorCode::NeedFaceAuth,
            detail: face_auth_url(data),
        },
        CODE_AREA_UNAVAILABLE => CommandError::new(ErrorCode::AreaNotAllowed),
        CODE_REQUEST_BLOCKED | CODE_OVER_LIMIT | CODE_TOO_FREQUENT => {
            CommandError::new(ErrorCode::RateLimited)
        }
        _ => CommandError::unexpected(message),
    }
}

pub fn face_auth_url(data: &Value) -> Option<String> {
    data.get("qr")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
}

/// Percent-encodes like a browser form: unreserved characters stay, space becomes `+`.
fn form_component(value: &str) -> String {
    urlencoding::encode(value).replace("%20", "+")
}

pub fn form_encode(params: &[(&str, &str)]) -> String {
    params
        .iter()
        .map(|(key, value)| format!("{}={}", form_component(key), form_component(value)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Accepts a number or a numeric string; Bilibili mixes both for the same field.
pub fn lenient_u64(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.trim().parse().ok())
}

pub fn deserialize_lenient_u64<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let value = Value::deserialize(deserializer)?;
    lenient_u64(&value).ok_or_else(|| serde::de::Error::custom("expected a number"))
}

pub struct ApiClient {
    http: reqwest::Client,
    endpoints: Endpoints,
    /// Behind a lock because answers can add device cookies while requests are being built.
    cookies: Mutex<LoginCookies>,
    csrf: String,
    /// False in tests, which must not write to the real keychain.
    keeps_device_cookies: bool,
}

impl ApiClient {
    pub fn new(cookies: LoginCookies, endpoints: Endpoints) -> Result<Self, CommandError> {
        for secret in [&cookies.sessdata, &cookies.bili_jct, &cookies.refresh_token] {
            logs::register_secret(secret);
        }
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .build()?;
        let csrf = cookies.bili_jct.clone();
        Ok(Self { http, endpoints, cookies: Mutex::new(cookies), csrf, keeps_device_cookies: false })
    }

    pub fn from_keychain() -> Result<Self, CommandError> {
        let cookies = login::stored_cookies()
            .map_err(|error| CommandError::unexpected(error.to_string()))?
            .ok_or_else(|| CommandError::new(ErrorCode::NotLoggedIn))?;
        Ok(Self { keeps_device_cookies: true, ..Self::new(cookies, Endpoints::default())? })
    }

    fn login(&self) -> std::sync::MutexGuard<'_, LoginCookies> {
        self.cookies.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn device_cookie(&self, name: &str) -> Option<String> {
        self.login().device.get(name).cloned()
    }

    /// Keeps device cookies for later requests and later runs. Returns whether anything changed.
    pub fn remember_device_cookies(&self, found: impl IntoIterator<Item = (String, String)>) -> bool {
        let mut cookies = self.login();
        let mut is_changed = false;
        for (name, value) in found {
            if value.is_empty() || cookies.device.get(&name) == Some(&value) {
                continue;
            }
            cookies.device.insert(name, value);
            is_changed = true;
        }
        if is_changed && self.keeps_device_cookies {
            // Another client may have stored a device cookie this one has not seen yet.
            if let Ok(Some(stored)) = login::stored_cookies() {
                for (name, value) in stored.device {
                    cookies.device.entry(name).or_insert(value);
                }
            }
            if let Err(error) = login::save_cookies(&cookies) {
                logs::warn(LOG_SCOPE, &format!("device cookies not saved: {error}"));
            }
        }
        is_changed
    }

    fn keep_device_cookies_from(&self, headers: &HeaderMap) {
        let found = login::device_cookies_in(headers);
        if found.is_empty() {
            return;
        }
        let names = found.keys().cloned().collect::<Vec<_>>().join(", ");
        if self.remember_device_cookies(found) {
            logs::info(LOG_SCOPE, &format!("device cookies kept: {names}"));
        }
    }

    pub fn endpoints(&self) -> &Endpoints {
        &self.endpoints
    }

    pub fn csrf(&self) -> &str {
        &self.csrf
    }

    pub fn uid(&self) -> Result<u64, CommandError> {
        self.login()
            .dede_user_id
            .parse()
            .map_err(|_| CommandError::new(ErrorCode::LoginExpired))
    }

    fn cookie_header(&self, extra: Option<&str>) -> String {
        let cookies = self.login();
        let mut header = format!(
            "SESSDATA={}; bili_jct={}; DedeUserID={}",
            cookies.sessdata, cookies.bili_jct, cookies.dede_user_id
        );
        for (name, value) in &cookies.device {
            header.push_str(&format!("; {name}={value}"));
        }
        if let Some(extra) = extra {
            header.push_str(&format!("; {extra}"));
        }
        header
    }

    fn prepare(&self, request: reqwest::RequestBuilder, extra_cookie: Option<&str>) -> reqwest::RequestBuilder {
        request
            .header(USER_AGENT, BROWSER_USER_AGENT)
            .header(REFERER, LIVE_REFERER)
            .header(COOKIE, self.cookie_header(extra_cookie))
    }

    /// `query` is an already encoded query string (possibly signed), or empty.
    pub async fn get(
        &self,
        base: &str,
        path: &str,
        query: &str,
        extra_cookie: Option<&str>,
    ) -> Result<ApiResponse, CommandError> {
        let url = if query.is_empty() {
            format!("{base}{path}")
        } else {
            format!("{base}{path}?{query}")
        };
        let request = self.prepare(self.http.get(url), extra_cookie);
        self.execute("GET", path, request).await
    }

    /// `body` is an already encoded form body (possibly signed).
    pub async fn post_form(&self, base: &str, path: &str, body: String) -> Result<ApiResponse, CommandError> {
        let request = self
            .prepare(self.http.post(format!("{base}{path}")), None)
            .header(CONTENT_TYPE, FORM_CONTENT_TYPE)
            .body(body);
        self.execute("POST", path, request).await
    }

    /// `query` is an already encoded query string. The form is sent once and never repeated.
    pub async fn post_multipart(
        &self,
        base: &str,
        path: &str,
        query: &str,
        form: reqwest::multipart::Form,
    ) -> Result<ApiResponse, CommandError> {
        let request = self.prepare(self.http.post(format!("{base}{path}?{query}")), None).multipart(form);
        self.execute("POST", path, request).await
    }

    async fn execute(
        &self,
        method: &str,
        path: &str,
        request: reqwest::RequestBuilder,
    ) -> Result<ApiResponse, CommandError> {
        let response = request.send().await?;
        let status = response.status();
        self.keep_device_cookies_from(response.headers());
        let body = response.bytes().await?;
        let Ok(parsed) = serde_json::from_slice::<ApiResponse>(&body) else {
            logs::warn(LOG_SCOPE, &format!("{method} {path} -> http {status}, body is not JSON"));
            return Err(map_http_status(status.as_u16()));
        };
        let line = format!("{method} {path} -> code {}", parsed.code);
        if parsed.code == CODE_OK {
            logs::info(LOG_SCOPE, &line);
        } else {
            logs::warn(LOG_SCOPE, &format!("{line} ({})", parsed.server_message()));
        }
        Ok(parsed)
    }
}

fn map_http_status(status: u16) -> CommandError {
    match status {
        HTTP_STATUS_BLOCKED | HTTP_STATUS_TOO_MANY => CommandError::new(ErrorCode::RateLimited),
        _ => CommandError::unexpected(format!("http {status}")),
    }
}

#[cfg(test)]
pub mod test_support {
    use super::*;

    pub const TEST_CSRF: &str = "csrf-token-for-tests";
    pub const TEST_UID: u64 = 42;

    pub fn test_cookies() -> LoginCookies {
        LoginCookies {
            sessdata: "sessdata-for-tests".into(),
            bili_jct: TEST_CSRF.into(),
            dede_user_id: TEST_UID.to_string(),
            refresh_token: "refresh-for-tests".into(),
            device: Default::default(),
        }
    }

    pub fn test_client(base: &str) -> ApiClient {
        let endpoints = Endpoints { live: base.to_owned(), main: base.to_owned() };
        ApiClient::new(test_cookies(), endpoints).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::test_support::test_client;
    use super::*;

    fn mapped(code: i64) -> ErrorCode {
        map_error_code(code, "server says no", &Value::Null).code
    }

    #[test]
    fn maps_login_failures_to_login_expired() {
        for code in [-101, -111, 3, 65530] {
            assert_eq!(mapped(code), ErrorCode::LoginExpired);
        }
    }

    #[test]
    fn maps_face_auth_with_qr_url_as_detail() {
        let data = json!({ "qr": "https://example.test/face?token=1", "need_face_auth": true });
        let error = map_error_code(60024, "", &data);
        assert_eq!(error.code, ErrorCode::NeedFaceAuth);
        assert_eq!(error.detail.as_deref(), Some("https://example.test/face?token=1"));
    }

    #[test]
    fn the_per_start_identity_check_is_a_face_auth_request_too() {
        let data = json!({ "qr": "https://example.test/face?token=2" });
        let error = map_error_code(60043, "", &data);
        assert_eq!(error, CommandError::with_detail(ErrorCode::NeedFaceAuth, "https://example.test/face?token=2"));
        assert_eq!(map_error_code(60043, "", &json!({})).code, ErrorCode::NeedFaceAuth);
    }

    #[test]
    fn face_auth_without_url_has_no_detail() {
        assert_eq!(map_error_code(60024, "", &json!([])).detail, None);
    }

    #[test]
    fn maps_area_and_rate_limit_codes() {
        assert_eq!(mapped(60009), ErrorCode::AreaNotAllowed);
        for code in [-412, -509, -799] {
            assert_eq!(mapped(code), ErrorCode::RateLimited);
        }
    }

    #[test]
    fn unknown_code_keeps_the_server_message() {
        let error = map_error_code(60013, "region restricted", &Value::Null);
        assert_eq!(error, CommandError::unexpected("region restricted"));
    }

    #[test]
    fn error_serializes_as_camel_case_code_and_optional_detail() {
        let plain = serde_json::to_value(CommandError::new(ErrorCode::NotLoggedIn)).unwrap();
        assert_eq!(plain, json!({ "code": "notLoggedIn" }));
        let detailed = serde_json::to_value(CommandError::unexpected("boom")).unwrap();
        assert_eq!(detailed, json!({ "code": "unexpected", "detail": "boom" }));
    }

    #[test]
    fn serialized_code_matches_as_str() {
        for code in [
            ErrorCode::Network,
            ErrorCode::NotLoggedIn,
            ErrorCode::LoginExpired,
            ErrorCode::NeedFaceAuth,
            ErrorCode::AreaNotAllowed,
            ErrorCode::RateLimited,
            ErrorCode::Unexpected,
        ] {
            assert_eq!(serde_json::to_value(code).unwrap(), json!(code.as_str()));
        }
    }

    #[test]
    fn falls_back_to_msg_then_code_for_the_server_message() {
        let response: ApiResponse = serde_json::from_value(json!({ "code": 1, "message": "", "msg": "bad" })).unwrap();
        assert_eq!(response.into_result().unwrap_err(), CommandError::unexpected("bad"));
        let silent: ApiResponse = serde_json::from_value(json!({ "code": 1 })).unwrap();
        assert_eq!(silent.into_result().unwrap_err(), CommandError::unexpected("code 1"));
    }

    #[test]
    fn form_encoding_matches_browser_forms() {
        assert_eq!(form_encode(&[("a b", "c&d=e"), ("t", "x~y*")]), "a+b=c%26d%3De&t=x~y%2A");
    }

    #[test]
    fn lenient_numbers_accept_strings() {
        assert_eq!(lenient_u64(&json!("86")), Some(86));
        assert_eq!(lenient_u64(&json!(86)), Some(86));
        assert_eq!(lenient_u64(&json!("x")), None);
    }

    #[tokio::test]
    async fn sends_login_cookies_user_agent_and_referer() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/ping"))
            .and(header("cookie", "SESSDATA=sessdata-for-tests; bili_jct=csrf-token-for-tests; DedeUserID=42; buvid3=abc"))
            .and(header("referer", LIVE_REFERER))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "data": { "ok": true } })))
            .expect(1)
            .mount(&server)
            .await;
        let client = test_client(&server.uri());
        let data = client.get(&server.uri(), "/ping", "", Some("buvid3=abc")).await.unwrap().into_result().unwrap();
        assert_eq!(data, json!({ "ok": true }));
        let requests = server.received_requests().await.unwrap();
        assert_eq!(requests[0].headers.get("user-agent").unwrap(), BROWSER_USER_AGENT);
    }

    #[tokio::test]
    async fn blocked_http_status_without_json_is_rate_limited() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(412).set_body_string("<html>blocked</html>"))
            .mount(&server)
            .await;
        let client = test_client(&server.uri());
        let error = client.get(&server.uri(), "/ping", "", None).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::RateLimited);
    }

    #[tokio::test]
    async fn unreachable_server_is_a_network_error() {
        let client = test_client("http://127.0.0.1:1");
        let error = client.get("http://127.0.0.1:1", "/ping", "", None).await.unwrap_err();
        assert_eq!(error, CommandError::new(ErrorCode::Network));
    }

    #[tokio::test]
    async fn device_cookies_from_an_answer_are_sent_back_on_later_requests() {
        let server = MockServer::start().await;
        let answer = ResponseTemplate::new(200)
            .set_body_json(json!({ "code": 0, "data": {} }))
            .append_header("set-cookie", "LIVE_BUVID=AUTO123; Path=/; Domain=example.test; Max-Age=31536000")
            .append_header("set-cookie", "tracking=nope; Path=/");
        Mock::given(method("GET")).and(path("/first")).respond_with(answer).mount(&server).await;
        Mock::given(method("GET"))
            .and(path("/second"))
            .and(header("cookie", "SESSDATA=sessdata-for-tests; bili_jct=csrf-token-for-tests; DedeUserID=42; LIVE_BUVID=AUTO123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "data": {} })))
            .expect(1)
            .mount(&server)
            .await;
        let client = test_client(&server.uri());
        client.get(&server.uri(), "/first", "", None).await.unwrap();
        assert_eq!(client.device_cookie("LIVE_BUVID").as_deref(), Some("AUTO123"));
        assert_eq!(client.device_cookie("tracking"), None);
        client.get(&server.uri(), "/second", "", None).await.unwrap();
    }

    #[test]
    fn an_older_stored_login_without_device_cookies_still_loads() {
        let stored = r#"{"sessdata":"a","bili_jct":"b","dede_user_id":"1","refresh_token":"c"}"#;
        let cookies: LoginCookies = serde_json::from_str(stored).unwrap();
        assert!(cookies.device.is_empty());
    }
}
