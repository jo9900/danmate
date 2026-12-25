//! Reads chat lines with MeloTTS. Started by hand it is a small local server;
//! started by StreamerPal it talks over standard input and output.

mod engine;
mod managed;
mod text;

use std::io::Read;
use std::net::Ipv4Addr;
use std::time::Instant;

use serde::Deserialize;
use tiny_http::{Header, Method, Request, Response, Server};

use engine::Engine;

/// StreamerPal passes this when it runs the program itself.
const MANAGED_FLAG: &str = "--managed";
const PORT: u16 = 9880;
const MAX_BODY_BYTES: u64 = 16 * 1024;
const MAX_TEXT_CHARS: usize = 200;
const MP3: &str = "audio/mpeg";
const JSON: &str = "application/json";
const HTML: &str = "text/html; charset=utf-8";

#[derive(Deserialize)]
struct Messages {
    title: String,
    loading: String,
    ready: String,
    settings: String,
    #[serde(rename = "baseUrl")]
    base_url: String,
    key: String,
    model: String,
    voice: String,
    check: String,
    spoken: String,
    failed: String,
    #[serde(rename = "modelMissing")]
    model_missing: String,
    #[serde(rename = "portBusy")]
    port_busy: String,
    #[serde(rename = "pressEnter")]
    press_enter: String,
    #[serde(rename = "pageReady")]
    page_ready: String,
    sample: String,
}

#[derive(Deserialize)]
struct SpeechRequest {
    input: String,
    #[serde(default = "normal_speed")]
    speed: f32,
}

fn normal_speed() -> f32 {
    1.0
}

struct Answer {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

impl Answer {
    fn error(status: u16, message: &str) -> Self {
        let body = serde_json::json!({ "error": { "message": message } });
        Self { status, content_type: JSON, body: body.to_string().into_bytes() }
    }
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request.headers().iter().find(|header| header.field.equiv(name)).map(|header| header.value.as_str())
}

/// Only programs on this computer may ask. A web page open in the browser can
/// also reach 127.0.0.1, but it sends its own origin or host name.
fn is_local_caller(request: &Request) -> bool {
    let is_local_host =
        header(request, "Host").is_some_and(|host| host == format!("127.0.0.1:{PORT}") || host == format!("localhost:{PORT}"));
    is_local_host && header(request, "Origin").is_none()
}

fn synthesize(engine: &mut Engine, messages: &Messages, text: &str, speed: f32) -> Answer {
    let started = Instant::now();
    match engine.speak(text, speed) {
        Ok(body) => {
            println!("{} {}", messages.spoken, started.elapsed().as_millis());
            Answer { status: 200, content_type: MP3, body }
        }
        Err(reason) => {
            println!("{} {reason}", messages.failed);
            Answer::error(400, reason)
        }
    }
}

fn speech(engine: &mut Engine, messages: &Messages, request: &mut Request) -> Answer {
    let mut body = Vec::new();
    if request.as_reader().take(MAX_BODY_BYTES + 1).read_to_end(&mut body).is_err() {
        return Answer::error(400, "the request could not be read");
    }
    if body.len() as u64 > MAX_BODY_BYTES {
        return Answer::error(413, "the request is too large");
    }
    let Ok(wanted) = serde_json::from_slice::<SpeechRequest>(&body) else {
        return Answer::error(400, "the request is not valid JSON with an input field");
    };
    if wanted.input.chars().count() > MAX_TEXT_CHARS {
        return Answer::error(400, "the text is longer than 200 characters");
    }
    synthesize(engine, messages, &wanted.input, wanted.speed)
}

fn test_page(messages: &Messages) -> Answer {
    let page = format!(
        "<!DOCTYPE html><meta charset=utf-8><title>{0}</title><body style=\"font:18px sans-serif;margin:3em\"><h1>{0}</h1><p>{1}</p><audio controls src=/test.mp3></audio>",
        messages.title, messages.page_ready
    );
    Answer { status: 200, content_type: HTML, body: page.into_bytes() }
}

fn answer(engine: &mut Engine, messages: &Messages, request: &mut Request) -> Answer {
    if !is_local_caller(request) {
        return Answer::error(403, "only programs on this computer may use this service");
    }
    let path = request.url().split('?').next().unwrap_or_default().to_owned();
    match (request.method(), path.as_str()) {
        (Method::Post, "/v1/audio/speech" | "/audio/speech") => speech(engine, messages, request),
        (Method::Get, "/") => test_page(messages),
        (Method::Get, "/test.mp3") => synthesize(engine, messages, &messages.sample, normal_speed()),
        _ => Answer::error(404, "no such address"),
    }
}

fn respond(request: Request, answer: Answer) {
    let mut response = Response::from_data(answer.body).with_status_code(answer.status);
    if let Ok(content_type) = Header::from_bytes("Content-Type", answer.content_type) {
        response.add_header(content_type);
    }
    // The caller may have given up waiting; there is nobody left to tell.
    let _ = request.respond(response);
}

fn show_settings(messages: &Messages) {
    println!("\n{}\n\n{}", messages.ready, messages.settings);
    println!("{} http://127.0.0.1:{PORT}/v1", messages.base_url);
    println!("{}\n{}\n{}", messages.key, messages.model, messages.voice);
    println!("\n{}\nhttp://127.0.0.1:{PORT}/\n", messages.check);
}

fn run(messages: &Messages) -> Result<(), String> {
    let server = Server::http((Ipv4Addr::LOCALHOST, PORT)).map_err(|_| messages.port_busy.clone())?;
    println!("{}\n{}", messages.title, messages.loading);
    let mut engine = Engine::load().ok_or_else(|| messages.model_missing.clone())?;
    // The first synthesis is slower than the rest, so it happens before anyone waits for it.
    engine.speak(&messages.sample, normal_speed()).map_err(str::to_owned)?;
    show_settings(messages);
    for mut request in server.incoming_requests() {
        let answer = answer(&mut engine, messages, &mut request);
        respond(request, answer);
    }
    Ok(())
}

/// The model lies next to the program, wherever it was started from.
fn enter_program_folder() {
    if let Some(folder) = std::env::current_exe().ok().and_then(|program| program.parent().map(ToOwned::to_owned)) {
        let _ = std::env::set_current_dir(folder);
    }
}

fn main() {
    let messages: Messages =
        serde_json::from_str(include_str!("../assets/messages.zh-CN.json")).expect("bundled messages are valid");
    if std::env::args().nth(1).as_deref() == Some(MANAGED_FLAG) {
        return managed::run(&messages.sample);
    }
    enter_program_folder();
    if let Err(problem) = run(&messages) {
        println!("\n{problem}\n{}", messages.press_enter);
        let _ = std::io::stdin().read_line(&mut String::new());
        std::process::exit(1);
    }
}
