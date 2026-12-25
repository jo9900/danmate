//! Draws texts, the chat box, the alert and the goal bar, each into a transparent picture of its own,
//! and only again when something changed.

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::{Interface, Result, w};
use windows_numerics::Vector2;

use super::graphics::Graphics;
use crate::broadcast::board::{Alert, Board, Row, RowStyle};
use crate::broadcast::scene::{Alignment, Caption, REFERENCE_FONT_SIZE, REFERENCE_HEIGHT};
use crate::widgets::Goal;

const ACCENT: [f32; 3] = [1.0, 0.42, 0.24];
const ON_ACCENT: [f32; 3] = [0.12, 0.04, 0.01];
const TEXT: [f32; 3] = [1.0, 1.0, 1.0];
const NAME: [f32; 3] = [0.77, 0.8, 0.83];
const BACKING: [f32; 3] = [0.04, 0.04, 0.05];
/// An alert has to stay readable even when the backing is set fully transparent.
const LOWEST_ALERT_BACKING: f32 = 0.85;
const QUIET_OPACITY: f32 = 0.75;
const TEXT_BACKING: f32 = 0.7;
/// Space around a text, for each pixel of its font size.
const TEXT_PADDING: (f32, f32) = (0.4, 0.2);

/// What a sheet shows. Equal ones look the same.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawing {
    Text(Caption),
    /// The board's revision and the font size.
    Chat(u64, f32),
    Alerts(u64, f32),
    Goal(u64, f32),
}

pub struct Sheet {
    pub texture: ID3D11Texture2D,
    pub size: (u32, u32),
    /// Chat without messages, for example.
    pub is_empty: bool,
    target: ID2D1Bitmap1,
    drawing: Option<Drawing>,
}

/// The tools all sheets are drawn with.
pub struct SheetPainter {
    context: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    fonts: IDWriteFactory,
}

struct Style {
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    alignment: DWRITE_TEXT_ALIGNMENT,
}

struct Text {
    layout: IDWriteTextLayout,
    height: f32,
}

