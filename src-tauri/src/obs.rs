//! Client for the WebSocket server built into OBS Studio (obs-websocket protocol v5).
//! Protocol reference: github.com/obsproject/obs-websocket, docs/generated/protocol.md

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::logs;
use crate::platform::CommandError;

pub const CODE_UNREACHABLE: &str = "obsUnreachable";
pub const CODE_AUTH_FAILED: &str = "obsAuthFailed";
pub const CODE_NOT_CONNECTED: &str = "obsNotConnected";

const PASSWORD_ACCOUNT: &str = "obs.password";
const LOG_SCOPE: &str = "obs";
const RPC_VERSION: u64 = 1;
const OP_HELLO: u64 = 0;
const OP_IDENTIFY: u64 = 1;
const OP_IDENTIFIED: u64 = 2;
const OP_REQUEST: u64 = 6;
const OP_REQUEST_RESPONSE: u64 = 7;
/// The client only sends requests, so it asks OBS not to send any events.
const EVENT_SUBSCRIPTIONS_NONE: u64 = 0;
const CLOSE_CODE_AUTHENTICATION_FAILED: u16 = 4009;
const STATUS_OUTPUT_NOT_RUNNING: u64 = 501;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
const CUSTOM_RTMP_SERVICE: &str = "rtmp_custom";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsStatus {
    pub connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub streaming: bool,
}

/// `base64(sha256(base64(sha256(password + salt)) + challenge))`
fn authentication_string(password: &str, salt: &str, challenge: &str) -> String {
    let secret = BASE64.encode(Sha256::digest(format!("{password}{salt}")));
    BASE64.encode(Sha256::digest(format!("{secret}{challenge}")))
}

fn identify_message(hello: &Value, password: Option<&str>) -> Result<Value, CommandError> {
    let mut data = json!({
        "rpcVersion": RPC_VERSION,
        "eventSubscriptions": EVENT_SUBSCRIPTIONS_NONE,
    });
    let Some(challenge) = hello.get("authentication") else {
        return Ok(json!({ "op": OP_IDENTIFY, "d": data }));
    };
    let Some(password) = password else {
        return Err(CommandError::with_detail(CODE_AUTH_FAILED, "OBS asks for a password"));
    };
    let salt = challenge["salt"].as_str().unwrap_or_default();
    let challenge = challenge["challenge"].as_str().unwrap_or_default();
    data["authentication"] = json!(authentication_string(password, salt, challenge));
    Ok(json!({ "op": OP_IDENTIFY, "d": data }))
}

fn connection_lost(detail: impl std::fmt::Display) -> CommandError {
    CommandError::with_detail(CODE_NOT_CONNECTED, detail)
}

/// A failure before the session is identified means there is no usable OBS at that address.
fn as_unreachable(error: CommandError) -> CommandError {
    if error.code != CODE_NOT_CONNECTED {
        return error;
    }
    CommandError { code: CODE_UNREACHABLE, detail: error.detail }
}

fn websocket_url(host: &str, port: u16) -> String {
    let is_bare_ipv6 = host.contains(':') && !host.starts_with('[');
    if is_bare_ipv6 {
        return format!("ws://[{host}]:{port}");
    }
    format!("ws://{host}:{port}")
}

async fn send_json(socket: &mut Socket, message: &Value) -> Result<(), CommandError> {
    socket.send(Message::text(message.to_string())).await.map_err(connection_lost)
}

async fn next_json(socket: &mut Socket) -> Result<Value, CommandError> {
    loop {
        let frame = timeout(REPLY_TIMEOUT, socket.next())
            .await
            .map_err(|_| connection_lost("no reply from OBS"))?
            .ok_or_else(|| connection_lost("OBS closed the connection"))?
            .map_err(connection_lost)?;
        match frame {
            Message::Text(text) => return serde_json::from_str(&text).map_err(connection_lost),
            Message::Close(Some(close)) if u16::from(close.code) == CLOSE_CODE_AUTHENTICATION_FAILED => {
                return Err(CommandError::new(CODE_AUTH_FAILED));
            }
            Message::Close(_) => return Err(connection_lost("OBS closed the connection")),
            _ => {}
        }
    }
}

async fn expect_op(socket: &mut Socket, op: u64) -> Result<Value, CommandError> {
    let message = next_json(socket).await?;
    if message["op"].as_u64() != Some(op) {
        return Err(connection_lost(format!("expected message type {op}, got {}", message["op"])));
    }
    Ok(message["d"].clone())
}

