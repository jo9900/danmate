//! Serves the widget pages with made-up events, to check them in a browser:
//! `cargo run --example widgets_preview`, then open the printed address.

use std::sync::Arc;
use std::time::Duration;

use danmate_lib::events::{EventBus, GUARD_LEVEL_CAPTAIN, LiveEvent};
use danmate_lib::widgets::{self, Goal, WidgetConfig};

const EVENT_INTERVAL: Duration = Duration::from_millis(600);

fn sample_events() -> Vec<LiveEvent> {
    vec![
        LiveEvent::Chat { user: "Mika".into(), uid: 1, text: "first time here, hello!".into() },
        LiveEvent::Gift { user: "Kite".into(), uid: 2, gift_name: "Star".into(), count: 5, price_cny: 5.0 },
        LiveEvent::Chat { user: "<b>Tester</b>".into(), uid: 3, text: "<img src=x onerror=alert(1)> stays text".into() },
        LiveEvent::SuperChat { user: "Rin".into(), uid: 4, text: "Play the next song please".into(), price_cny: 30.0 },
        LiveEvent::Chat { user: "Long".into(), uid: 5, text: "a long message that has to wrap onto a second line in the box".into() },
        LiveEvent::Guard { user: "Aoi".into(), uid: 6, level: GUARD_LEVEL_CAPTAIN, months: 1 },
        LiveEvent::Follow { user: "Sora".into(), uid: 7 },
        LiveEvent::Enter { user: "Nori".into(), uid: 8 },
        LiveEvent::Enter { user: "Tama".into(), uid: 9 },
    ]
}

#[tokio::main]
async fn main() {
    let bus = Arc::new(EventBus::default());
    let server = widgets::start(bus.clone(), widgets::DEFAULT_PORT);
    server.set_config(WidgetConfig {
        goal: Some(Goal { label: "Followers tonight".into(), current: 64.0, target: 100.0 }),
        ..Default::default()
    });
    server.set_overlay_locked(std::env::args().any(|argument| argument == "--locked"));
    match server.info() {
        Ok(info) => println!("{}", info.urls.all),
        Err(error) => return eprintln!("{error:?}"),
    }
    for event in sample_events().into_iter().cycle() {
        bus.publish(event);
        tokio::time::sleep(EVENT_INTERVAL).await;
    }
}
