//! What the parts of the scene on air need: running captures, read pictures, drawn texts and widgets.
//! Only the scene on air has any of it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

use super::capture::{Capture, Target};
use super::graphics::{Area, Graphics, Piece};
use super::images::{self, Pixels};
use super::sheets::{Drawing, Sheet, SheetPainter};
use super::system::{AppWindow, Processes, app_windows, exists, is_minimized, screens};
use crate::broadcast::board::Board;
use crate::broadcast::scene::{Caption, Content, Item, PictureChoice, Place, Scene};
use crate::broadcast::{PartState, PartStatus};
use crate::logs;

const LOG_SCOPE: &str = "broadcast";

/// A chosen window or screen. Items with the same choice share it.
struct Shot {
    choice: PictureChoice,
    capture: Option<Capture>,
    target: Option<Target>,
    state: PartState,
}

struct Image {
    file: String,
    piece: Option<(ID3D11Texture2D, (u32, u32))>,
    /// Large files take longer than a picture of the broadcast may.
    reading: Option<Receiver<Result<Pixels>>>,
    state: PartState,
}

pub struct Parts {
    folder: PathBuf,
    painter: SheetPainter,
    shots: Vec<Shot>,
    images: Vec<Image>,
    /// By item.
    sheets: HashMap<String, Sheet>,
    /// By item, with the measured size.
    texts: HashMap<String, (Caption, (u32, u32))>,
}

impl Parts {
    pub fn new(graphics: &Graphics, folder: PathBuf) -> Result<Self> {
        let painter = SheetPainter::new(graphics)?;
        Ok(Self {
            folder,
            painter,
            shots: Vec::new(),
            images: Vec::new(),
            sheets: HashMap::new(),
            texts: HashMap::new(),
        })
    }

    /// Lets go of what this scene does not show and starts what is new in it.
    pub fn set_scene(&mut self, scene: &Scene) -> Result<()> {
        self.shots.retain(|shot| scene.choices().any(|choice| *choice == shot.choice));
        for choice in scene.choices() {
            if !self.shots.iter().any(|shot| shot.choice == *choice) {
                let shot = Shot { choice: choice.clone(), capture: None, target: None, state: PartState::Loading };
                self.shots.push(shot);
            }
        }
        let files = || scene.items.iter().filter_map(|item| match &item.content {
            Content::Image { file } => Some(file),
            _ => None,
        });
        self.images.retain(|image| files().any(|file| *file == image.file));
        for file in files() {
            if !self.images.iter().any(|image| image.file == *file) {
                self.images.push(self.read(file));
            }
        }
        self.sheets.retain(|id, _| scene.items.iter().any(|item| item.id == *id));
        self.texts.retain(|id, _| scene.items.iter().any(|item| item.id == *id));
        for item in &scene.items {
            if let Content::Text { caption } = &item.content
                && self.texts.get(&item.id).is_none_or(|(known, _)| known != caption)
            {
                self.texts.insert(item.id.clone(), (caption.clone(), self.painter.measure(caption)?));
            }
        }
        Ok(())
    }

