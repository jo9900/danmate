//! The logged-in user's own live room: info, areas, title, start and stop.

use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::api::{
    deserialize_lenient_u64, face_auth_url, form_encode, ApiClient, CommandError, ErrorCode,
};
use super::app_sign::{signed_form, STREAMING_CLIENT_APP_KEY, STREAMING_CLIENT_APP_SECRET};
use super::wbi::WbiKeys;
use crate::events::now_ms;
use crate::logs;

const NAV_PATH: &str = "/x/web-interface/nav";
const MASTER_INFO_PATH: &str = "/live_user/v1/Master/info";
const ROOM_INFO_PATH: &str = "/room/v1/Room/get_info";
const AREA_LIST_PATH: &str = "/room/v1/Area/getList";
const ROOM_UPDATE_PATH: &str = "/room/v1/Room/update";
const START_LIVE_PATH: &str = "/room/v1/Room/startLive";
const STOP_LIVE_PATH: &str = "/room/v1/Room/stopLive";
pub const DEVICE_ID_PATH: &str = "/x/web-frontend/getbuvid";
const DEVICE_ID_COOKIE: &str = "buvid3";
const FACE_AUTH_STATUS_PATH: &str = "/xlive/app-blink/v1/preLive/IsUserIdentifiedByFaceAuth";
/// Bilibili's own verification page, opened in its phone app by scanning the address as a QR code.
const FACE_AUTH_PAGE: &str = "https://www.bilibili.com/blackboard/live/face-auth-middle.html";
const FACE_AUTH_SOURCE_EVENT: &str = "400";
const CLIENT_VERSION_PATH: &str = "/xlive/app-blink/v1/liveVersionInfo/getHomePageLiveVersion";

const STREAMING_CLIENT_PLATFORM: &str = "pc_link";
const CLIENT_SYSTEM_VERSION: &str = "2";
const FALLBACK_CLIENT_VERSION: &str = "7.19.0.9432";
const FALLBACK_CLIENT_BUILD: u64 = 9432;
const LIVE_STATUS_LIVE: u8 = 1;
const UPDATE_CODE_TOO_FREQUENT: i64 = -1;
const NO_LIVE_ROOM: &str = "noLiveRoom";
const LOG_SCOPE: &str = "bilibili";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomInfo {
    pub room_id: u64,
    pub title: String,
    pub area_id: u64,
    pub area_name: String,
    pub parent_area_id: u64,
    pub parent_area_name: String,
    pub is_live: bool,
    pub user_name: String,
    pub follower_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Area {
    pub id: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AreaGroup {
    pub id: u64,
    pub name: String,
    pub areas: Vec<Area>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    pub server: String,
    pub key: String,
    /// Set when the stream started but the new title could not be saved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_error: Option<CommandError>,
}

/// What the nav interface says about the session. The signing keys are
/// present even when the login is no longer valid.
pub struct NavInfo {
    pub user_name: String,
    pub wbi_keys: Option<WbiKeys>,
}

#[derive(Deserialize)]
struct NavData {
    #[serde(default, rename = "isLogin")]
    is_login: bool,
    #[serde(default)]
    uname: String,
    wbi_img: Option<WbiImage>,
}

#[derive(Deserialize)]
struct WbiImage {
    img_url: String,
    sub_url: String,
}

#[derive(Deserialize)]
struct MasterData {
    #[serde(default)]
    follower_num: u64,
    #[serde(default)]
    room_id: u64,
}

#[derive(Deserialize)]
struct RoomData {
    room_id: u64,
    title: String,
    area_id: u64,
    area_name: String,
    parent_area_id: u64,
    parent_area_name: String,
    live_status: u8,
}

#[derive(Deserialize)]
struct RawAreaGroup {
    #[serde(deserialize_with = "deserialize_lenient_u64")]
    id: u64,
    name: String,
    #[serde(default)]
    list: Vec<RawArea>,
}

#[derive(Deserialize)]
struct RawArea {
    #[serde(deserialize_with = "deserialize_lenient_u64")]
    id: u64,
    name: String,
}

#[derive(Deserialize)]
struct StartLiveData {
    rtmp: Option<RtmpTarget>,
}

#[derive(Deserialize)]
struct RtmpTarget {
    addr: String,
    code: String,
}

#[derive(Deserialize)]
struct ClientVersionData {
    curr_version: String,
    build: u64,
}

struct ClientVersion {
    version: String,
    build: u64,
}

/// The face check Bilibili asked for last, kept so its outcome can be looked up
/// without fetching the room again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingFaceAuth {
    room_id: u64,
    code: i64,
}

fn pending_face_auth() -> &'static Mutex<Option<PendingFaceAuth>> {
    static PENDING: OnceLock<Mutex<Option<PendingFaceAuth>>> = OnceLock::new();
    PENDING.get_or_init(Mutex::default)
}

