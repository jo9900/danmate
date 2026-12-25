//! Run by StreamerPal instead of by the user: no window, no port. Requests
//! arrive on standard input and audio leaves on standard output, so no other
//! program can take part. The model lies in the working directory.
//!
//! In:  one JSON object per line, `{"input": "...", "speed": 1.0}`.
//! Out: one JSON object per line. `{"ready":true}` comes first, then one
//!      answer per request: `{"error":"..."}`, or `{"audioBytes":N}` followed
//!      by N bytes of MP3.

use std::io::{self, BufRead, Write};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde_json::json;

use crate::engine::Engine;
use crate::{normal_speed, SpeechRequest, MAX_TEXT_CHARS};

const EXIT_MODEL_FAILED: i32 = 2;

/// Reads on its own thread so that the end of input is noticed at once, even
/// while loading or speaking. Input ends when StreamerPal quits, crashes or is
/// killed, because the system then closes its end.
fn watch_input() -> Receiver<String> {
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
        std::process::exit(0);
    });
    lines
}

fn speak(engine: &mut Engine, line: &str) -> Result<Vec<u8>, &'static str> {
    let wanted: SpeechRequest = serde_json::from_str(line).map_err(|_| "the request is not valid")?;
    if wanted.input.chars().count() > MAX_TEXT_CHARS {
        return Err("the text is too long");
    }
    engine.speak(&wanted.input, wanted.speed)
}

fn write_answer(output: &mut impl Write, answer: Result<Vec<u8>, &str>) -> io::Result<()> {
    match answer {
        Ok(audio) => {
            writeln!(output, "{}", json!({ "audioBytes": audio.len() }))?;
            output.write_all(&audio)?;
        }
        Err(reason) => writeln!(output, "{}", json!({ "error": reason }))?,
    }
    output.flush()
}

fn serve(warm_up: &str) -> io::Result<()> {
    let lines = watch_input();
    let Some(mut engine) = Engine::load() else {
        std::process::exit(EXIT_MODEL_FAILED);
    };
    // The first synthesis is slower than the rest, so it happens before anyone waits for it.
    if engine.speak(warm_up, normal_speed()).is_err() {
        std::process::exit(EXIT_MODEL_FAILED);
    }
    let mut output = io::stdout().lock();
    writeln!(output, "{}", json!({ "ready": true }))?;
    output.flush()?;
    for line in lines {
        write_answer(&mut output, speak(&mut engine, &line))?;
    }
    Ok(())
}

pub fn run(warm_up: &str) {
    // Writing fails only when nobody is left to read.
    let _ = serve(warm_up);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_follows_its_length() {
        let mut output = Vec::new();
        write_answer(&mut output, Ok(vec![1, 10, 2])).unwrap();
        assert_eq!(output, b"{\"audioBytes\":3}\n\x01\x0a\x02");
    }

    #[test]
    fn a_refusal_is_one_line() {
        let mut output = Vec::new();
        write_answer(&mut output, Err("nothing")).unwrap();
        assert_eq!(output, b"{\"error\":\"nothing\"}\n");
    }
}