impl SheetPainter {
    pub fn new(graphics: &Graphics) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)?;
            let device = factory.CreateDevice(&graphics.device.cast::<IDXGIDevice>()?)?;
            let context = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            // Coloured edges only suit an opaque background.
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = context.CreateSolidColorBrush(&color(TEXT, 1.0), None)?;
            Ok(Self { context, brush, fonts: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? })
        }
    }

    pub fn sheet(&self, graphics: &Graphics, size: (u32, u32)) -> Result<Sheet> {
        let texture = graphics.layer(size.0, size.1)?;
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let surface: IDXGISurface = texture.cast()?;
        let target = unsafe { self.context.CreateBitmapFromDxgiSurface(&surface, Some(&properties))? };
        Ok(Sheet { texture, size, is_empty: true, target, drawing: None })
    }

    /// `picture_height` turns font sizes into pixels.
    pub fn update(&self, sheet: &mut Sheet, drawing: Drawing, board: &Board, picture_height: u32) -> Result<()> {
        if sheet.drawing.as_ref() == Some(&drawing) {
            return Ok(());
        }
        unsafe {
            self.context.SetTarget(&sheet.target);
            self.context.BeginDraw();
            self.context.Clear(Some(&color([0.0; 3], 0.0)));
        }
        let drawn = self.draw(&drawing, board, sheet.size, picture_height as f32 / REFERENCE_HEIGHT);
        unsafe {
            self.context.EndDraw(None, None)?;
            self.context.SetTarget(None);
        }
        sheet.is_empty = !drawn?;
        sheet.drawing = Some(drawing);
        Ok(())
    }

    /// Whether there was anything to draw.
    fn draw(&self, drawing: &Drawing, board: &Board, (width, height): (u32, u32), scale: f32) -> Result<bool> {
        let area = rect(0.0, 0.0, width as f32, height as f32);
        let pixels = |font_size: f32| (font_size * scale).max(8.0);
        match drawing {
            Drawing::Text(caption) => self.draw_caption(caption, area)?,
            Drawing::Chat(_, font_size) => {
                if board.rows().next().is_none() {
                    return Ok(false);
                }
                self.draw_chat(board, area, pixels(*font_size))?;
            }
            Drawing::Alerts(_, font_size) => {
                let Some((alert, opacity)) = board.alert() else { return Ok(false) };
                self.draw_alert(alert, opacity, board.backing(), area, pixels(*font_size))?;
            }
            Drawing::Goal(_, font_size) => {
                let Some(goal) = board.goal() else { return Ok(false) };
                self.draw_goal(goal, board.backing(), area, pixels(*font_size))?;
            }
        }
        Ok(true)
    }

    /// Size of a text with its padding, at the reference font size.
    pub fn measure(&self, caption: &Caption) -> Result<(u32, u32)> {
        let size = measure(&self.caption_layout(caption, REFERENCE_FONT_SIZE, None)?)?;
        let (side, top) = TEXT_PADDING;
        let width = size.widthIncludingTrailingWhitespace + 2.0 * side * REFERENCE_FONT_SIZE;
        let height = size.height + 2.0 * top * REFERENCE_FONT_SIZE;
        Ok((width.ceil().max(1.0) as u32, height.ceil().max(1.0) as u32))
    }

    /// Without a width, lines are as long as they are.
    fn caption_layout(&self, caption: &Caption, size: f32, width: Option<f32>) -> Result<IDWriteTextLayout> {
        let weight = if caption.is_bold { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let alignment = match caption.alignment {
            Alignment::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            Alignment::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            Alignment::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        // Measuring needs plain lines: aligned ones reach as far as the space they get.
        let alignment = if width.is_some() { alignment } else { DWRITE_TEXT_ALIGNMENT_LEADING };
        let text = self.text(&caption.text, &Style { size, weight, alignment }, width.unwrap_or(f32::MAX))?;
        unsafe { text.layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)? };
        Ok(text.layout)
    }

    /// Fills the area: the sheet already has the shape of the text.
    fn draw_caption(&self, caption: &Caption, area: D2D_RECT_F) -> Result<()> {
        let natural = self.measure(caption)?;
        let size = REFERENCE_FONT_SIZE * (area.right / natural.0 as f32).min(area.bottom / natural.1 as f32);
        if caption.has_backing {
            self.fill(area, size * 0.2, BACKING, TEXT_BACKING);
        }
        let side = TEXT_PADDING.0 * size;
        let layout = self.caption_layout(caption, size, Some(area.right - 2.0 * side))?;
        let top = (area.bottom - measure(&layout)?.height) / 2.0;
        let text = Text { layout, height: 0.0 };
        self.write(&text, side, top, caption.color.map(|part| f32::from(part) / 255.0), 1.0);
        Ok(())
    }

    /// Rows stand on the lower edge, so older ones leave through the top.
    fn draw_chat(&self, board: &Board, area: D2D_RECT_F, size: f32) -> Result<()> {
        let (padding, gap, inset) = (size * 0.5, size * 0.25, size * 0.4);
        let text_width = area.right - area.left - 2.0 * (padding + inset);
        let mut top = area.bottom - padding;
        let mut rows = Vec::new();
        for row in board.rows().rev() {
            let text = self.row_text(row, size, text_width)?;
            let height = text.height + if row.style == RowStyle::Paid { inset * 1.2 } else { gap * 0.5 };
            top -= height;
            rows.push((row, text, top, height));
            if top <= area.top {
                break;
            }
            top -= gap;
        }
        let backing = rect(area.left, (top - padding + gap).max(area.top), area.right - area.left, 0.0);
        self.fill(D2D_RECT_F { bottom: area.bottom, ..backing }, size * 0.5, BACKING, board.backing());
        for (row, text, top, height) in rows {
            let left = area.left + padding;
            if row.style == RowStyle::Paid {
                self.fill(rect(left, top, area.right - padding - left, height), size * 0.4, ACCENT, 1.0);
            }
            let (tint, opacity) = match row.style {
                RowStyle::Plain => (TEXT, 1.0),
                RowStyle::Accent => (ACCENT, 1.0),
                RowStyle::Paid => (ON_ACCENT, 1.0),
                RowStyle::Quiet => (TEXT, QUIET_OPACITY),
            };
            self.write(&text, left + inset, top + (height - text.height) / 2.0, tint, opacity);
        }
        Ok(())
    }

    fn row_text(&self, row: &Row, size: f32, width: f32) -> Result<Text> {
        let price = row.price.as_ref().map(|price| format!("{price}  ")).unwrap_or_default();
        let lead = format!("{price}{}", row.name);
        let is_paid = row.style == RowStyle::Paid;
        let size = if row.style == RowStyle::Quiet { size * 0.875 } else { size };
        let weight = if is_paid { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
        let style = Style { size, weight, alignment: DWRITE_TEXT_ALIGNMENT_LEADING };
        let text = self.text(&format!("{lead}  {}", row.text), &style, width)?;
        let name = DWRITE_TEXT_RANGE { startPosition: 0, length: lead.encode_utf16().count() as u32 };
        unsafe {
            if row.style != RowStyle::Quiet {
                text.layout.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, name)?;
            }
            if row.style == RowStyle::Plain {
                let brush = self.context.CreateSolidColorBrush(&color(NAME, 1.0), None)?;
                text.layout.SetDrawingEffect(&brush, name)?;
            }
        }
        Ok(text)
    }

    /// A card in the middle of its area, as wide as its text needs.
    fn draw_alert(&self, alert: &Alert, opacity: f32, backing: f32, area: D2D_RECT_F, size: f32) -> Result<()> {
        let (side, padding) = (size * 1.5, size * 0.8);
        let widest = area.right - area.left - 2.0 * side;
        let line = |text: &str, scale: f32, weight| {
            self.text(text, &Style { size: size * scale, weight, alignment: DWRITE_TEXT_ALIGNMENT_CENTER }, widest)
        };
        let lines = [
            (line(&alert.heading, 0.9, DWRITE_FONT_WEIGHT_BOLD)?, ACCENT),
            (line(&alert.name, 1.5, DWRITE_FONT_WEIGHT_BOLD)?, TEXT),
            (line(&alert.detail, 1.0, DWRITE_FONT_WEIGHT_NORMAL)?, NAME),
        ];
        let mut text_width = size * 10.0;
        for (text, _) in &lines {
            text_width = text_width.max(measure(&text.layout)?.width);
        }
        let width = (text_width.min(widest)) + 2.0 * side;
        let height = lines.iter().map(|(text, _)| text.height).sum::<f32>() + 2.0 * padding;
        let left = f32::midpoint(area.left, area.right) - width / 2.0;
        let mut top = (f32::midpoint(area.top, area.bottom) - height / 2.0).max(area.top);
        let border = (size * 0.12).max(1.0);
        let card = rect(left + border, top + border, width - 2.0 * border, height - 2.0 * border);
        self.fill(card, size * 0.5, BACKING, backing.max(LOWEST_ALERT_BACKING) * opacity);
        self.outline(card, size * 0.5, border, opacity);
        top += padding;
        for (text, tint) in &lines {
            self.write(text, area.left + side, top, *tint, opacity);
            top += text.height;
        }
        Ok(())
    }

    fn draw_goal(&self, goal: &Goal, backing: f32, area: D2D_RECT_F, size: f32) -> Result<()> {
        let (padding, track) = (size * 0.8, size * 0.6);
        let width = area.right - area.left - 2.0 * padding;
        let line = |text: &str, alignment| {
            self.text(text, &Style { size, weight: DWRITE_FONT_WEIGHT_SEMI_BOLD, alignment }, width)
        };
        let label = line(&goal.label, DWRITE_TEXT_ALIGNMENT_LEADING)?;
        let numbers = line(&format!("{} / {}", goal.current, goal.target), DWRITE_TEXT_ALIGNMENT_TRAILING)?;
        let height = label.height + track + padding * 1.8;
        let top = (area.bottom - height).max(area.top);
        self.fill(rect(area.left, top, area.right - area.left, height), size * 0.5, BACKING, backing);
        let (left, top) = (area.left + padding, top + padding * 0.6);
        self.write(&label, left, top, TEXT, 1.0);
        self.write(&numbers, left, top, NAME, 1.0);
        let ratio = if goal.target > 0.0 { (goal.current / goal.target).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let top = top + label.height + padding * 0.3;
        self.fill(rect(left, top, width, track), track / 2.0, TEXT, 0.16);
        if ratio > 0.0 {
            self.fill(rect(left, top, (width * ratio).max(track), track), track / 2.0, ACCENT, 1.0);
        }
        Ok(())
    }

    fn text(&self, content: &str, style: &Style, width: f32) -> Result<Text> {
        let content: Vec<u16> = content.encode_utf16().collect();
        unsafe {
            // Other scripts and emoji come from the fonts Windows falls back to.
            let format = self.fonts.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                style.weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                style.size,
                w!("zh-CN"),
            )?;
            format.SetTextAlignment(style.alignment)?;
            let layout = self.fonts.CreateTextLayout(&content, &format, width.max(1.0), f32::MAX)?;
            let height = measure(&layout)?.height;
            Ok(Text { layout, height })
        }
    }

    fn write(&self, text: &Text, x: f32, y: f32, tint: [f32; 3], opacity: f32) {
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        unsafe {
            self.brush.SetColor(&color(tint, opacity));
            self.context.DrawTextLayout(Vector2 { X: x, Y: y }, &text.layout, &self.brush, options);
        }
    }

    fn fill(&self, rect: D2D_RECT_F, radius: f32, tint: [f32; 3], opacity: f32) {
        unsafe {
            self.brush.SetColor(&color(tint, opacity));
            self.context.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }, &self.brush);
        }
    }

    fn outline(&self, rect: D2D_RECT_F, radius: f32, thickness: f32, opacity: f32) {
        unsafe {
            self.brush.SetColor(&color(ACCENT, opacity));
            let shape = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };
            self.context.DrawRoundedRectangle(&shape, &self.brush, thickness, None);
        }
    }
}

fn color([r, g, b]: [f32; 3], a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

fn rect(left: f32, top: f32, width: f32, height: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right: left + width, bottom: top + height }
}

fn measure(layout: &IDWriteTextLayout) -> Result<DWRITE_TEXT_METRICS> {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    unsafe { layout.GetMetrics(&mut metrics)? };
    Ok(metrics)
}