fn set_pending_face_auth(pending: Option<PendingFaceAuth>) {
    *pending_face_auth().lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = pending;
}

#[derive(Deserialize)]
struct FaceAuthStatusData {
    #[serde(default)]
    is_identified: bool,
}

/// The address to show as a QR code when the answer carried none.
fn face_auth_page_url(uid: u64) -> String {
    format!("{FACE_AUTH_PAGE}?source_event={FACE_AUTH_SOURCE_EVENT}&mid={uid}")
}

/// A refused start that asks for a face check: remembers it and makes sure
/// there is an address the account owner can open on their phone.
fn with_face_auth_link(error: CommandError, client: &ApiClient, room_id: u64, code: i64) -> CommandError {
    if error.code != ErrorCode::NeedFaceAuth {
        return error;
    }
    set_pending_face_auth(Some(PendingFaceAuth { room_id, code }));
    let source = if error.detail.is_some() { "sent by the server" } else { "built here" };
    logs::warn(LOG_SCOPE, &format!("start refused with code {code}: face verification required, link {source}"));
    let detail = error.detail.or_else(|| client.uid().ok().map(face_auth_page_url));
    CommandError { code: ErrorCode::NeedFaceAuth, detail }
}

/// Whether the account owner has finished the face check asked for by the last refused start.
pub async fn face_auth_done(client: &ApiClient) -> Result<bool, CommandError> {
    let pending = *pending_face_auth().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match pending {
        Some(pending) => face_auth_status(client, pending).await,
        None => Ok(false),
    }
}

async fn face_auth_status(client: &ApiClient, pending: PendingFaceAuth) -> Result<bool, CommandError> {
    let body = form_encode(&[
        ("room_id", &pending.room_id.to_string()),
        ("face_auth_code", &pending.code.to_string()),
        ("csrf", client.csrf()),
        ("csrf_token", client.csrf()),
        ("visit_id", ""),
    ]);
    let status: FaceAuthStatusData = client
        .post_form(&client.endpoints().live, FACE_AUTH_STATUS_PATH, body)
        .await?
        .into_data()?;
    Ok(status.is_identified)
}

#[derive(Deserialize)]
struct DeviceIdData {
    buvid: String,
}

/// The device id this install presents to Bilibili: asked for once, then kept
/// and reused, the way a browser keeps the one it was given on its first visit.
pub async fn ensure_device_id(client: &ApiClient) -> Result<String, CommandError> {
    if let Some(known) = client.device_cookie(DEVICE_ID_COOKIE) {
        return Ok(known);
    }
    let data: DeviceIdData = client
        .get(&client.endpoints().main, DEVICE_ID_PATH, "", None)
        .await?
        .into_data()?;
    client.remember_device_cookies([(DEVICE_ID_COOKIE.to_owned(), data.buvid.clone())]);
    Ok(data.buvid)
}

fn now_secs() -> u64 {
    now_ms() / 1000
}

/// Fails with `loginExpired` when the stored cookies are no longer accepted.
pub async fn fetch_nav(client: &ApiClient) -> Result<NavInfo, CommandError> {
    let response = client.get(&client.endpoints().main, NAV_PATH, "", None).await?;
    let nav: Option<NavData> = serde_json::from_value(response.data.clone()).ok();
    let Some(nav) = nav.filter(|nav| nav.is_login) else {
        response.into_result()?;
        return Err(CommandError::new(ErrorCode::LoginExpired));
    };
    Ok(NavInfo {
        user_name: nav.uname,
        wbi_keys: nav.wbi_img.and_then(|image| WbiKeys::from_urls(&image.img_url, &image.sub_url)),
    })
}

