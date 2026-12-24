//! Chat, alert and goal widgets served over local HTTP for the overlay window,
//! and their settings.

mod server;

use std::net::{Ipv4Addr, TcpListener};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::events::EventBus;
use crate::logs;
use crate::platform::CommandError;

pub const DEFAULT_PORT: u16 = 17365;
const PORT_ATTEMPTS: u16 = 20;
const LOG_SCOPE: &str = "widgets";
const DEFAULT_OPACITY: f64 = 60.0;
const DEFAULT_FONT_SIZE: f64 = 16.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    SimplifiedChinese,
    #[serde(rename = "zh-TW")]
    TraditionalChinese,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub label: String,
    pub current: f64,
    pub target: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetConfig {
    pub language: Language,
    /// Opacity of the dark backing behind the text, 0 to 100.
    pub opacity: f64,
    pub font_size: f64,
    pub show_chat: bool,
    pub show_alerts: bool,
    pub show_super_chat: bool,
    pub show_goal: bool,
    pub show_follow: bool,
    /// "Someone entered the room" lines in the chat box.
    #[serde(default = "shown_by_default")]
    pub show_enter: bool,
    pub goal: Option<Goal>,
}

fn shown_by_default() -> bool {
    true
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            language: Language::default(),
            opacity: DEFAULT_OPACITY,
            font_size: DEFAULT_FONT_SIZE,
            show_chat: true,
            show_alerts: true,
            show_super_chat: true,
            show_goal: true,
            show_follow: true,
            show_enter: true,
            goal: None,
        }
    }
}

/// Handle to the running widget server, kept in Tauri state.
pub struct Widgets {
    /// `None` when no port could be opened.
    port: Option<u16>,
    config: watch::Sender<WidgetConfig>,
    overlay_locked: watch::Sender<bool>,
}

impl Widgets {
    /// Address of the page that shows every widget.
    pub fn page_url(&self) -> Result<String, CommandError> {
        let port = self.port.ok_or_else(|| CommandError::unexpected("widget server is not running"))?;
        Ok(format!("http://127.0.0.1:{port}/widget"))
    }

    pub fn set_config(&self, config: WidgetConfig) {
        self.config.send_replace(config);
    }

    pub fn watch_config(&self) -> watch::Receiver<WidgetConfig> {
        self.config.subscribe()
    }

    pub fn overlay_locked(&self) -> bool {
        *self.overlay_locked.borrow()
    }

    /// Tells the overlay page whether to show its border and drag area.
    pub fn set_overlay_locked(&self, locked: bool) {
        self.overlay_locked.send_replace(locked);
    }
}

fn bind_first_free(first_port: u16) -> Option<TcpListener> {
    (first_port..first_port.saturating_add(PORT_ATTEMPTS))
        .find_map(|port| TcpListener::bind((Ipv4Addr::LOCALHOST, port)).ok())
}

/// Opens `first_port`, or the next free port after it, and serves in the background.
pub fn start(bus: Arc<EventBus>, first_port: u16) -> Widgets {
    let (config, _) = watch::channel(WidgetConfig::default());
    let (overlay_locked, _) = watch::channel(false);
    let listener = bind_first_free(first_port);
    let port = listener.as_ref().and_then(|listener| listener.local_addr().ok()).map(|address| address.port());
    let widgets = Widgets { port, config: config.clone(), overlay_locked: overlay_locked.clone() };
    let (Some(listener), Some(port)) = (listener, port) else {
        logs::error(LOG_SCOPE, &format!("no free port from {first_port}"));
        return widgets;
    };
    let state = server::ServerState { bus, config, overlay_locked };
    tauri::async_runtime::spawn(async move {
        if let Err(error) = server::serve(listener, state).await {
            logs::error(LOG_SCOPE, &format!("server stopped: {error}"));
        }
    });
    logs::info(LOG_SCOPE, &format!("serving on 127.0.0.1:{port}"));
    widgets
}