    fn read(&self, file: &str) -> Image {
        let path = self.folder.join(file);
        let is_there = path.is_file();
        let reading = is_there.then(|| {
            let (answer, answered) = channel();
            std::thread::spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                let _ = answer.send(images::read(&path));
            });
            answered
        });
        let state = if is_there { PartState::Loading } else { PartState::Gone };
        Image { file: file.to_owned(), piece: None, reading, state }
    }

    /// Finds the chosen windows and screens, and again after they went away.
    pub fn follow(&mut self, graphics: &Graphics) {
        let mut windows = None;
        for shot in &mut self.shots {
            shot.follow(graphics, &mut windows);
        }
    }

    /// Moves on to the newest pictures. Returns when the latest of them appeared on the screen.
    pub fn refresh(&mut self, graphics: &Graphics) -> Result<Option<Instant>> {
        for image in &mut self.images {
            image.finish(graphics)?;
        }
        let mut latest = None;
        for capture in self.shots.iter_mut().filter_map(Shot::running) {
            latest = latest.max(capture.refresh()?);
        }
        Ok(latest)
    }

    /// Whether every part that can show something does.
    pub fn is_ready(&self) -> Result<bool> {
        for shot in &self.shots {
            if shot.state == PartState::Loading {
                return Ok(false);
            }
            if let Some(capture) = &shot.capture
                && shot.state == PartState::Showing
                && capture.picture()?.is_none()
            {
                return Ok(false);
            }
        }
        Ok(self.images.iter().all(|image| image.state != PartState::Loading))
    }

    /// The parts of a finished picture of this size, the one at the back first.
    pub fn pieces(
        &mut self,
        graphics: &Graphics,
        scene: &Scene,
        board: &mut Board,
        size: (u32, u32),
    ) -> Result<Vec<Piece>> {
        let revision = board.advance(Instant::now());
        let mut pieces = Vec::with_capacity(scene.items.len() + 1);
        for item in &scene.items {
            pieces.extend(match &item.content {
                Content::Capture { choice } => self.shot(choice)?.map(|(texture, own)| Piece {
                    texture,
                    size: own,
                    place: item.place.fit(own, size),
                    opacity: 1.0,
                }),
                Content::Image { file } => {
                    let image = self.images.iter().find(|image| image.file == *file);
                    image.and_then(|image| image.piece.clone()).map(|(texture, own)| Piece {
                        texture,
                        size: own,
                        place: item.place.fit(own, size),
                        opacity: 1.0,
                    })
                }
                Content::Text { caption } => {
                    let Some(&(_, own)) = self.texts.get(&item.id) else { continue };
                    let place = item.place.hold(caption, own, size);
                    self.sheet(graphics, item, place, Drawing::Text(caption.clone()), board, size)?
                }
                Content::Chat { font_size } => {
                    self.sheet(graphics, item, item.place, Drawing::Chat(revision, *font_size), board, size)?
                }
                Content::Alerts { font_size } => {
                    self.sheet(graphics, item, item.place, Drawing::Alerts(revision, *font_size), board, size)?
                }
                Content::Goal { font_size } => {
                    self.sheet(graphics, item, item.place, Drawing::Goal(revision, *font_size), board, size)?
                }
            });
        }
        Ok(pieces)
    }

    fn shot(&self, choice: &PictureChoice) -> Result<Option<(ID3D11Texture2D, (u32, u32))>> {
        let shot = self.shots.iter().find(|shot| shot.choice == *choice);
        let Some(capture) = shot.and_then(|shot| shot.capture.as_ref()) else { return Ok(None) };
        Ok(capture.picture()?.map(|(texture, width, height)| (texture, (width, height))))
    }

    /// Sheets have exactly the pixels they cover, so that letters stay sharp.
    fn sheet(
        &mut self,
        graphics: &Graphics,
        item: &Item,
        place: Place,
        drawing: Drawing,
        board: &Board,
        size: (u32, u32),
    ) -> Result<Option<Piece>> {
        let area = Area::of(place, size.0, size.1);
        let own = (area.width, area.height);
        if self.sheets.get(&item.id).is_none_or(|sheet| sheet.size != own) {
            self.sheets.insert(item.id.clone(), self.painter.sheet(graphics, own)?);
        }
        let Some(sheet) = self.sheets.get_mut(&item.id) else { return Ok(None) };
        self.painter.update(sheet, drawing, board, size.1)?;
        Ok((!sheet.is_empty).then(|| Piece { texture: sheet.texture.clone(), size: own, place, opacity: 1.0 }))
    }

    pub fn status(&self, scene: &Scene) -> Result<Vec<PartStatus>> {
        let mut parts = Vec::new();
        for item in &scene.items {
            let (state, own) = match &item.content {
                Content::Capture { choice } => {
                    let Some(shot) = self.shots.iter().find(|shot| shot.choice == *choice) else { continue };
                    (shot.state, self.shot(choice)?.map(|(_, own)| own))
                }
                Content::Image { file } => {
                    let Some(image) = self.images.iter().find(|image| image.file == *file) else { continue };
                    (image.state, image.piece.as_ref().map(|(_, own)| *own))
                }
                Content::Text { .. } => (PartState::Showing, self.texts.get(&item.id).map(|(_, own)| *own)),
                Content::Chat { .. } | Content::Alerts { .. } | Content::Goal { .. } => continue,
            };
            let (width, height) = own.unwrap_or_default();
            parts.push(PartStatus { id: item.id.clone(), state, width, height });
        }
        Ok(parts)
    }
}

impl Image {
    fn finish(&mut self, graphics: &Graphics) -> Result<()> {
        let Some(reading) = &self.reading else { return Ok(()) };
        self.state = match reading.try_recv() {
            Err(TryRecvError::Empty) => return Ok(()),
            Ok(Ok(pixels)) => {
                let texture = graphics.still(&pixels.colors, pixels.size.0, pixels.size.1)?;
                self.piece = Some((texture, pixels.size));
                PartState::Showing
            }
            Ok(Err(error)) => {
                logs::warn(LOG_SCOPE, &format!("cannot read a picture file: {error}"));
                PartState::Failed
            }
            Err(TryRecvError::Disconnected) => PartState::Failed,
        };
        self.reading = None;
        Ok(())
    }
}

impl Shot {
    fn running(&mut self) -> Option<&mut Capture> {
        self.capture.as_mut().filter(|capture| !capture.is_closed())
    }

    fn follow(&mut self, graphics: &Graphics, windows: &mut Option<Vec<AppWindow>>) {
        let is_gone = matches!(self.target, Some(Target::Window(window)) if !exists(window));
        if is_gone || self.capture.as_ref().is_some_and(Capture::is_closed) {
            self.capture = None;
            self.target = None;
        }
        if self.capture.is_none() {
            let Some(target) = find(&self.choice, windows) else {
                self.state = PartState::Gone;
                return;
            };
            match Capture::start(graphics, target) {
                Ok(capture) => (self.capture, self.target) = (Some(capture), Some(target)),
                Err(error) => {
                    logs::warn(LOG_SCOPE, &format!("cannot capture the chosen picture: {error}"));
                    self.state = PartState::Failed;
                    return;
                }
            }
        }
        self.state = match self.target {
            Some(Target::Window(window)) if is_minimized(window) => PartState::Minimized,
            _ => PartState::Showing,
        };
    }
}

/// A window only counts when program and title are the same and there is just one like it.
/// Showing nothing is better than showing the wrong window to an audience.
/// `windows` is filled when it is needed for the first time.
fn find(choice: &PictureChoice, windows: &mut Option<Vec<AppWindow>>) -> Option<Target> {
    match choice {
        PictureChoice::Screen { name } => {
            screens().into_iter().find(|screen| screen.name == *name).map(|screen| Target::Screen(screen.handle))
        }
        PictureChoice::Window { handle, program, title } => {
            let windows = windows.get_or_insert_with(|| app_windows(&Processes::snapshot()));
            let is_picked = |window: &&AppWindow| {
                handle.is_some_and(|handle| handle == window.handle as i64) && window.program == *program
            };
            if let Some(window) = windows.iter().find(is_picked) {
                return Some(Target::Window(window.handle));
            }
            let mut same = windows.iter().filter(|window| window.program == *program && window.title == *title);
            let found = same.next()?;
            same.next().is_none().then_some(Target::Window(found.handle))
        }
    }
}
