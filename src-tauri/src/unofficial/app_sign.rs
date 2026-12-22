//! Parameter signing used by Bilibili's own client applications. Starting a
//! stream is only accepted from the official desktop streaming client, so the
//! request identifies as that client and is signed with its published key.

use super::api::form_encode;
use super::wbi::md5_hex;

pub const STREAMING_CLIENT_APP_KEY: &str = "aae92bc66f3edfab";
pub const STREAMING_CLIENT_APP_SECRET: &str = "af125a0d5279fd576c1b4418a3e8276d";

/// Returns the encoded parameters, sorted by key, with `appkey` and `sign` added.
pub fn signed_form(params: &[(&str, &str)], app_key: &str, app_secret: &str) -> String {
    let mut all: Vec<(&str, &str)> = params.to_vec();
    all.push(("appkey", app_key));
    all.sort_by(|left, right| left.0.cmp(right.0));
    let query = form_encode(&all);
    let signature = md5_hex(&format!("{query}{app_secret}"));
    format!("{query}&sign={signature}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_documented_vector() {
        let params = [
            ("id", "114514"),
            ("str", "1919810"),
            ("test", "\u{3044}\u{3044}\u{3088}\u{ff0c}\u{3053}\u{3044}\u{3088}"),
        ];
        let signed = signed_form(&params, "1d8b6e7d45233436", "560c52ccd288fed045859ed18bffd973");
        assert_eq!(
            signed,
            "appkey=1d8b6e7d45233436&id=114514&str=1919810&test=%E3%81%84%E3%81%84%E3%82%88%EF%BC%8C%E3%81%93%E3%81%84%E3%82%88&sign=01479cf20504d865519ac50f33ba3a7d"
        );
    }

    #[test]
    fn matches_documented_streaming_client_request() {
        let params = [("system_version", "2"), ("ts", "1752971145")];
        let signed = signed_form(&params, STREAMING_CLIENT_APP_KEY, STREAMING_CLIENT_APP_SECRET);
        assert!(signed.ends_with("&sign=49d289e3ad34c509cc66fbee1c0affec"));
    }
}