async fn fetch_master(client: &ApiClient) -> Result<MasterData, CommandError> {
    let query = form_encode(&[("uid", &client.uid()?.to_string())]);
    let master: MasterData = client
        .get(&client.endpoints().live, MASTER_INFO_PATH, &query, None)
        .await?
        .into_data()?;
    if master.room_id == 0 {
        return Err(CommandError::unexpected(NO_LIVE_ROOM));
    }
    Ok(master)
}

async fn fetch_room(client: &ApiClient, room_id: u64) -> Result<RoomData, CommandError> {
    let query = form_encode(&[("room_id", &room_id.to_string())]);
    client.get(&client.endpoints().live, ROOM_INFO_PATH, &query, None).await?.into_data()
}

/// The real (long) id of the logged-in user's room.
pub async fn own_room_id(client: &ApiClient) -> Result<u64, CommandError> {
    let master = fetch_master(client).await?;
    Ok(fetch_room(client, master.room_id).await?.room_id)
}

pub async fn fetch_room_info(client: &ApiClient) -> Result<RoomInfo, CommandError> {
    let nav = fetch_nav(client).await?;
    let master = fetch_master(client).await?;
    let room = fetch_room(client, master.room_id).await?;
    Ok(RoomInfo {
        room_id: room.room_id,
        title: room.title,
        area_id: room.area_id,
        area_name: room.area_name,
        parent_area_id: room.parent_area_id,
        parent_area_name: room.parent_area_name,
        is_live: room.live_status == LIVE_STATUS_LIVE,
        user_name: nav.user_name,
        follower_count: master.follower_num,
    })
}

pub async fn fetch_area_list(client: &ApiClient) -> Result<Vec<AreaGroup>, CommandError> {
    let groups: Vec<RawAreaGroup> = client
        .get(&client.endpoints().live, AREA_LIST_PATH, "", None)
        .await?
        .into_data()?;
    Ok(groups.into_iter().map(into_area_group).collect())
}

fn into_area_group(raw: RawAreaGroup) -> AreaGroup {
    AreaGroup {
        id: raw.id,
        name: raw.name,
        areas: raw.list.into_iter().map(|area| Area { id: area.id, name: area.name }).collect(),
    }
}

async fn update_room_title(client: &ApiClient, room_id: u64, title: &str) -> Result<(), CommandError> {
    let body = form_encode(&[
        ("room_id", &room_id.to_string()),
        ("title", title),
        ("csrf", client.csrf()),
        ("csrf_token", client.csrf()),
    ]);
    let response = client.post_form(&client.endpoints().live, ROOM_UPDATE_PATH, body).await?;
    if response.code == UPDATE_CODE_TOO_FREQUENT {
        return Err(CommandError::new(ErrorCode::RateLimited));
    }
    response.into_result().map(|_| ())
}

pub async fn update_title(client: &ApiClient, title: &str) -> Result<(), CommandError> {
    let room_id = own_room_id(client).await?;
    update_room_title(client, room_id, title).await
}

/// The streaming client's current version; the documented one is used when
/// the lookup fails, because the server only checks that a version is present.
async fn fetch_client_version(client: &ApiClient) -> ClientVersion {
    let query = signed_form(
        &[("system_version", CLIENT_SYSTEM_VERSION), ("ts", &now_secs().to_string())],
        STREAMING_CLIENT_APP_KEY,
        STREAMING_CLIENT_APP_SECRET,
    );
    let fetched = match client.get(&client.endpoints().live, CLIENT_VERSION_PATH, &query, None).await {
        Ok(response) => response.into_data::<ClientVersionData>().ok(),
        Err(_) => None,
    };
    match fetched {
        Some(data) => ClientVersion { version: data.curr_version, build: data.build },
        None => ClientVersion { version: FALLBACK_CLIENT_VERSION.to_owned(), build: FALLBACK_CLIENT_BUILD },
    }
}

