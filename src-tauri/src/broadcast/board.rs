//! What the chat box, the alerts and the goal bar in the broadcast picture show at a given moment.
//! Drawing them is up to the engine.

use std::collections::VecDeque;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::events::LiveEvent;
use crate::widgets::{Goal, Language, WidgetConfig};

const MAX_ROWS: usize = 40;
const MAX_QUEUED_ALERTS: usize = 20;
/// Viewers who enter within this time share one line, so a busy room cannot push chat out.
const ENTER_MERGE: Duration = Duration::from_secs(2);
const ALERT_VISIBLE: Duration = Duration::from_secs(4);
const ALERT_FADE: Duration = Duration::from_millis(220);
const ALERT_PAUSE: Duration = Duration::from_millis(200);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Words {
    gift_heading: String,
    guard_heading: String,
    follow_heading: String,
    sent: String,
    followed: String,
    entered: String,
    entered_with_others: String,
    guards: [String; 3],
    months: String,
}

#[derive(Deserialize)]
struct AllWords {
    #[serde(rename = "zh-CN")]
    simplified: Words,
    #[serde(rename = "zh-TW")]
    traditional: Words,
}

static WORDS: LazyLock<AllWords> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../locales/widgets.json")).expect("valid widget words"));

impl Words {
    fn of(language: Language) -> &'static Self {
        match language {
            Language::SimplifiedChinese => &WORDS.simplified,
            Language::TraditionalChinese => &WORDS.traditional,
        }
    }

    fn guard(&self, level: u8, months: u32) -> String {
        let name = usize::from(level).checked_sub(1).and_then(|index| self.guards.get(index));
        let name = name.map_or("", String::as_str);
        if months > 1 { format!("{name} {months}{}", self.months) } else { name.to_owned() }
    }
}

/// A widget's area as shares of the picture, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub is_on: bool,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardLayout {
    /// Pixels in a picture 1080 lines high.
    pub font_size: f32,
    pub chat: Place,
    pub alerts: Place,
    pub goal: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowStyle {
    Plain,
    /// Gifts and memberships.
    Accent,
    Paid,
    /// Someone entered.
    Quiet,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub style: RowStyle,
    pub price: Option<String>,
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub heading: String,
    pub name: String,
    pub detail: String,
}

#[derive(Default)]
pub struct Board {
    config: WidgetConfig,
    layout: BoardLayout,
    rows: VecDeque<Row>,
    entered: Vec<String>,
    last_entered: Option<Instant>,
    alerts: VecDeque<Alert>,
    showing: Option<(Alert, Instant)>,
    alert_opacity: f32,
    revision: u64,
}

impl Board {
    pub fn layout(&self) -> &BoardLayout {
        &self.layout
    }

    pub fn rows(&self) -> impl DoubleEndedIterator<Item = &Row> {
        self.rows.iter()
    }

    /// The alert on screen and its opacity.
    pub fn alert(&self) -> Option<(&Alert, f32)> {
        self.showing.as_ref().map(|(alert, _)| (alert, self.alert_opacity))
    }

    pub fn goal(&self) -> Option<&Goal> {
        self.config.goal.as_ref()
    }

    /// Opacity of the dark backing behind the text, 0 to 1.
    pub fn backing(&self) -> f32 {
        (self.config.opacity / 100.0).clamp(0.0, 1.0) as f32
    }

    pub fn set_config(&mut self, config: WidgetConfig) {
        if !config.show_enter {
            self.entered.clear();
            self.rows.retain(|row| row.style != RowStyle::Quiet);
        }
        self.config = config;
        self.revision += 1;
    }

    pub fn set_layout(&mut self, layout: BoardLayout) {
        if !layout.alerts.is_on {
            self.alerts.clear();
            self.showing = None;
        }
        self.layout = layout;
        self.revision += 1;
    }

    pub fn handle(&mut self, event: &LiveEvent) {
        if let LiveEvent::Enter { user, .. } = event {
            if self.config.show_enter {
                self.entered.push(user.clone());
            }
            return;
        }
        if let Some(row) = self.row_for(event) {
            self.push_row(row);
        }
        if self.layout.alerts.is_on
            && let Some(alert) = self.alert_for(event)
        {
            if self.alerts.len() == MAX_QUEUED_ALERTS {
                self.alerts.pop_front();
            }
            self.alerts.push_back(alert);
        }
    }

    /// Lets time pass. The returned number changes whenever something looks different.
    pub fn advance(&mut self, now: Instant) -> u64 {
        self.show_entered(now);
        self.show_alerts(now);
        self.revision
    }

    fn push_row(&mut self, row: Row) {
        if self.rows.len() == MAX_ROWS {
            self.rows.pop_front();
        }
        self.rows.push_back(row);
        self.revision += 1;
    }

    fn show_entered(&mut self, now: Instant) {
        let Some(latest) = self.entered.last() else { return };
        if self.last_entered.is_some_and(|last| now.saturating_duration_since(last) < ENTER_MERGE) {
            return;
        }
        let words = Words::of(self.config.language);
        let text = match self.entered.len() - 1 {
            0 => words.entered.clone(),
            others => words.entered_with_others.replace("{count}", &others.to_string()),
        };
        let row = Row { style: RowStyle::Quiet, price: None, name: latest.clone(), text };
        self.entered.clear();
        self.last_entered = Some(now);
        self.rows.retain(|row| row.style != RowStyle::Quiet);
        self.push_row(row);
    }