#[tauri::command]
pub fn widgets_set_config(widgets: tauri::State<'_, Widgets>, config: WidgetConfig) -> Result<(), CommandError> {
    widgets.set_config(config);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::time::timeout;

    use super::*;
    use crate::events::LiveEvent;

    const WAIT: Duration = Duration::from_secs(5);

    /// Holds one port so the server has to move on to the next free one.
    fn start_after_taken_port(bus: Arc<EventBus>) -> (Widgets, u16) {
        let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken_port = taken.local_addr().unwrap().port();
        let widgets = start(bus, taken_port);
        (widgets, taken_port)
    }

    /// The server and its address without a path.
    fn started(bus: Arc<EventBus>) -> (Widgets, String) {
        let (widgets, _) = start_after_taken_port(bus);
        let root = format!("http://127.0.0.1:{}", widgets.port.unwrap());
        (widgets, root)
    }

    /// Reads the stream until `count` SSE messages have arrived and returns their `data:` payloads.
    async fn read_sse(response: &mut reqwest::Response, buffer: &mut String, count: usize) -> Vec<Value> {
        loop {
            let payloads: Vec<Value> = buffer
                .lines()
                .filter_map(|line| line.strip_prefix("data: "))
                .filter_map(|data| serde_json::from_str(data).ok())
                .collect();
            if payloads.len() >= count && buffer.ends_with("\n\n") {
                return payloads;
            }
            let chunk = timeout(WAIT, response.chunk()).await.unwrap().unwrap().unwrap();
            buffer.push_str(std::str::from_utf8(&chunk).unwrap());
        }
    }

    #[test]
    fn config_uses_the_wire_names_of_the_contract() {
        let config = WidgetConfig {
            language: Language::TraditionalChinese,
            goal: Some(Goal { label: "fans".into(), current: 3.0, target: 10.0 }),
            ..Default::default()
        };
        let wire = serde_json::to_value(&config).unwrap();
        assert_eq!(
            wire,
            json!({
                "language": "zh-TW", "opacity": 60.0, "fontSize": 16.0,
                "showChat": true, "showAlerts": true, "showSuperChat": true,
                "showGoal": true, "showFollow": true, "showEnter": true,
                "goal": { "label": "fans", "current": 3.0, "target": 10.0 },
            })
        );
        assert_eq!(serde_json::from_value::<WidgetConfig>(wire).unwrap(), config);
    }

    #[tokio::test]
    async fn moves_to_the_next_port_when_the_first_is_taken() {
        let (widgets, taken_port) = start_after_taken_port(Arc::default());
        let port = widgets.port.unwrap();
        assert!(port > taken_port && port < taken_port + PORT_ATTEMPTS);
        assert_eq!(widgets.page_url().unwrap(), format!("http://127.0.0.1:{port}/widget"));
    }

    #[tokio::test]
    async fn serves_the_widget_page_as_html() {
        let (widgets, _root) = started(Arc::default());
        let response = reqwest::get(widgets.page_url().unwrap()).await.unwrap();
        assert_eq!(response.status(), 200);
        assert!(response.headers()["content-type"].to_str().unwrap().starts_with("text/html"));
        assert!(response.text().await.unwrap().contains("/assets/widget.js"));
    }

    #[tokio::test]
    async fn serves_the_script_and_the_style_sheet() {
        let (_widgets, root) = started(Arc::default());
        for (path, content_type) in [("widget.js", "text/javascript"), ("widget.css", "text/css")] {
            let url = format!("{root}/assets/{path}");
            let response = reqwest::get(&url).await.unwrap();
            assert_eq!(response.status(), 200);
            assert!(response.headers()["content-type"].to_str().unwrap().starts_with(content_type));
        }
    }

    #[tokio::test]
    async fn refuses_requests_addressed_to_another_host_name() {
        let (_widgets, root) = started(Arc::default());
        let response = reqwest::Client::new()
            .get(format!("{root}/widget"))
            .header("host", "attacker.example")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 403);
    }

    #[tokio::test]
    async fn the_stream_carries_settings_and_live_events() {
        let bus = Arc::new(EventBus::default());
        let (widgets, root) = started(bus.clone());
        let url = format!("{root}/stream");
        let mut response = reqwest::get(&url).await.unwrap();
        let mut buffer = String::new();
        let first = read_sse(&mut response, &mut buffer, 2).await;
        assert!(buffer.contains("event: config\n") && buffer.contains("event: overlay\n"));
        assert!(first.contains(&serde_json::to_value(WidgetConfig::default()).unwrap()));
        assert!(first.contains(&json!({ "locked": false })));

        let published = bus.publish(LiveEvent::Follow { user: "viewer".into(), uid: 7 });
        let second = read_sse(&mut response, &mut buffer, 3).await;
        assert_eq!(second[2], serde_json::to_value(&published).unwrap());

        widgets.set_overlay_locked(true);
        let third = read_sse(&mut response, &mut buffer, 4).await;
        assert_eq!(third[3], json!({ "locked": true }));

        let updated = WidgetConfig { font_size: 22.0, show_goal: false, ..Default::default() };
        widgets.set_config(updated.clone());
        let fourth = read_sse(&mut response, &mut buffer, 5).await;
        assert_eq!(fourth[4], serde_json::to_value(&updated).unwrap());
    }
}
