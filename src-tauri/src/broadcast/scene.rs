//! What a scene shows and where each part of it stands in the picture.

use serde::Deserialize;

/// Text measurements are given for this font size and picture height.
pub const REFERENCE_FONT_SIZE: f32 = 100.0;
pub const REFERENCE_HEIGHT: f32 = 1080.0;

/// An area as shares of the picture, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PictureChoice {
    Window {
        /// Known while the window that was picked is still open.
        handle: Option<i64>,
        program: String,
        title: String,
    },
    Screen {
        name: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Caption {
    pub text: String,
    /// Pixels in a picture 1080 lines high.
    pub font_size: f32,
    /// Red, green and blue, 0 to 255.
    pub color: [u8; 3],
    pub is_bold: bool,
    pub has_backing: bool,
    pub alignment: Alignment,
}

/// Widgets fill their area. Everything else keeps its own shape.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Content {
    Capture { choice: PictureChoice },
    /// `file` is a name in the program's own folder of pictures.
    Image { file: String },
    Text { caption: Caption },
    /// Font sizes are pixels in a picture 1080 lines high.
    Chat { font_size: f32 },
    Alerts { font_size: f32 },
    Goal { font_size: f32 },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
    pub id: String,
    pub place: Place,
    pub content: Content,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Scene {
    pub id: String,
    /// Visible parts only, the one at the back first.
    pub items: Vec<Item>,
}

impl Scene {
    pub fn choices(&self) -> impl Iterator<Item = &PictureChoice> {
        self.items.iter().filter_map(|item| match &item.content {
            Content::Capture { choice } => Some(choice),
            _ => None,
        })
    }

    pub fn has_alerts(&self) -> bool {
        self.items.iter().any(|item| matches!(item.content, Content::Alerts { .. }))
    }
}

impl Place {
    pub const WHOLE: Self = Self { x: 0.0, y: 0.0, width: 1.0, height: 1.0 };

    /// The largest centred area with the shape of `size`, in a picture of the shape `picture`.
    pub fn fit(self, size: (u32, u32), picture: (u32, u32)) -> Self {
        // Height as a share of the picture for each share of its width.
        let slope = size.1 as f32 / size.0 as f32 * picture.0 as f32 / picture.1 as f32;
        let width = self.width.min(self.height / slope);
        let height = width * slope;
        Self { x: self.x + (self.width - width) / 2.0, y: self.y + (self.height - height) / 2.0, width, height }
    }

    /// Where a text with the measured `size` stands. It keeps its font size when the words change and
    /// grows away from the side it is aligned to, and only gets smaller when the picture is too small.
    pub fn hold(self, caption: &Caption, size: (u32, u32), picture: (u32, u32)) -> Self {
        let scale = caption.font_size / REFERENCE_FONT_SIZE / REFERENCE_HEIGHT;
        let height = size.1 as f32 * scale;
        let width = size.0 as f32 * scale * picture.1 as f32 / picture.0 as f32;
        let shrink = (1.0 / width.max(height)).min(1.0);
        let (width, height) = (width * shrink, height * shrink);
        let x = match caption.alignment {
            Alignment::Left => self.x,
            Alignment::Center => self.x + (self.width - width) / 2.0,
            Alignment::Right => self.x + self.width - width,
        };
        Self { x: x.min(1.0 - width).max(0.0), y: self.y.min(1.0 - height).max(0.0), width, height }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: (u32, u32) = (1920, 1080);

    fn is_close(a: Place, b: Place) -> bool {
        [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].iter().all(|gap| gap.abs() < 0.001)
    }

    fn caption(alignment: Alignment) -> Caption {
        let text = "a".into();
        Caption { text, font_size: 50.0, color: [255; 3], is_bold: false, has_backing: false, alignment }
    }

    #[test]
    fn the_same_shape_fills_the_picture() {
        assert!(is_close(Place::WHOLE.fit((2560, 1440), FULL_HD), Place::WHOLE));
    }

    #[test]
    fn other_shapes_are_centred() {
        let old = Place::WHOLE.fit((1024, 768), FULL_HD);
        assert!(is_close(old, Place { x: 0.125, y: 0.0, width: 0.75, height: 1.0 }));
        let wide = Place::WHOLE.fit((3440, 1440), FULL_HD);
        assert!(wide.width > 0.999 && (wide.y - (1.0 - wide.y - wide.height)).abs() < 0.001);
    }

    #[test]
    fn text_keeps_its_size_and_grows_away_from_its_side() {
        let place = Place { x: 0.4, y: 0.5, width: 0.2, height: 0.1 };
        let left = place.hold(&caption(Alignment::Left), (960, 200), FULL_HD);
        assert!(is_close(left, Place { x: 0.4, y: 0.5, width: 0.25, height: 0.0926 }));
        let center = place.hold(&caption(Alignment::Center), (960, 200), FULL_HD);
        assert!((center.x + center.width / 2.0 - 0.5).abs() < 0.001);
        let right = place.hold(&caption(Alignment::Right), (960, 200), FULL_HD);
        assert!((right.x + right.width - 0.6).abs() < 0.001);
    }

    #[test]
    fn long_text_stays_inside_the_picture() {
        let place = Place { x: 0.9, y: 0.95, width: 0.05, height: 0.05 };
        let long = place.hold(&caption(Alignment::Left), (9600, 200), FULL_HD);
        assert!(long.x.abs() < 0.001 && (long.width - 1.0).abs() < 0.001 && long.y + long.height <= 1.001);
    }

    #[test]
    fn reads_what_the_interface_sends() {
        let scene = r#"{"id":"a","items":[
            {"id":"1","place":{"x":0,"y":0,"width":1,"height":1},
             "content":{"kind":"capture","choice":{"kind":"window","handle":null,"program":"g.exe","title":"G"}}},
            {"id":"2","place":{"x":0,"y":0,"width":1,"height":1},"content":{"kind":"text","caption":
              {"text":"hi","fontSize":60,"color":[255,0,0],"isBold":true,"hasBacking":false,"alignment":"center"}}},
            {"id":"3","place":{"x":0,"y":0,"width":1,"height":1},"content":{"kind":"alerts","fontSize":30}}]}"#;
        let scene: Scene = serde_json::from_str(scene).unwrap();
        assert_eq!(scene.choices().count(), 1);
        assert!(scene.has_alerts());
    }
}
