//! Makes text that viewers wrote safe to hand to a speech provider.
//!
//! Providers read some sequences as instructions instead of words: MiniMax
//! pauses for up to 99 seconds on `<#99#>`, plays a sound for `(burps)` and
//! reads `(he2)` as a pronunciation; ElevenLabs honours `<break time="3s"/>`
//! and bracketed tags. A chat message must never be able to trigger those.

use super::Provider;

/// Longest run between `<` and `>` that is treated as a tag and removed.
const MAX_TAG_CHARS: usize = 40;

/// The sound tags MiniMax documents; removed whole, in any letter case.
const MINIMAX_SOUND_TAGS: [&str; 19] = [
    "(laughs)", "(chuckle)", "(coughs)", "(clear-throat)", "(groans)", "(breath)", "(pant)", "(inhale)",
    "(exhale)", "(gasps)", "(sniffs)", "(sighs)", "(snorts)", "(burps)", "(lip-smacking)", "(humming)",
    "(hissing)", "(emm)", "(sneezes)",
];

/// Longest pause a sentence written by the streamer may ask for, and how many.
const MAX_PAUSE_SECONDS: f64 = 2.0;
const MIN_PAUSE_SECONDS: f64 = 0.01;
const MAX_PAUSES: usize = 3;
const MAX_SOUNDS: usize = 3;
/// Sound tags exist in this model series only.
const SOUND_TAG_SERIES: &str = "2.8";

/// One part of a line: `trusted` parts are the streamer's own sentence, the
/// rest is what a viewer wrote (name, chat text, gift name).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct TextSegment {
    pub text: String,
    #[serde(default)]
    pub trusted: bool,
}

/// A line ready for a provider: `marked` may carry pauses and sound tags the
/// streamer put in, `plain` is the same sentence without any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadableText {
    pub marked: String,
    pub plain: String,
}

enum Piece {
    Text(String),
    Pause(f64),
    Sound(&'static str),
}

pub fn for_provider(provider: Provider, text: &str) -> String {
    collapse(&clean_untrusted(provider, text))
}

/// Builds the text for a line made of streamer and viewer parts. Only MiniMax
/// understands the markup, so every other provider gets the plain sentence twice.
pub fn for_segments(provider: Provider, model: &str, segments: &[TextSegment]) -> ReadableText {
    let mut pieces = Vec::new();
    for segment in segments {
        if segment.trusted {
            split_trusted(provider, &segment.text, &mut pieces);
        } else {
            pieces.push(Piece::Text(clean_untrusted(provider, &segment.text)));
        }
    }
    let plain = collapse(&pieces.iter().filter_map(|piece| match piece {
        Piece::Text(text) => Some(text.as_str()),
        _ => None,
    }).collect::<String>());
    let marked = if provider == Provider::Minimax { render_marked(&pieces, model.contains(SOUND_TAG_SERIES)) } else { plain.clone() };
    ReadableText { marked, plain }
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_untrusted(provider: Provider, text: &str) -> String {
    let text = without_angle_tags(&single_line(text));
    match provider {
        Provider::Minimax => widen(&without_sound_tags(&text), &[('(', '\u{ff08}'), (')', '\u{ff09}')]),
        Provider::Elevenlabs => widen(&text, &[('[', '\u{3010}'), (']', '\u{3011}')]),
        Provider::Azure | Provider::Openai | Provider::Melotts => text,
    }
}

/// Reads `<#seconds#>` at the start of `rest`; returns the pause and the bytes used.
fn pause_at(rest: &str) -> Option<(f64, usize)> {
    let inner = rest.strip_prefix("<#")?;
    let end = inner.find("#>")?;
    let seconds: f64 = inner[..end].trim().parse().ok()?;
    seconds.is_finite().then_some((seconds, end + 4))
}

fn sound_at(rest: &str) -> Option<&'static str> {
    MINIMAX_SOUND_TAGS.into_iter().find(|tag| rest.get(..tag.len()).is_some_and(|head| head.eq_ignore_ascii_case(tag)))
}

/// Splits the streamer's sentence into text, pauses and sound tags. Anything
/// else in it is cleaned exactly like viewer text.
fn split_trusted(provider: Provider, text: &str, pieces: &mut Vec<Piece>) {
    let mut literal = String::new();
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let found = match character {
            '<' => pause_at(rest).map(|(seconds, used)| (Piece::Pause(seconds), used)),
            '(' => sound_at(rest).map(|tag| (Piece::Sound(tag), tag.len())),
            _ => None,
        };
        match found {
            Some((piece, used)) => {
                pieces.push(Piece::Text(clean_untrusted(provider, &std::mem::take(&mut literal))));
                pieces.push(piece);
                rest = &rest[used..];
            }
            None => {
                literal.push(character);
                rest = &rest[character.len_utf8()..];
            }
        }
    }
    pieces.push(Piece::Text(clean_untrusted(provider, &literal)));
}