fn stream_info_from(data: Value) -> Result<StreamInfo, CommandError> {
    let face_auth = face_auth_url(&data);
    let parsed: Option<StartLiveData> = serde_json::from_value(data).ok();
    let target = parsed.and_then(|data| data.rtmp).filter(|rtmp| !rtmp.addr.is_empty());
    let Some(target) = target else {
        return Err(match face_auth {
            Some(url) => CommandError::with_detail(ErrorCode::NeedFaceAuth, url),
            None => CommandError::unexpected("no stream address in response"),
        });
    };
    logs::register_secret(&target.code);
    Ok(StreamInfo { server: target.addr, key: target.code, title_error: None })
}

/// Saves the title only when it differs from the current one. A refused title
/// must not keep the stream from starting, so only a lost login is an error.
async fn save_title_before_start(
    client: &ApiClient,
    room: &RoomData,
    title: &str,
) -> Result<Option<CommandError>, CommandError> {
    if room.title == title {
        return Ok(None);
    }
    match update_room_title(client, room.room_id, title).await {
        Ok(()) => Ok(None),
        Err(error) if matches!(error.code, ErrorCode::LoginExpired | ErrorCode::NotLoggedIn) => Err(error),
        Err(error) => {
            logs::warn(LOG_SCOPE, &format!("title not saved before start: {}", error.code.as_str()));
            Ok(Some(error))
        }
    }
}

pub async fn start_live(client: &ApiClient, area_id: u64, title: &str) -> Result<StreamInfo, CommandError> {
    let master = fetch_master(client).await?;
    let room = fetch_room(client, master.room_id).await?;
    let room_id = room.room_id;
    let title_error = save_title_before_start(client, &room, title).await?;
    // A start without a known device id still works, so a failed lookup is not an error.
    let _ = ensure_device_id(client).await;
    let version = fetch_client_version(client).await;
    let body = signed_form(
        &[
            ("room_id", &room_id.to_string()),
            ("area_v2", &area_id.to_string()),
            ("platform", STREAMING_CLIENT_PLATFORM),
            ("version", &version.version),
            ("build", &version.build.to_string()),
            ("ts", &now_secs().to_string()),
            ("csrf", client.csrf()),
            ("csrf_token", client.csrf()),
        ],
        STREAMING_CLIENT_APP_KEY,
        STREAMING_CLIENT_APP_SECRET,
    );
    let response = client.post_form(&client.endpoints().live, START_LIVE_PATH, body).await?;
    let code = response.code;
    let stream = response
        .into_result()
        .and_then(stream_info_from)
        .map_err(|error| with_face_auth_link(error, client, room_id, code))?;
    set_pending_face_auth(None);
    logs::info(LOG_SCOPE, &format!("stream started in area {area_id}"));
    Ok(StreamInfo { title_error, ..stream })
}

pub async fn stop_live(client: &ApiClient) -> Result<(), CommandError> {
    let room_id = own_room_id(client).await?;
    let body = form_encode(&[
        ("platform", STREAMING_CLIENT_PLATFORM),
        ("room_id", &room_id.to_string()),
        ("csrf", client.csrf()),
        ("csrf_token", client.csrf()),
    ]);
    client
        .post_form(&client.endpoints().live, STOP_LIVE_PATH, body)
        .await?
        .into_result()?;
    logs::info(LOG_SCOPE, "stream stopped");
    Ok(())
}

#[tauri::command]
pub async fn room_info() -> Result<RoomInfo, CommandError> {
    fetch_room_info(&ApiClient::from_keychain()?).await
}

#[tauri::command]
pub async fn area_list() -> Result<Vec<AreaGroup>, CommandError> {
    fetch_area_list(&ApiClient::from_keychain()?).await
}

#[tauri::command]
pub async fn live_start(area_id: u64, title: String) -> Result<StreamInfo, CommandError> {
    start_live(&ApiClient::from_keychain()?, area_id, &title).await
}

