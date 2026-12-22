//! WBI request signing, required by some web interfaces (here: the message
//! stream connection info).

use md5::{Digest, Md5};

const MIXIN_KEY_ORDER: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];
const MIXIN_KEY_LENGTH: usize = 32;
const STRIPPED_CHARS: [char; 5] = ['!', '\'', '(', ')', '*'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WbiKeys {
    pub img_key: String,
    pub sub_key: String,
}

impl WbiKeys {
    /// The keys are the file stems of two image-looking URLs in the nav response.
    pub fn from_urls(img_url: &str, sub_url: &str) -> Option<Self> {
        Some(Self { img_key: file_stem(img_url)?, sub_key: file_stem(sub_url)? })
    }
}

fn file_stem(url: &str) -> Option<String> {
    let file_name = url.rsplit('/').next()?;
    let stem = file_name.split('.').next()?;
    (!stem.is_empty()).then(|| stem.to_owned())
}

pub fn md5_hex(input: &str) -> String {
    Md5::digest(input.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn mixin_key(keys: &WbiKeys) -> Option<String> {
    let raw: Vec<char> = keys.img_key.chars().chain(keys.sub_key.chars()).collect();
    MIXIN_KEY_ORDER
        .iter()
        .take(MIXIN_KEY_LENGTH)
        .map(|&index| raw.get(index).copied())
        .collect()
}

/// Returns the full query string (sorted parameters, `wts` and `w_rid`),
/// or `None` when the keys are too short to be real.
pub fn signed_query(params: &[(&str, &str)], keys: &WbiKeys, wts: u64) -> Option<String> {
    let mixin_key = mixin_key(keys)?;
    let wts = wts.to_string();
    let mut all: Vec<(&str, &str)> = params.to_vec();
    all.push(("wts", &wts));
    all.sort_by(|left, right| left.0.cmp(right.0));
    let query = all
        .iter()
        .map(|(key, value)| {
            let cleaned: String = value.chars().filter(|char| !STRIPPED_CHARS.contains(char)).collect();
            format!("{}={}", urlencoding::encode(key), urlencoding::encode(&cleaned))
        })
        .collect::<Vec<_>>()
        .join("&");
    let signature = md5_hex(&format!("{query}{mixin_key}"));
    Some(format!("{query}&w_rid={signature}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMG_URL: &str = "https://i0.hdslb.com/bfs/wbi/7cd084941338484aae1ad9425b84077c.png";
    const SUB_URL: &str = "https://i0.hdslb.com/bfs/wbi/4932caff0ff746eab6f01bf08b70ac45.png";

    fn documented_keys() -> WbiKeys {
        WbiKeys::from_urls(IMG_URL, SUB_URL).unwrap()
    }

    #[test]
    fn takes_keys_from_url_file_names() {
        let keys = documented_keys();
        assert_eq!(keys.img_key, "7cd084941338484aae1ad9425b84077c");
        assert_eq!(keys.sub_key, "4932caff0ff746eab6f01bf08b70ac45");
    }

    #[test]
    fn rejects_urls_without_a_file_name() {
        assert!(WbiKeys::from_urls("https://example.test/", SUB_URL).is_none());
    }

    #[test]
    fn mixin_key_matches_documented_vector() {
        assert_eq!(mixin_key(&documented_keys()).unwrap(), "ea1db124af3c7062474693fa704f4ff8");
    }

    #[test]
    fn signature_matches_documented_vector() {
        let params = [("foo", "114"), ("bar", "514"), ("zab", "1919810")];
        assert_eq!(
            signed_query(&params, &documented_keys(), 1702204169).unwrap(),
            "bar=514&foo=114&wts=1702204169&zab=1919810&w_rid=8f6f2b5b3d485fe1886cec6a0be8c5d4"
        );
    }

    #[test]
    fn encodes_space_as_percent_20_and_strips_reserved_characters() {
        let query = signed_query(&[("foo", "one (one) four!")], &documented_keys(), 1).unwrap();
        assert!(query.starts_with("foo=one%20one%20four&wts=1&w_rid="));
    }

    #[test]
    fn short_keys_cannot_sign() {
        let keys = WbiKeys { img_key: "abc".into(), sub_key: "def".into() };
        assert!(signed_query(&[], &keys, 1).is_none());
    }
}
