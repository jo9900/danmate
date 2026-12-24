//! Broadcasts one window to a server from the command line and prints the status every second:
//! `broadcast_check <window title> <server> <key> <width>x<height>@<fps>:<kbps> <seconds> <sound>...`.
//! A sound is `program:<exe>`, `input:<part of a name>` or `output:<part of a name>`;
//! the title `screen` takes the first screen. Used by the checks on a Windows machine.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use streamerpal_lib::broadcast::board::{Board, BoardLayout, Place};
use streamerpal_lib::broadcast::rtmp::Target;
use streamerpal_lib::broadcast::{Format, PictureChoice, Session, SoundChoice, SoundInput, sources};
use streamerpal_lib::events::LiveEvent;
use streamerpal_lib::widgets::{Goal, WidgetConfig};

fn format(text: &str) -> Format {
    let numbers: Vec<u32> = text.split(['x', '@', ':']).map(|part| part.parse().expect("a number")).collect();
    let [width, height, fps, video_kbps] = numbers[..] else { panic!("four numbers") };
    Format { width, height, fps, video_kbps }
}

/// Widgets with something on them, away from the middle where the checks look.
fn sample_board() -> Arc<Mutex<Board>> {
    let place = |x, y, width, height| Place { is_on: true, x, y, width, height };
    let mut board = Board::default();
    board.set_config(WidgetConfig {
        goal: Some(Goal { label: "Fans".into(), current: 320.0, target: 500.0 }),
        ..WidgetConfig::default()
    });
    board.set_layout(BoardLayout {
        font_size: 28.0,
        chat: place(0.7, 0.05, 0.28, 0.6),
        alerts: place(0.02, 0.05, 0.4, 0.3),
        goal: place(0.02, 0.85, 0.4, 0.12),
    });
    let user = || "\u{6a58}\u{5b50}\u{6c7d}\u{6c34}".to_owned();
    for index in 0..12 {
        board.handle(&LiveEvent::Chat { user: user(), uid: 1, text: format!("Line {index} \u{54c8}\u{54c8} \u{1f602}") });
    }
    board.handle(&LiveEvent::SuperChat { user: user(), uid: 1, text: "A paid message that is long enough to wrap".into(), price_cny: 30.0 });
    for _ in 0..20 {
        board.handle(&LiveEvent::Gift { user: user(), uid: 1, gift_name: "Flower".into(), count: 10, price_cny: 1.0 });
    }
    board.handle(&LiveEvent::Enter { user: user(), uid: 2 });
    Arc::new(Mutex::new(board))
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [title, server, key, wanted, seconds, sounds @ ..] = arguments.as_slice() else { panic!("five arguments") };

    let found = sources();
    println!("sources {}", serde_json::to_string(&found).unwrap());
    let picture = if title == "screen" {
        PictureChoice::Screen { name: found.screens[0].name.clone() }
    } else {
        let window = found.windows.iter().find(|window| window.title.contains(title.as_str())).expect("the window");
        PictureChoice::Window {
            handle: Some(window.handle),
            program: window.program.clone(),
            title: window.title.clone(),
        }
    };
    let choices = sounds.iter().map(|sound| {
        let (kind, name) = sound.split_once(':').expect("kind:name");
        let input = if kind == "program" {
            SoundInput::Program { program: name.to_owned() }
        } else {
            let is_output = kind == "output";
            let device = found.devices.iter().find(|device| device.is_output == is_output && device.name.contains(name));
            SoundInput::Device { device_id: device.expect("the device").id.clone() }
        };
        SoundChoice { id: sound.clone(), input, volume: 1.0, is_muted: false }
    });

    let mut session = Session::start(sample_board());
    session.set_picture(Some(picture));
    session.set_sounds(choices.collect());
    let previews = Arc::new(AtomicU64::new(0));
    session.set_preview(Some(Box::new({
        let previews = previews.clone();
        move |_| {
            previews.fetch_add(1, Ordering::Relaxed);
            true
        }
    })));
    std::thread::sleep(Duration::from_secs(2));
    session.prepare(format(wanted)).expect("a working encoder");
    session.connect(Target::new(server, key).expect("a usable address")).expect("prepared");
    for _ in 0..seconds.parse().expect("seconds") {
        std::thread::sleep(Duration::from_secs(1));
        println!("status {} previews {}", serde_json::to_string(&session.status()).unwrap(), previews.load(Ordering::Relaxed));
    }
}
