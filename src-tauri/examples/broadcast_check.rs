//! Broadcasts one window to a server from the command line and prints the status every second:
//! `broadcast_check <window title> <server> <key> <width>x<height>@<fps>:<kbps> <seconds> <sound>...`.
//! A sound is `program:<exe>`, `input:<part of a name>` or `output:<part of a name>`;
//! the title `screen` takes the first screen, and `scenes <title>` changes between two scenes with several
//! things in them every three seconds. Run from the top folder of the repository. Used by the checks on a Windows machine.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use streamerpal_lib::broadcast::board::Board;
use streamerpal_lib::broadcast::rtmp::Target;
use streamerpal_lib::broadcast::scene::{Alignment, Caption, Content, Item, PictureChoice, Place, Scene};
use streamerpal_lib::broadcast::{Format, Session, SoundChoice, SoundInput, Sources, Viewer, sources};
use streamerpal_lib::events::LiveEvent;
use streamerpal_lib::widgets::{Goal, WidgetConfig};

const FADE: Duration = Duration::from_millis(300);
const SECONDS_PER_SCENE: u64 = 3;

fn format(text: &str) -> Format {
    let numbers: Vec<u32> = text.split(['x', '@', ':']).map(|part| part.parse().expect("a number")).collect();
    let [width, height, fps, video_kbps] = numbers[..] else { panic!("four numbers") };
    Format { width, height, fps, video_kbps }
}

/// Widgets with something on them, away from the middle where the checks look.
fn sample_board() -> Arc<Mutex<Board>> {
    let mut board = Board::default();
    board.set_config(WidgetConfig {
        goal: Some(Goal { label: "Fans".into(), current: 320.0, target: 500.0 }),
        ..WidgetConfig::default()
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

fn item(id: &str, x: f32, y: f32, width: f32, height: f32, content: Content) -> Item {
    Item { id: id.into(), place: Place { x, y, width, height }, content }
}

/// The picture with the widgets, an image and a text around the middle.
fn main_scene(picture: PictureChoice) -> Scene {
    let caption = Caption {
        text: "Back soon \u{9a6c}\u{4e0a}\u{56de}\u{6765}".into(),
        font_size: 60.0,
        color: [255, 220, 120],
        is_bold: true,
        has_backing: true,
        alignment: Alignment::Center,
    };
    let items = vec![
        item("picture", 0.0, 0.0, 1.0, 1.0, Content::Capture { choice: picture }),
        item("image", 0.02, 0.4, 0.15, 0.25, Content::Image { file: "icon.png".into() }),
        item("text", 0.3, 0.7, 0.4, 0.12, Content::Text { caption }),
        item("chat", 0.7, 0.05, 0.28, 0.6, Content::Chat { font_size: 28.0 }),
        item("goal", 0.02, 0.85, 0.4, 0.12, Content::Goal { font_size: 28.0 }),
        item("alerts", 0.02, 0.05, 0.4, 0.3, Content::Alerts { font_size: 28.0 }),
    ];
    Scene { id: "main".into(), items }
}

/// The whole screen with the picture small in a corner.
fn other_scene(picture: PictureChoice, found: &Sources) -> Scene {
    let screen = PictureChoice::Screen { name: found.screens[0].name.clone() };
    let items = vec![
        item("screen", 0.0, 0.0, 1.0, 1.0, Content::Capture { choice: screen }),
        item("corner", 0.6, 0.6, 0.38, 0.38, Content::Capture { choice: picture }),
    ];
    Scene { id: "other".into(), items }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [title, server, key, wanted, seconds, sounds @ ..] = arguments.as_slice() else { panic!("five arguments") };

    let found = sources();
    println!("sources {}", serde_json::to_string(&found).unwrap());
    let (title, changes_scenes) = match title.strip_prefix("scenes ") {
        Some(title) => (title, true),
        None => (title.as_str(), false),
    };
    let picture = if title == "screen" {
        PictureChoice::Screen { name: found.screens[0].name.clone() }
    } else {
        let window = found.windows.iter().find(|window| window.title.contains(title)).expect("the window");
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

    let mut session = Session::start(sample_board(), PathBuf::from("src-tauri/icons"));
    let scenes = [main_scene(picture.clone()), other_scene(picture, &found)];
    session.show(scenes[0].clone(), FADE);
    session.set_sounds(choices.collect());
    let previews = Arc::new(AtomicU64::new(0));
    session.set_preview(Some(Viewer {
        show: Box::new({
            let previews = previews.clone();
            move |_| {
                previews.fetch_add(1, Ordering::Relaxed);
                true
            }
        }),
        is_hidden: Box::new(|| false),
    }));
    std::thread::sleep(Duration::from_secs(2));
    session.prepare(format(wanted)).expect("a working encoder");
    session.connect(Target::new(server, key).expect("a usable address")).expect("prepared");
    for second in 1..=seconds.parse::<u64>().expect("seconds") {
        std::thread::sleep(Duration::from_secs(1));
        if changes_scenes && second % SECONDS_PER_SCENE == 0 {
            session.show(scenes[(second / SECONDS_PER_SCENE % 2) as usize].clone(), FADE);
        }
        println!("status {} previews {}", serde_json::to_string(&session.status()).unwrap(), previews.load(Ordering::Relaxed));
    }
}