#[tauri::command]
pub async fn live_face_auth_done() -> Result<bool, CommandError> {
    face_auth_done(&ApiClient::from_keychain()?).await
}

#[tauri::command]
pub async fn live_stop() -> Result<(), CommandError> {
    stop_live(&ApiClient::from_keychain()?).await
}

#[tauri::command]
pub async fn live_update_title(title: String) -> Result<(), CommandError> {
    update_title(&ApiClient::from_keychain()?, &title).await
}

#[cfg(test)]
pub mod test_support {
    use serde_json::json;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::unofficial::api::test_support::TEST_UID;

    pub const TEST_ROOM_ID: u64 = 5441;
    pub const TEST_SHORT_ROOM_ID: u64 = 528;

    pub fn ok(data: Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({ "code": 0, "message": "0", "data": data }))
    }

    pub fn failure(code: i64, message: &str, data: Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({ "code": code, "message": message, "data": data }))
    }

    pub async fn mount_nav(server: &MockServer) {
        let data = json!({
            "isLogin": true,
            "mid": TEST_UID,
            "uname": "streamer",
            "wbi_img": {
                "img_url": "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png",
                "sub_url": "https://i0.hdslb.com/bfs/wbi/4932caff0ff746eab6f01bf08b70ac45.png"
            }
        });
        Mock::given(method("GET")).and(path(NAV_PATH)).respond_with(ok(data)).mount(server).await;
    }

    pub async fn mount_own_room(server: &MockServer) {
        let master = json!({
            "info": { "uid": TEST_UID, "uname": "streamer" },
            "follower_num": 2448366,
            "room_id": TEST_SHORT_ROOM_ID
        });
        Mock::given(method("GET"))
            .and(path(MASTER_INFO_PATH))
            .and(query_param("uid", TEST_UID.to_string()))
            .respond_with(ok(master))
            .mount(server)
            .await;
        let room = json!({
            "uid": TEST_UID,
            "room_id": TEST_ROOM_ID,
            "short_id": TEST_SHORT_ROOM_ID,
            "attention": 2448366,
            "live_status": 1,
            "area_id": 236,
            "parent_area_id": 6,
            "parent_area_name": "Console",
            "title": "Game night",
            "area_name": "Console games"
        });
        Mock::given(method("GET"))
            .and(path(ROOM_INFO_PATH))
            .and(query_param("room_id", TEST_SHORT_ROOM_ID.to_string()))
            .respond_with(ok(room))
            .mount(server)
            .await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::matchers::{body_string_contains, method, path, query_param};
    use wiremock::{Mock, MockServer};

    use super::test_support::*;
    use super::*;
    use crate::unofficial::api::test_support::{test_client, TEST_CSRF};

    const STREAM_KEY: &str = "?streamname=live_42_32373699&key=e03061d4a7529d8eaa322dc4d330ca1c&schedule=rtmp&pflag=11";
    const STREAM_SERVER: &str = "rtmp://live-push.bilivideo.com/live-bvc/";

    fn csrf_field() -> String {
        format!("csrf={TEST_CSRF}")
    }

    async fn mount_title_update(server: &MockServer) {
        Mock::given(method("POST"))
            .and(path(ROOM_UPDATE_PATH))
            .and(body_string_contains(csrf_field()))
            .and(body_string_contains(format!("room_id={TEST_ROOM_ID}")))
            .and(body_string_contains("title=Game+night+%232"))
            .respond_with(ok(json!({ "sub_session_key": "", "audit_info": { "audit_title_status": 2 } })))
            .expect(1)
            .mount(server)
            .await;
    }

    async fn mount_client_version(server: &MockServer) {
        Mock::given(method("GET"))
            .and(path(CLIENT_VERSION_PATH))
            .and(query_param("appkey", STREAMING_CLIENT_APP_KEY))
            .respond_with(ok(json!({ "curr_version": "8.19.1.11820", "build": 11820 })))
            .mount(server)
            .await;
    }

    fn start_live_success() -> Value {
        json!({
            "change": 1,
            "status": "LIVE",
            "rtmp": { "type": 1, "addr": STREAM_SERVER, "code": STREAM_KEY, "provider": "live" },
            "protocols": [{ "protocol": "rtmp", "addr": STREAM_SERVER, "code": STREAM_KEY }],
            "qr": "",
            "need_face_auth": false
        })
    }

    #[tokio::test]
    async fn room_info_combines_nav_master_and_room() {
        let server = MockServer::start().await;
        mount_nav(&server).await;
        mount_own_room(&server).await;
        let info = fetch_room_info(&test_client(&server.uri())).await.unwrap();
        assert_eq!(
            info,
            RoomInfo {
                room_id: TEST_ROOM_ID,
                title: "Game night".into(),
                area_id: 236,
                area_name: "Console games".into(),
                parent_area_id: 6,
                parent_area_name: "Console".into(),
                is_live: true,
                user_name: "streamer".into(),
                follower_count: 2448366,
            }
        );
        let wire = serde_json::to_value(&info).unwrap();
        assert_eq!(wire["roomId"], TEST_ROOM_ID);
        assert_eq!(wire["parentAreaName"], "Console");
        assert_eq!(wire["followerCount"], 2448366);
    }

    #[tokio::test]
    async fn room_info_reports_expired_login() {
        let server = MockServer::start().await;
        let data = json!({ "isLogin": false, "wbi_img": { "img_url": "", "sub_url": "" } });
        Mock::given(method("GET"))
            .and(path(NAV_PATH))
            .respond_with(failure(-101, "not logged in", data))
            .mount(&server)
            .await;
        let error = fetch_room_info(&test_client(&server.uri())).await.unwrap_err();
        assert_eq!(error, CommandError::new(ErrorCode::LoginExpired));
    }

    #[tokio::test]
    async fn account_without_a_room_is_reported() {
        let server = MockServer::start().await;
        mount_nav(&server).await;
        Mock::given(method("GET"))
            .and(path(MASTER_INFO_PATH))
            .respond_with(ok(json!({ "follower_num": 3, "room_id": 0 })))
            .mount(&server)
            .await;
        let error = fetch_room_info(&test_client(&server.uri())).await.unwrap_err();
        assert_eq!(error, CommandError::unexpected(NO_LIVE_ROOM));
    }

    #[tokio::test]
    async fn area_list_accepts_string_ids() {
        let server = MockServer::start().await;
        let data = json!([
            { "id": 2, "name": "Online games", "list": [
                { "id": "86", "parent_id": "2", "name": "League", "hot_status": 1 },
                { "id": "252", "parent_id": "2", "name": "Tarkov", "hot_status": 1 }
            ]},
            { "id": 6, "name": "Console", "list": [{ "id": "236", "parent_id": "6", "name": "Console games" }] }
        ]);
        Mock::given(method("GET")).and(path(AREA_LIST_PATH)).respond_with(ok(data)).mount(&server).await;
        let groups = fetch_area_list(&test_client(&server.uri())).await.unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].areas[1], Area { id: 252, name: "Tarkov".into() });
        let wire = serde_json::to_value(&groups).unwrap();
        assert_eq!(wire[1], json!({ "id": 6, "name": "Console", "areas": [{ "id": 236, "name": "Console games" }] }));
    }

    #[tokio::test]
    async fn live_start_sets_title_then_returns_server_and_key() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("POST"))
            .and(path(START_LIVE_PATH))
            .and(body_string_contains(csrf_field()))
            .and(body_string_contains(format!("room_id={TEST_ROOM_ID}")))
            .and(body_string_contains("area_v2=236"))
            .and(body_string_contains("platform=pc_link"))
            .and(body_string_contains("version=8.19.1.11820"))
            .and(body_string_contains("build=11820"))
            .and(body_string_contains(format!("appkey={STREAMING_CLIENT_APP_KEY}")))
            .and(body_string_contains("&sign="))
            .respond_with(ok(start_live_success()))
            .expect(1)
            .mount(&server)
            .await;
        let stream = start_live(&test_client(&server.uri()), 236, "Game night #2").await.unwrap();
        assert_eq!(stream, StreamInfo { server: STREAM_SERVER.into(), key: STREAM_KEY.into(), title_error: None });
        logs::info("test", &format!("pushing to {STREAM_KEY}"));
        assert!(!logs::dump().contains(STREAM_KEY));
    }

    #[tokio::test]
    async fn live_start_signature_covers_the_whole_body() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("POST")).and(path(START_LIVE_PATH)).respond_with(ok(start_live_success())).mount(&server).await;
        start_live(&test_client(&server.uri()), 236, "Game night #2").await.unwrap();
        let requests = server.received_requests().await.unwrap();
        let request = requests.iter().find(|request| request.url.path() == START_LIVE_PATH).unwrap();
        let body = String::from_utf8(request.body.clone()).unwrap();
        let (unsigned, signature) = body.rsplit_once("&sign=").unwrap();
        let expected = crate::unofficial::wbi::md5_hex(&format!("{unsigned}{STREAMING_CLIENT_APP_SECRET}"));
        assert_eq!(signature, expected);
    }

    #[tokio::test]
    async fn live_start_uses_documented_version_when_lookup_fails() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        Mock::given(method("POST"))
            .and(path(START_LIVE_PATH))
            .and(body_string_contains(format!("version={FALLBACK_CLIENT_VERSION}")))
            .and(body_string_contains(format!("build={FALLBACK_CLIENT_BUILD}")))
            .respond_with(ok(start_live_success()))
            .expect(1)
            .mount(&server)
            .await;
        start_live(&test_client(&server.uri()), 236, "Game night #2").await.unwrap();
    }

    #[tokio::test]
    async fn live_start_maps_face_verification_with_its_url() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        mount_client_version(&server).await;
        let data = json!({ "qr": "https://example.test/face?code=abc", "need_face_auth": true });
        Mock::given(method("POST"))
            .and(path(START_LIVE_PATH))
            .respond_with(failure(60024, "face verification required", data))
            .mount(&server)
            .await;
        let error = start_live(&test_client(&server.uri()), 236, "Game night #2").await.unwrap_err();
        assert_eq!(error, CommandError::with_detail(ErrorCode::NeedFaceAuth, "https://example.test/face?code=abc"));
    }

    #[tokio::test]
    async fn per_start_identity_check_gets_a_link_and_can_be_followed_up() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("POST"))
            .and(path(START_LIVE_PATH))
            .respond_with(failure(60043, "identity check needed for this start", json!({})))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(FACE_AUTH_STATUS_PATH))
            .and(body_string_contains(format!("room_id={TEST_ROOM_ID}")))
            .and(body_string_contains("face_auth_code=60043"))
            .and(body_string_contains(csrf_field()))
            .respond_with(ok(json!({ "is_identified": true })))
            .expect(1)
            .mount(&server)
            .await;
        let client = test_client(&server.uri());
        let error = start_live(&client, 236, "Game night #2").await.unwrap_err();
        let expected = format!("https://www.bilibili.com/blackboard/live/face-auth-middle.html?source_event=400&mid={}", crate::unofficial::api::test_support::TEST_UID);
        assert_eq!(error, CommandError::with_detail(ErrorCode::NeedFaceAuth, expected));
        // Asked with the pending check spelled out: other tests share the remembered one.
        let pending = PendingFaceAuth { room_id: TEST_ROOM_ID, code: 60043 };
        assert!(face_auth_status(&client, pending).await.unwrap());
    }

    #[tokio::test]
    async fn live_start_presents_a_device_id_it_asked_for_once() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("GET"))
            .and(path(DEVICE_ID_PATH))
            .respond_with(ok(json!({ "buvid": "DEVICE-1" })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(START_LIVE_PATH))
            .and(wiremock::matchers::header(
                "cookie",
                "SESSDATA=sessdata-for-tests; bili_jct=csrf-token-for-tests; DedeUserID=42; buvid3=DEVICE-1",
            ))
            .respond_with(ok(start_live_success()))
            .expect(2)
            .mount(&server)
            .await;
        let client = test_client(&server.uri());
        start_live(&client, 236, "Game night").await.unwrap();
        start_live(&client, 236, "Game night").await.unwrap();
    }

    #[tokio::test]
    async fn live_start_maps_unavailable_area() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("POST"))
            .and(path(START_LIVE_PATH))
            .respond_with(failure(60009, "area gone", json!([])))
            .mount(&server)
            .await;
        let error = start_live(&test_client(&server.uri()), 1, "Game night #2").await.unwrap_err();
        assert_eq!(error, CommandError::new(ErrorCode::AreaNotAllowed));
    }

    #[tokio::test]
    async fn live_start_goes_on_when_the_title_is_rejected() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("POST"))
            .and(path(ROOM_UPDATE_PATH))
            .respond_with(failure(-1, "too frequent", json!([])))
            .mount(&server)
            .await;
        Mock::given(method("POST")).and(path(START_LIVE_PATH)).respond_with(ok(start_live_success())).expect(1).mount(&server).await;
        let stream = start_live(&test_client(&server.uri()), 236, "title").await.unwrap();
        assert_eq!(stream.title_error, Some(CommandError::new(ErrorCode::RateLimited)));
        let wire = serde_json::to_value(&stream).unwrap();
        assert_eq!(wire["titleError"], json!({ "code": "rateLimited" }));
    }

    #[tokio::test]
    async fn live_start_stops_when_the_login_expired_while_saving_the_title() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        Mock::given(method("POST"))
            .and(path(ROOM_UPDATE_PATH))
            .respond_with(failure(-101, "not logged in", json!([])))
            .mount(&server)
            .await;
        Mock::given(method("POST")).and(path(START_LIVE_PATH)).respond_with(ok(start_live_success())).expect(0).mount(&server).await;
        let error = start_live(&test_client(&server.uri()), 236, "title").await.unwrap_err();
        assert_eq!(error, CommandError::new(ErrorCode::LoginExpired));
    }

    #[tokio::test]
    async fn live_start_leaves_an_unchanged_title_alone() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_client_version(&server).await;
        Mock::given(method("POST")).and(path(ROOM_UPDATE_PATH)).respond_with(ok(json!({}))).expect(0).mount(&server).await;
        Mock::given(method("POST")).and(path(START_LIVE_PATH)).respond_with(ok(start_live_success())).expect(1).mount(&server).await;
        let stream = start_live(&test_client(&server.uri()), 236, "Game night").await.unwrap();
        assert_eq!(stream.title_error, None);
    }

    #[tokio::test]
    async fn live_stop_sends_csrf_and_room() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        Mock::given(method("POST"))
            .and(path(STOP_LIVE_PATH))
            .and(body_string_contains(csrf_field()))
            .and(body_string_contains(format!("room_id={TEST_ROOM_ID}")))
            .and(body_string_contains("platform=pc_link"))
            .respond_with(ok(json!({ "change": 1, "status": "PREPARING" })))
            .expect(1)
            .mount(&server)
            .await;
        stop_live(&test_client(&server.uri())).await.unwrap();
    }

    #[tokio::test]
    async fn live_stop_maps_expired_login() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        Mock::given(method("POST"))
            .and(path(STOP_LIVE_PATH))
            .respond_with(failure(65530, "token error", json!([])))
            .mount(&server)
            .await;
        let error = stop_live(&test_client(&server.uri())).await.unwrap_err();
        assert_eq!(error, CommandError::new(ErrorCode::LoginExpired));
    }

    #[tokio::test]
    async fn update_title_posts_to_own_room() {
        let server = MockServer::start().await;
        mount_own_room(&server).await;
        mount_title_update(&server).await;
        update_title(&test_client(&server.uri()), "Game night #2").await.unwrap();
    }

    #[test]
    fn success_without_address_but_with_qr_needs_face_verification() {
        let data = json!({ "rtmp": { "addr": "", "code": "" }, "qr": "https://example.test/face", "need_face_auth": true });
        let error = stream_info_from(data).unwrap_err();
        assert_eq!(error, CommandError::with_detail(ErrorCode::NeedFaceAuth, "https://example.test/face"));
    }
}
