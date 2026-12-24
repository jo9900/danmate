//! Streams an H.264 file (one start-coded picture per access unit delimiter) and an ADTS AAC
//! file at normal speed: `broadcast_push <h264> <aac> <fps> <kbps> <server> <key> <seconds>`.
//! For checking the network side without a capture.

use std::time::{Duration, Instant};

use streamerpal_lib::broadcast::flv::{ParameterSets, audio_body, is_keyframe, video_body};
use streamerpal_lib::broadcast::outlet::{Outlet, Packet};
use streamerpal_lib::broadcast::rtmp::{MediaKind, StreamFacts, Target};

const ADTS_HEADER: usize = 7;
const DELIMITER: [u8; 5] = [0, 0, 0, 1, 9];

fn pictures(file: &[u8]) -> Vec<&[u8]> {
    let mut starts: Vec<usize> =
        file.windows(DELIMITER.len()).enumerate().filter(|(_, bytes)| *bytes == DELIMITER).map(|(at, _)| at).collect();
    starts.push(file.len());
    starts.windows(2).map(|pair| &file[pair[0]..pair[1]]).collect()
}

fn sounds(mut file: &[u8]) -> Vec<&[u8]> {
    let mut frames = Vec::new();
    while file.len() > ADTS_HEADER {
        let length = usize::from(file[3] & 3) << 11 | usize::from(file[4]) << 3 | usize::from(file[5]) >> 5;
        frames.push(&file[ADTS_HEADER..length]);
        file = &file[length..];
    }
    frames
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [h264, aac, fps, kbps, server, key, seconds] = arguments.as_slice() else { panic!("seven arguments") };
    let (h264, aac) = (std::fs::read(h264).unwrap(), std::fs::read(aac).unwrap());
    let (fps, video_kbps, seconds): (u32, u32, u32) =
        (fps.parse().unwrap(), kbps.parse().unwrap(), seconds.parse().unwrap());
    let (pictures, sounds) = (pictures(&h264), sounds(&aac));

    let facts = StreamFacts { width: 1280, height: 720, fps, video_kbps, audio_kbps: 128 };
    let outlet = Outlet::start(Target::new(server, key).unwrap(), facts);
    outlet.set_header(ParameterSets::find(&h264).unwrap());
    let start = Instant::now();
    let mut sound = 0;
    for index in 0..seconds * fps {
        let captured = start + Duration::from_secs(1) * index / fps;
        std::thread::sleep(captured.saturating_duration_since(Instant::now()));
        let time_ms = index * 1000 / fps;
        let picture = pictures[index as usize % pictures.len()];
        let is_key = is_keyframe(picture);
        outlet.push(Packet { kind: MediaKind::Video, time_ms, body: video_body(picture, is_key), is_key, captured });
        while sound * 1024 / 48 <= time_ms {
            let body = audio_body(sounds[sound as usize % sounds.len()]);
            outlet.push(Packet { kind: MediaKind::Audio, time_ms: sound * 1024 / 48, body, is_key: true, captured });
            sound += 1;
        }
        if index % fps == 0 {
            println!("{}", serde_json::to_string(&outlet.status()).unwrap());
        }
    }
}