struct RequestReply {
    succeeded: bool,
    status_code: u64,
    comment: Option<String>,
    data: Value,
}

impl RequestReply {
    fn from_message(data: &Value) -> Self {
        let status = &data["requestStatus"];
        Self {
            succeeded: status["result"].as_bool().unwrap_or(false),
            status_code: status["code"].as_u64().unwrap_or_default(),
            comment: status["comment"].as_str().map(str::to_owned),
            data: data["responseData"].clone(),
        }
    }

    fn into_result(self, request_type: &str) -> Result<Value, CommandError> {
        if self.succeeded {
            return Ok(self.data);
        }
        let comment = self.comment.unwrap_or_default();
        let detail = format!("{request_type} failed with status {}: {comment}", self.status_code);
        logs::warn(LOG_SCOPE, &detail);
        Err(CommandError::unexpected(detail))
    }
}

struct ObsClient {
    socket: Socket,
    version: Option<String>,
    next_request_id: u64,
}

impl ObsClient {
    async fn connect(host: &str, port: u16, password: Option<&str>) -> Result<Self, CommandError> {
        let (mut socket, _) = timeout(CONNECT_TIMEOUT, connect_async(websocket_url(host, port)))
            .await
            .map_err(|_| CommandError::with_detail(CODE_UNREACHABLE, "timed out"))?
            .map_err(|error| CommandError::with_detail(CODE_UNREACHABLE, error))?;
        let version = Self::identify(&mut socket, password).await.map_err(as_unreachable)?;
        Ok(Self { socket, version, next_request_id: 1 })
    }

    async fn identify(socket: &mut Socket, password: Option<&str>) -> Result<Option<String>, CommandError> {
        let hello = expect_op(socket, OP_HELLO).await?;
        send_json(socket, &identify_message(&hello, password)?).await?;
        expect_op(socket, OP_IDENTIFIED).await?;
        Ok(hello["obsStudioVersion"].as_str().map(str::to_owned))
    }

    /// `Err` means the connection itself failed; a request OBS refused comes back as a reply.
    async fn request(&mut self, request_type: &str, data: Option<Value>) -> Result<RequestReply, CommandError> {
        let request_id = self.next_request_id.to_string();
        self.next_request_id += 1;
        let mut body = json!({ "requestType": request_type, "requestId": request_id });
        if let Some(data) = data {
            body["requestData"] = data;
        }
        send_json(&mut self.socket, &json!({ "op": OP_REQUEST, "d": body })).await?;
        loop {
            let message = next_json(&mut self.socket).await?;
            let is_reply = message["op"].as_u64() == Some(OP_REQUEST_RESPONSE)
                && message["d"]["requestId"].as_str() == Some(request_id.as_str());
            if is_reply {
                return Ok(RequestReply::from_message(&message["d"]));
            }
        }
    }
}

#[derive(Default)]
pub struct ObsState {
    client: Mutex<Option<ObsClient>>,
}

impl ObsState {
    pub async fn connect(&self, host: &str, port: u16, password: Option<&str>) -> Result<ObsStatus, CommandError> {
        self.disconnect().await;
        let client = ObsClient::connect(host, port, password).await.inspect_err(|error| {
            logs::warn(LOG_SCOPE, &format!("connect to {host}:{port} failed: {}", error.code));
        })?;
        let version = client.version.clone().unwrap_or_default();
        logs::info(LOG_SCOPE, &format!("connected to OBS {version} at {host}:{port}"));
        *self.client.lock().await = Some(client);
        Ok(self.status().await)
    }

    pub async fn status(&self) -> ObsStatus {
        let Ok(reply) = self.request("GetStreamStatus", None).await else {
            return ObsStatus::default();
        };
        let version = self.client.lock().await.as_ref().and_then(|client| client.version.clone());
        ObsStatus {
            connected: true,
            version,
            streaming: reply.data["outputActive"].as_bool().unwrap_or(false),
        }
    }

    pub async fn disconnect(&self) {
        let Some(mut client) = self.client.lock().await.take() else {
            return;
        };
        let _ = client.socket.close(None).await;
        logs::info(LOG_SCOPE, "disconnected");
    }

