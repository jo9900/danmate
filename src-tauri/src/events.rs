//! Live room events shared by every source (chat connection, test button)
//! and every consumer (main window, overlay, broadcast picture, read-aloud).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

pub const LIVE_EVENT_NAME: &str = "live-event";
const BUS_CAPACITY: usize = 512;

/// Guard levels as Bilibili numbers them: 1 is the most expensive tier.
pub const GUARD_LEVEL_CAPTAIN: u8 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LiveEvent {
    Chat { user: String, uid: u64, text: String },
    /// `price_cny` is the total for the whole combo, 0 for free gifts.
    Gift { user: String, uid: u64, gift_name: String, count: u32, price_cny: f64 },
    SuperChat { user: String, uid: u64, text: String, price_cny: f64 },
    Guard { user: String, uid: u64, level: u8, months: u32 },
    Follow { user: String, uid: u64 },
    Enter { user: String, uid: u64 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedEvent {
    pub id: u64,
    pub ts_ms: u64,
    #[serde(flatten)]
    pub event: LiveEvent,
}

pub struct EventBus {
    sender: broadcast::Sender<TimedEvent>,
    next_id: AtomicU64,
    app: OnceLock<AppHandle>,
}

impl Default for EventBus {
    fn default() -> Self {
        let (sender, _) = broadcast::channel(BUS_CAPACITY);
        Self { sender, next_id: AtomicU64::new(1), app: OnceLock::new() }
    }
}

impl EventBus {
    pub fn attach(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TimedEvent> {
        self.sender.subscribe()
    }

    pub fn publish(&self, event: LiveEvent) -> TimedEvent {
        let timed = TimedEvent {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            ts_ms: now_ms(),
            event,
        };
        // No receivers is normal when no widget is open.
        let _ = self.sender.send(timed.clone());
        if let Some(app) = self.app.get() {
            let _ = app.emit(LIVE_EVENT_NAME, &timed);
        }
        timed
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_kind_tag_and_camel_case_fields() {
        let bus = EventBus::default();
        let timed = bus.publish(LiveEvent::Gift {
            user: "a".into(),
            uid: 1,
            gift_name: "flower".into(),
            count: 2,
            price_cny: 0.0,
        });
        let json = serde_json::to_value(&timed).unwrap();
        assert_eq!(json["kind"], "gift");
        assert_eq!(json["giftName"], "flower");
        assert_eq!(json["priceCny"], 0.0);
        assert_eq!(json["id"], 1);
        assert!(json["tsMs"].as_u64().unwrap() > 0);
    }

    #[tokio::test]
    async fn subscribers_receive_published_events() {
        let bus = EventBus::default();
        let mut receiver = bus.subscribe();
        bus.publish(LiveEvent::Follow { user: "b".into(), uid: 2 });
        let received = receiver.recv().await.unwrap();
        assert_eq!(received.event, LiveEvent::Follow { user: "b".into(), uid: 2 });
    }
}
