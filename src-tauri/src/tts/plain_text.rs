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

pub fn for_provider(provider: Provider, text: &str) -> String {
    let text = without_angle_tags(&single_line(text));
    let text = match provider {
        Provider::Minimax => widen(&without_sound_tags(&text), &[('(', '\u{ff08}'), (')', '\u{ff09}')]),
        Provider::Elevenlabs => widen(&text, &[('[', '\u{3010}'), (']', '\u{3011}')]),
        Provider::Azure | Provider::Openai => text,
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ")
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
        for provider in [Provider::Minimax, Provider::Azure, Provider::Elevenlabs, Provider::Openai] {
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
}