    pub async fn push_stream(&self, server: &str, key: &str, start: bool) -> Result<(), CommandError> {
        logs::register_secret(key);
        let settings = json!({
            "streamServiceType": CUSTOM_RTMP_SERVICE,
            "streamServiceSettings": { "server": server, "key": key },
        });
        self.request("SetStreamServiceSettings", Some(settings))
            .await?
            .into_result("SetStreamServiceSettings")?;
        logs::info(LOG_SCOPE, "stream destination set");
        if !start {
            return Ok(());
        }
        self.request("StartStream", None).await?.into_result("StartStream")?;
        logs::info(LOG_SCOPE, "stream start requested");
        Ok(())
    }

    pub async fn stop_stream(&self) -> Result<(), CommandError> {
        let reply = self.request("StopStream", None).await?;
        if reply.status_code == STATUS_OUTPUT_NOT_RUNNING {
            return Ok(());
        }
        reply.into_result("StopStream")?;
        logs::info(LOG_SCOPE, "stream stop requested");
        Ok(())
    }

    async fn request(&self, request_type: &str, data: Option<Value>) -> Result<RequestReply, CommandError> {
        let mut guard = self.client.lock().await;
        let Some(client) = guard.as_mut() else {
            return Err(CommandError::new(CODE_NOT_CONNECTED));
        };
        let result = client.request(request_type, data).await;
        if let Err(error) = &result {
            let detail = error.detail.clone().unwrap_or_default();
            logs::warn(LOG_SCOPE, &format!("connection lost during {request_type}: {detail}"));
            *guard = None;
        }
        result
    }
}

#[tauri::command]
pub async fn obs_connect(state: tauri::State<'_, ObsState>, host: String, port: u16) -> Result<ObsStatus, CommandError> {
    let password = crate::secrets::load(PASSWORD_ACCOUNT)
        .map_err(|_| CommandError::unexpected("keychain"))?
        .filter(|password| !password.is_empty());
    state.connect(&host, port, password.as_deref()).await
}

#[tauri::command]
pub async fn obs_status(state: tauri::State<'_, ObsState>) -> Result<ObsStatus, CommandError> {
    Ok(state.status().await)
}

#[tauri::command]
pub async fn obs_disconnect(state: tauri::State<'_, ObsState>) -> Result<(), CommandError> {
    state.disconnect().await;
    Ok(())
}

#[tauri::command]
pub async fn obs_push_stream(
    state: tauri::State<'_, ObsState>,
    server: String,
    key: String,
    start: bool,
) -> Result<(), CommandError> {
    state.push_stream(&server, &key, start).await
}

