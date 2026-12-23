//! QR code login, the same flow the Bilibili website uses.

use std::collections::BTreeMap;

use reqwest::header::{HeaderMap, SET_COOKIE, USER_AGENT};
use serde::{Deserialize, Serialize};

use crate::secrets;

const QR_GENERATE_URL: &str = "https://passport.bilibili.com/x/passport-login/web/qrcode/generate";
const QR_POLL_URL: &str = "https://passport.bilibili.com/x/passport-login/web/qrcode/poll";
pub(super) const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const KEYCHAIN_ACCOUNT: &str = "bilibili-login";
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

fn http_client() -> Result<reqwest::Client, LoginError> {
    Ok(reqwest::Client::builder().timeout(REQUEST_TIMEOUT).build()?)
}

const POLL_CODE_DONE: i64 = 0;
const POLL_CODE_EXPIRED: i64 = 86038;
const POLL_CODE_SCANNED: i64 = 86090;
const POLL_CODE_WAITING: i64 = 86101;

/// Error codes are stable strings; the front end maps them to translated text.
#[derive(Debug, thiserror::Error)]
pub enum LoginError {
    #[error("network")]
    Network(#[from] reqwest::Error),
    #[error("keychain")]
    Keychain(#[from] keyring::Error),
    #[error("unexpected")]
    Unexpected,
}

impl Serialize for LoginError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCode {
    pub url: String,
    #[serde(alias = "qrcode_key")]
    pub qrcode_key: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum QrPollState {
    Waiting,
    Scanned,
    Expired,
    Done,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginCookies {
    pub sessdata: String,
    pub bili_jct: String,
    pub dede_user_id: String,
    pub refresh_token: String,
    /// Device cookies Bilibili handed out (see `DEVICE_COOKIE_NAMES`), kept and
    /// sent back the way a browser does, so this install stays the same device
    /// to Bilibili from one run to the next.
    #[serde(default)]
    pub device: BTreeMap<String, String>,
}

/// The cookies by which Bilibili recognizes a device. Only these are kept from answers.
pub const DEVICE_COOKIE_NAMES: [&str; 4] = ["buvid3", "buvid4", "b_nut", "LIVE_BUVID"];

/// The device cookies among the `Set-Cookie` headers of an answer.
pub fn device_cookies_in(headers: &HeaderMap) -> BTreeMap<String, String> {
    let set_cookies = set_cookie_values(headers);
    DEVICE_COOKIE_NAMES
        .iter()
        .filter_map(|name| Some(((*name).to_owned(), cookie_value(&set_cookies, name)?.to_owned())))
        .collect()
}

pub fn save_cookies(cookies: &LoginCookies) -> Result<(), LoginError> {
    let serialized = serde_json::to_string(cookies).map_err(|_| LoginError::Unexpected)?;
    Ok(secrets::save(KEYCHAIN_ACCOUNT, &serialized)?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginStatus {
    pub logged_in: bool,
    pub uid: Option<String>,
}

#[derive(Deserialize)]
struct ApiEnvelope<T> {
    code: i64,
    data: Option<T>,
}

#[derive(Deserialize)]
struct PollData {
    code: i64,
    #[serde(default)]
    refresh_token: String,
}

fn map_poll_code(code: i64) -> Result<QrPollState, LoginError> {
    match code {
        POLL_CODE_DONE => Ok(QrPollState::Done),
        POLL_CODE_EXPIRED => Ok(QrPollState::Expired),
        POLL_CODE_SCANNED => Ok(QrPollState::Scanned),
        POLL_CODE_WAITING => Ok(QrPollState::Waiting),
        _ => Err(LoginError::Unexpected),
    }
}

fn cookie_value<'a>(set_cookie_headers: &[&'a str], name: &str) -> Option<&'a str> {
    set_cookie_headers.iter().find_map(|header| {
        let pair = header.split(';').next()?;
        let (key, value) = pair.split_once('=')?;
        (key.trim() == name && !value.is_empty()).then_some(value.trim())
    })
}

fn extract_login_cookies(set_cookie_headers: &[&str], refresh_token: &str) -> Option<LoginCookies> {
    Some(LoginCookies {
        sessdata: cookie_value(set_cookie_headers, "SESSDATA")?.to_owned(),
        bili_jct: cookie_value(set_cookie_headers, "bili_jct")?.to_owned(),
        dede_user_id: cookie_value(set_cookie_headers, "DedeUserID")?.to_owned(),
        refresh_token: refresh_token.to_owned(),
        device: BTreeMap::new(),
    })
}

fn set_cookie_values(headers: &HeaderMap) -> Vec<&str> {
    headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect()
}

pub fn stored_cookies() -> Result<Option<LoginCookies>, LoginError> {
    let Some(raw) = secrets::load(KEYCHAIN_ACCOUNT)? else {
        return Ok(None);
    };
    Ok(serde_json::from_str(&raw).ok())
}

#[tauri::command]
pub async fn login_qr_start() -> Result<QrCode, LoginError> {
    let envelope: ApiEnvelope<QrCode> = http_client()?
        .get(QR_GENERATE_URL)
        .header(USER_AGENT, BROWSER_USER_AGENT)
        .send()
        .await?
        .json()
        .await?;
    match envelope {
        ApiEnvelope { code: 0, data: Some(qr_code) } => Ok(qr_code),
        _ => Err(LoginError::Unexpected),
    }
}

#[tauri::command]
pub async fn login_qr_poll(qrcode_key: String) -> Result<QrPollState, LoginError> {
    let response = http_client()?
        .get(QR_POLL_URL)
        .query(&[("qrcode_key", qrcode_key.as_str())])
        .header(USER_AGENT, BROWSER_USER_AGENT)
        .send()
        .await?;
    let headers = response.headers().clone();
    let envelope: ApiEnvelope<PollData> = response.json().await?;
    let data = envelope.data.ok_or(LoginError::Unexpected)?;
    let state = map_poll_code(data.code)?;
    if state == QrPollState::Done {
        let mut cookies = extract_login_cookies(&set_cookie_values(&headers), &data.refresh_token)
            .ok_or(LoginError::Unexpected)?;
        // Scanning again on the same computer is still the same device.
        cookies.device = stored_cookies().ok().flatten().map(|stored| stored.device).unwrap_or_default();
        cookies.device.extend(device_cookies_in(&headers));
        save_cookies(&cookies)?;
    }
    Ok(state)
}

#[tauri::command]
pub fn login_status() -> Result<LoginStatus, LoginError> {
    let cookies = stored_cookies()?;
    Ok(LoginStatus {
        logged_in: cookies.is_some(),
        uid: cookies.map(|cookies| cookies.dede_user_id),
    })
}

#[tauri::command]
pub fn logout() -> Result<(), LoginError> {
    Ok(secrets::delete(KEYCHAIN_ACCOUNT)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_poll_codes() {
        assert_eq!(map_poll_code(0).unwrap(), QrPollState::Done);
        assert_eq!(map_poll_code(86038).unwrap(), QrPollState::Expired);
        assert_eq!(map_poll_code(86090).unwrap(), QrPollState::Scanned);
        assert_eq!(map_poll_code(86101).unwrap(), QrPollState::Waiting);
    }

    #[test]
    fn rejects_unknown_poll_code() {
        assert!(map_poll_code(-412).is_err());
    }

    #[test]
    fn extracts_cookies_from_set_cookie_headers() {
        let headers = [
            "SESSDATA=abc%2C123; Path=/; Domain=bilibili.com; HttpOnly; Secure",
            "bili_jct=csrf-token; Path=/; Domain=bilibili.com",
            "DedeUserID=42; Path=/; Domain=bilibili.com",
            "DedeUserID__ckMd5=ffff; Path=/; Domain=bilibili.com",
        ];
        let cookies = extract_login_cookies(&headers, "refresh").unwrap();
        assert_eq!(
            cookies,
            LoginCookies {
                sessdata: "abc%2C123".into(),
                bili_jct: "csrf-token".into(),
                dede_user_id: "42".into(),
                refresh_token: "refresh".into(),
                device: BTreeMap::new(),
            }
        );
    }

    #[test]
    fn missing_cookie_means_no_login() {
        let headers = ["SESSDATA=abc; Path=/", "DedeUserID=42; Path=/"];
        assert!(extract_login_cookies(&headers, "refresh").is_none());
    }

    #[test]
    fn parses_generate_response() {
        let body = r#"{"code":0,"message":"0","ttl":1,"data":{"url":"https://example.test/scan?qrcode_key=k","qrcode_key":"k"}}"#;
        let envelope: ApiEnvelope<QrCode> = serde_json::from_str(body).unwrap();
        assert_eq!(envelope.data.unwrap().qrcode_key, "k");
    }
}