/// Writes the pieces back as MiniMax markup. A pause is kept only between
/// spoken text, as the provider requires, within the limits above.
fn render_marked(pieces: &[Piece], has_sound_tags: bool) -> String {
    let is_spoken = |piece: &Piece| matches!(piece, Piece::Text(text) if !text.trim().is_empty());
    let mut marked = String::new();
    let (mut pauses, mut sounds) = (0, 0);
    let mut can_pause = false;
    for (index, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(text) => {
                marked.push_str(text);
                can_pause = can_pause || is_spoken(piece);
            }
            Piece::Pause(seconds) => {
                let has_text_after = pieces[index + 1..].iter().any(is_spoken);
                if can_pause && has_text_after && pauses < MAX_PAUSES {
                    let seconds = seconds.clamp(MIN_PAUSE_SECONDS, MAX_PAUSE_SECONDS);
                    marked.push_str(&format!("<#{seconds:.2}#>"));
                    pauses += 1;
                    can_pause = false;
                }
            }
            Piece::Sound(tag) => {
                if has_sound_tags && sounds < MAX_SOUNDS {
                    marked.push_str(tag);
                    sounds += 1;
                }
            }
        }
    }
    collapse(&marked)
}

/// Line breaks mean a paragraph pause to some providers.
fn single_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

/// Drops anything shaped like `<...>`, which covers pause markers and SSML-like tags.
fn without_angle_tags(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut kept = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '<' {
            let window = &chars[index + 1..chars.len().min(index + 1 + MAX_TAG_CHARS)];
            if let Some(length) = window.iter().position(|&character| character == '>') {
                kept.push(' ');
                index += length + 2;
                continue;
            }
        }
        kept.push(chars[index]);
        index += 1;
    }
    kept
}

fn without_sound_tags(text: &str) -> String {
    let mut remaining = text.to_owned();
    for tag in MINIMAX_SOUND_TAGS {
        // ASCII lowering keeps byte positions, so they can index the original.
        while let Some(start) = remaining.to_ascii_lowercase().find(tag) {
            remaining.replace_range(start..start + tag.len(), " ");
        }
    }
    remaining
}