#[tauri::command]
pub async fn obs_stop_stream(state: tauri::State<'_, ObsState>) -> Result<(), CommandError> {
    state.stop_stream().await
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex as StdMutex};

    use tokio::net::TcpListener;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::protocol::CloseFrame;
    use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

    use super::*;

    const HOST: &str = "127.0.0.1";
    const PASSWORD: &str = "mock-password";
    const SALT: &str = "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=";
    const CHALLENGE: &str = "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=";
    const STATUS_SUCCESS: u64 = 100;

    type ServerSocket = WebSocketStream<TcpStream>;

    #[derive(Clone, Default)]
    struct MockObs {
        password: Option<&'static str>,
        /// Request type -> (status code, comment) to answer with instead of success.
        failures: HashMap<&'static str, (u64, String)>,
        requests: Arc<StdMutex<Vec<Value>>>,
        identifies: Arc<StdMutex<Vec<Value>>>,
    }

    impl MockObs {
        async fn start(self) -> (u16, Self) {
            let listener = TcpListener::bind((HOST, 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let mock = self.clone();
            tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    tokio::spawn(mock.clone().serve(accept_async(stream).await.unwrap()));
                }
            });
            (port, self)
        }

        fn hello(&self) -> Value {
            let mut data = json!({
                "obsStudioVersion": "31.0.0",
                "obsWebSocketVersion": "5.5.4",
                "rpcVersion": 1,
            });
            if self.password.is_some() {
                data["authentication"] = json!({ "challenge": CHALLENGE, "salt": SALT });
            }
            json!({ "op": OP_HELLO, "d": data })
        }

        fn accepts(&self, identify: &Value) -> bool {
            let Some(password) = self.password else {
                return true;
            };
            let expected = authentication_string(password, SALT, CHALLENGE);
            identify["d"]["authentication"].as_str() == Some(expected.as_str())
        }

        async fn serve(self, mut socket: ServerSocket) {
            send(&mut socket, self.hello()).await;
            let Some(identify) = receive(&mut socket).await else {
                return;
            };
            self.identifies.lock().unwrap().push(identify.clone());
            if !self.accepts(&identify) {
                let frame = CloseFrame {
                    code: CloseCode::from(CLOSE_CODE_AUTHENTICATION_FAILED),
                    reason: "Authentication failed.".into(),
                };
                let _ = socket.close(Some(frame)).await;
                return;
            }
            send(&mut socket, json!({ "op": OP_IDENTIFIED, "d": { "negotiatedRpcVersion": 1 } })).await;
            let mut streaming = false;
            while let Some(message) = receive(&mut socket).await {
                let request = message["d"].clone();
                self.requests.lock().unwrap().push(request.clone());
                let reply = self.reply(&request, &mut streaming);
                send(&mut socket, reply).await;
            }
        }

        fn reply(&self, request: &Value, streaming: &mut bool) -> Value {
            let request_type = request["requestType"].as_str().unwrap_or_default();
            let mut data = json!({
                "requestType": request_type,
                "requestId": request["requestId"],
                "requestStatus": { "result": true, "code": STATUS_SUCCESS },
            });
            if let Some((code, comment)) = self.failures.get(request_type) {
                data["requestStatus"] = json!({ "result": false, "code": code, "comment": comment });
                return json!({ "op": OP_REQUEST_RESPONSE, "d": data });
            }
            match request_type {
                "StartStream" => *streaming = true,
                "StopStream" => *streaming = false,
                "GetStreamStatus" => data["responseData"] = json!({ "outputActive": *streaming }),
                _ => {}
            }
            json!({ "op": OP_REQUEST_RESPONSE, "d": data })
        }

        fn request_types(&self) -> Vec<String> {
            let requests = self.requests.lock().unwrap();
            requests.iter().map(|request| request["requestType"].as_str().unwrap().to_owned()).collect()
        }

        fn request_data(&self, request_type: &str) -> Value {
            let requests = self.requests.lock().unwrap();
            let request = requests.iter().find(|request| request["requestType"] == request_type);
            request.unwrap()["requestData"].clone()
        }
    }

    async fn send(socket: &mut ServerSocket, message: Value) {
        let _ = socket.send(Message::text(message.to_string())).await;
    }

    async fn receive(socket: &mut ServerSocket) -> Option<Value> {
        loop {
            match socket.next().await?.ok()? {
                Message::Text(text) => return serde_json::from_str(&text).ok(),
                Message::Close(_) => return None,
                _ => {}
            }
        }
    }

    async fn connected(mock: MockObs) -> (ObsState, MockObs) {
        let (port, mock) = mock.start().await;
        let state = ObsState::default();
        state.connect(HOST, port, mock.password).await.unwrap();
        (state, mock)
    }

    #[test]
    fn authentication_string_matches_the_protocol_document_example() {
        // Inputs are the example in "Creating an authentication string"; the document
        // gives no result, so the expected value was computed separately with openssl.
        let result = authentication_string("supersecretpassword", SALT, CHALLENGE);
        assert_eq!(result, "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
    }

    #[test]
    fn websocket_url_brackets_ipv6_hosts() {
        assert_eq!(websocket_url("localhost", 4455), "ws://localhost:4455");
        assert_eq!(websocket_url("::1", 4455), "ws://[::1]:4455");
    }

    #[tokio::test]
    async fn connects_without_a_password() {
        let (port, mock) = MockObs::default().start().await;
        let state = ObsState::default();
        let status = state.connect(HOST, port, None).await.unwrap();
        assert_eq!(status, ObsStatus { connected: true, version: Some("31.0.0".into()), streaming: false });
        let identify = mock.identifies.lock().unwrap()[0].clone();
        assert_eq!(identify["op"], OP_IDENTIFY);
        assert_eq!(identify["d"]["rpcVersion"], RPC_VERSION);
        assert!(identify["d"].get("authentication").is_none());
    }

    #[tokio::test]
    async fn connects_with_the_correct_password() {
        let (port, _mock) = MockObs { password: Some(PASSWORD), ..Default::default() }.start().await;
        let state = ObsState::default();
        let status = state.connect(HOST, port, Some(PASSWORD)).await.unwrap();
        assert!(status.connected);
    }

    #[tokio::test]
    async fn wrong_password_is_an_auth_failure() {
        let (port, _mock) = MockObs { password: Some(PASSWORD), ..Default::default() }.start().await;
        let state = ObsState::default();
        let error = state.connect(HOST, port, Some("not-the-password")).await.unwrap_err();
        assert_eq!(error.code, CODE_AUTH_FAILED);
        assert!(!state.status().await.connected);
    }

    #[tokio::test]
    async fn missing_password_is_an_auth_failure() {
        let (port, _mock) = MockObs { password: Some(PASSWORD), ..Default::default() }.start().await;
        let error = ObsState::default().connect(HOST, port, None).await.unwrap_err();
        assert_eq!(error.code, CODE_AUTH_FAILED);
    }

    #[tokio::test]
    async fn closed_port_is_unreachable() {
        let listener = TcpListener::bind((HOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let error = ObsState::default().connect(HOST, port, None).await.unwrap_err();
        assert_eq!(error.code, CODE_UNREACHABLE);
    }

    #[tokio::test]
    async fn requests_without_a_connection_fail_with_not_connected() {
        let state = ObsState::default();
        let error = state.push_stream("rtmp://example.invalid/live", "some-stream-key", true).await.unwrap_err();
        assert_eq!(error.code, CODE_NOT_CONNECTED);
        assert_eq!(state.stop_stream().await.unwrap_err().code, CODE_NOT_CONNECTED);
        assert_eq!(state.status().await, ObsStatus::default());
    }

    #[tokio::test]
    async fn push_stream_sets_the_destination_then_starts() {
        let (state, mock) = connected(MockObs::default()).await;
        state.push_stream("rtmp://example.invalid/live", "key-for-start-test", true).await.unwrap();
        assert_eq!(
            mock.request_data("SetStreamServiceSettings"),
            json!({
                "streamServiceType": "rtmp_custom",
                "streamServiceSettings": { "server": "rtmp://example.invalid/live", "key": "key-for-start-test" },
            })
        );
        let types = mock.request_types();
        let tail: Vec<&str> = types.iter().rev().take(2).rev().map(String::as_str).collect();
        assert_eq!(tail, ["SetStreamServiceSettings", "StartStream"]);
        assert!(state.status().await.streaming);
    }

    #[tokio::test]
    async fn push_stream_does_not_start_unless_asked() {
        let (state, mock) = connected(MockObs::default()).await;
        state.push_stream("rtmp://example.invalid/live", "key-for-no-start-test", false).await.unwrap();
        let types = mock.request_types();
        assert!(types.contains(&"SetStreamServiceSettings".to_owned()));
        assert!(!types.contains(&"StartStream".to_owned()));
    }

    #[tokio::test]
    async fn stop_stream_sends_stop_and_tolerates_an_idle_output() {
        let (state, mock) = connected(MockObs::default()).await;
        state.stop_stream().await.unwrap();
        assert!(mock.request_types().contains(&"StopStream".to_owned()));

        let failures = HashMap::from([("StopStream", (STATUS_OUTPUT_NOT_RUNNING, String::new()))]);
        let (idle_state, _idle_mock) = connected(MockObs { failures, ..Default::default() }).await;
        idle_state.stop_stream().await.unwrap();
    }

    #[tokio::test]
    async fn refused_request_is_unexpected_and_keeps_the_connection() {
        let failures = HashMap::from([("StartStream", (500, "already streaming".to_owned()))]);
        let (state, _mock) = connected(MockObs { failures, ..Default::default() }).await;
        let error = state.push_stream("rtmp://example.invalid/live", "key-for-refusal-test", true).await.unwrap_err();
        assert_eq!(error.code, crate::platform::CODE_UNEXPECTED);
        assert!(error.detail.unwrap().contains("already streaming"));
        assert!(state.status().await.connected);
    }

    #[tokio::test]
    async fn stream_key_never_reaches_the_log() {
        const KEY: &str = "?streamname=live_1_2&key=0123456789abcdef";
        // OBS echoing the key in an error comment is the one path that would put it in a log line.
        let failures = HashMap::from([("SetStreamServiceSettings", (400, format!("bad key {KEY}")))]);
        let (state, _mock) = connected(MockObs { failures, ..Default::default() }).await;
        state.push_stream("rtmp://example.invalid/live", KEY, true).await.unwrap_err();
        let dumped = logs::dump();
        assert!(dumped.contains("SetStreamServiceSettings failed with status 400: bad key [hidden]"));
        assert!(!dumped.contains(KEY));
    }

    #[tokio::test]
    async fn disconnect_drops_the_connection() {
        let (state, _mock) = connected(MockObs::default()).await;
        state.disconnect().await;
        assert!(!state.status().await.connected);
    }
}