    fn show_alerts(&mut self, now: Instant) {
        if let Some((_, since)) = &self.showing {
            let age = now.saturating_duration_since(*since);
            if age >= ALERT_VISIBLE + ALERT_PAUSE {
                self.showing = None;
                self.revision += 1;
            } else {
                let left = ALERT_VISIBLE.saturating_sub(age);
                let opacity = (age.min(left).as_secs_f32() / ALERT_FADE.as_secs_f32()).min(1.0);
                if (opacity - self.alert_opacity).abs() > f32::EPSILON {
                    self.alert_opacity = opacity;
                    self.revision += 1;
                }
            }
        }
        if self.showing.is_none()
            && let Some(next) = self.alerts.pop_front()
        {
            self.showing = Some((next, now));
            self.alert_opacity = 0.0;
        }
    }

    fn row_for(&self, event: &LiveEvent) -> Option<Row> {
        let words = Words::of(self.config.language);
        let row = |style, name: &String, text| Some(Row { style, price: None, name: name.clone(), text });
        match event {
            LiveEvent::Chat { user, text, .. } => row(RowStyle::Plain, user, text.clone()),
            LiveEvent::SuperChat { user, text, price_cny, .. } if self.config.show_super_chat => Some(Row {
                style: RowStyle::Paid,
                price: Some(price(*price_cny)),
                name: user.clone(),
                text: text.clone(),
            }),
            LiveEvent::Gift { user, gift_name, count, .. } => {
                row(RowStyle::Accent, user, format!("{} {gift_name} ×{count}", words.sent))
            }
            LiveEvent::Guard { user, level, months, .. } => row(RowStyle::Accent, user, words.guard(*level, *months)),
            _ => None,
        }
    }

    fn alert_for(&self, event: &LiveEvent) -> Option<Alert> {
        let words = Words::of(self.config.language);
        let alert = |heading: &String, name: &String, detail| {
            Some(Alert { heading: heading.clone(), name: name.clone(), detail })
        };
        match event {
            LiveEvent::Gift { user, gift_name, count, .. } => {
                alert(&words.gift_heading, user, format!("{gift_name} ×{count}"))
            }
            LiveEvent::Guard { user, level, months, .. } => {
                alert(&words.guard_heading, user, words.guard(*level, *months))
            }
            LiveEvent::Follow { user, .. } if self.config.show_follow => {
                alert(&words.follow_heading, user, words.followed.clone())
            }
            _ => None,
        }
    }
}

/// Two decimals at most, and none that are zero.
fn price(cny: f64) -> String {
    format!("¥{}", (cny * 100.0).round() / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: Place = Place { is_on: true, x: 0.0, y: 0.0, width: 0.5, height: 0.5 };

    fn board() -> Board {
        let mut board = Board::default();
        board.set_layout(BoardLayout { font_size: 28.0, chat: SHOWN, alerts: SHOWN, goal: SHOWN });
        board
    }

    fn enter(user: &str) -> LiveEvent {
        LiveEvent::Enter { user: user.into(), uid: 1 }
    }

    fn gift(user: &str) -> LiveEvent {
        LiveEvent::Gift { user: user.into(), uid: 1, gift_name: "flower".into(), count: 3, price_cny: 1.0 }
    }

    #[test]
    fn old_rows_make_room_for_new_ones() {
        let mut board = board();
        for index in 0..100 {
            board.handle(&LiveEvent::Chat { user: "a".into(), uid: 1, text: index.to_string() });
        }
        assert_eq!(board.rows().count(), MAX_ROWS);
        assert_eq!(board.rows().next_back().unwrap().text, "99");
    }

    #[test]
    fn viewers_who_enter_together_share_one_line() {
        let (mut board, start) = (board(), Instant::now());
        board.handle(&enter("first"));
        board.advance(start);
        for user in ["b", "c", "latest"] {
            board.handle(&enter(user));
        }
        board.advance(start + Duration::from_secs(1));
        assert_eq!(board.rows().next_back().unwrap().name, "first");
        board.advance(start + ENTER_MERGE);
        let rows: Vec<&Row> = board.rows().collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "latest");
        assert!(rows[0].text.contains('2'));
    }

    #[test]
    fn alerts_take_turns_and_fade() {
        let (mut board, start) = (board(), Instant::now());
        board.handle(&gift("a"));
        board.handle(&gift("b"));
        board.advance(start);
        assert_eq!(board.alert().map(|(alert, opacity)| (alert.name.as_str(), opacity)), Some(("a", 0.0)));
        board.advance(start + Duration::from_secs(1));
        assert_eq!(board.alert().unwrap().1, 1.0);
        let steady = board.advance(start + Duration::from_secs(2));
        assert_eq!(board.advance(start + Duration::from_secs(3)), steady, "nothing to draw again");
        board.advance(start + ALERT_VISIBLE + ALERT_PAUSE);
        assert_eq!(board.alert().unwrap().0.name, "b");
    }

    #[test]
    fn follows_and_paid_messages_obey_their_switches() {
        let mut board = board();
        board.set_config(WidgetConfig { show_follow: false, show_super_chat: false, ..WidgetConfig::default() });
        board.handle(&LiveEvent::Follow { user: "a".into(), uid: 1 });
        board.handle(&LiveEvent::SuperChat { user: "a".into(), uid: 1, text: "hi".into(), price_cny: 30.0 });
        board.advance(Instant::now());
        assert!(board.alert().is_none());
        assert_eq!(board.rows().count(), 0);
    }

    #[test]
    fn prices_drop_needless_decimals() {
        assert_eq!(price(30.0), "¥30");
        assert_eq!(price(0.1 + 0.2), "¥0.3");
    }
}