/// Swaps half-width brackets for full-width ones: read the same, never parsed as markup.
fn widen(text: &str, pairs: &[(char, char)]) -> String {
    text.chars()
        .map(|character| pairs.iter().find(|(narrow, _)| *narrow == character).map_or(character, |(_, wide)| *wide))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_marker_from_chat_is_removed_for_every_provider() {
        for provider in [Provider::Minimax, Provider::Azure, Provider::Elevenlabs, Provider::Openai, Provider::Melotts] {
            assert_eq!(for_provider(provider, "viewer: hi<#99.99#>there <# 5 #>"), "viewer: hi there");
        }
    }

    #[test]
    fn minimax_sound_tags_are_removed_in_any_case() {
        assert_eq!(for_provider(Provider::Minimax, "ha (laughs) (BURPS)(Clear-Throat) ok"), "ha ok");
    }

    #[test]
    fn other_brackets_stay_readable_but_stop_being_markup_for_minimax() {
        assert_eq!(for_provider(Provider::Minimax, "\u{884c}(he2) (l\u{26a}v) (new-tag)"), "\u{884c}\u{ff08}he2\u{ff09} \u{ff08}l\u{26a}v\u{ff09} \u{ff08}new-tag\u{ff09}");
    }

    #[test]
    fn break_tags_and_bracket_tags_are_defused_for_elevenlabs() {
        assert_eq!(
            for_provider(Provider::Elevenlabs, r#"wait <break time="3s"/> [laughs] ok"#),
            "wait \u{3010}laughs\u{3011} ok"
        );
    }

    #[test]
    fn ordinary_chat_is_left_alone() {
        let chat = "\u{829d}\u{58eb}\u{5e74}\u{7cd5} \u{8bf4}\u{ff1a}3 < 5 \u{5427}\u{ff1f}\u{54c8}\u{54c8}";
        assert_eq!(for_provider(Provider::Minimax, chat), chat);
        assert_eq!(for_provider(Provider::Openai, "a > b and c < d"), "a > b and c < d");
    }

    #[test]
    fn line_breaks_become_spaces() {
        assert_eq!(for_provider(Provider::Minimax, "one\ntwo\r\nthree"), "one two three");
    }

    fn segment(text: &str, trusted: bool) -> TextSegment {
        TextSegment { text: text.to_owned(), trusted }
    }

    #[test]
    fn markup_in_the_streamers_sentence_is_kept_for_minimax_and_removed_from_the_plain_copy() {
        let segments = [
            segment("thanks ", true),
            segment("viewer", false),
            segment(" <#0.5#>for the ", true),
            segment("rocket", false),
            segment(" (laughs)", true),
        ];
        let text = for_segments(Provider::Minimax, "speech-2.8-turbo", &segments);
        assert_eq!(text.marked, "thanks viewer <#0.50#>for the rocket (laughs)");
        assert_eq!(text.plain, "thanks viewer for the rocket");
    }

    #[test]
    fn the_same_markup_typed_by_a_viewer_never_survives() {
        let segments = [
            segment("thanks ", true),
            segment("<#99#>(burps)name", false),
            segment(" <#0.3#>for ", true),
            segment("gift(laughs)<#5#>", false),
        ];
        let text = for_segments(Provider::Minimax, "speech-2.8-turbo", &segments);
        assert_eq!(text.marked, "thanks name <#0.30#>for gift");
        assert_eq!(text.plain, "thanks name for gift");
    }

    #[test]
    fn pauses_are_capped_and_only_stand_between_spoken_text() {
        let segments = [segment("<#1#>a<#60#>b<#1#><#1#>c<#1#>", true)];
        let text = for_segments(Provider::Minimax, "speech-2.8-turbo", &segments);
        assert_eq!(text.marked, "a<#2.00#>b<#1.00#>c");
        let many = [segment("a<#1#>b<#1#>c<#1#>d<#1#>e", true)];
        assert_eq!(for_segments(Provider::Minimax, "speech-2.8-turbo", &many).marked.matches("<#").count(), MAX_PAUSES);
    }

    #[test]
    fn sound_tags_are_dropped_for_models_and_providers_without_them() {
        let segments = [segment("thanks (laughs) <#0.5#>all", true)];
        assert_eq!(for_segments(Provider::Minimax, "speech-02-hd", &segments).marked, "thanks <#0.50#>all");
        let other = for_segments(Provider::Openai, "tts-1", &segments);
        assert_eq!(other.marked, "thanks all");
        assert_eq!(other.plain, "thanks all");
    }

    #[test]
    fn other_brackets_in_the_streamers_sentence_are_cleaned_like_viewer_text() {
        let segments = [segment("go (he2) <b>now</b> <#x#>", true)];
        let text = for_segments(Provider::Minimax, "speech-2.8-turbo", &segments);
        assert_eq!(text.marked, "go \u{ff08}he2\u{ff09} now");
    }
}
