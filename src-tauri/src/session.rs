//! Reads who is signed in from the Riot Client's saved session file.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use std::path::Path;

pub const SESSION_FILE: &str = "RiotGamesPrivateSettings.yaml";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub puuid: String,
    pub riot_id: String,
    /// "Stay signed in" was ticked. Without it the session isn't kept on restart.
    pub remembered: bool,
}

/// Decodes the `id_token` JWT in the session file. Only the payload is read;
/// nothing is verified or sent anywhere.
pub fn read_identity(data_dir: &Path) -> Option<Identity> {
    let text = std::fs::read_to_string(data_dir.join(SESSION_FILE)).ok()?;
    parse_identity(&text)
}

/// The parsing half of `read_identity`, for callers that already hold the
/// file's text (recovery, the compat check).
pub fn parse_identity(text: &str) -> Option<Identity> {
    let token = find_value(text, "id_token:")?;
    let payload = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;

    let puuid = claims.get("sub")?.as_str()?.to_string();
    let acct = claims.get("acct");
    let field = |k: &str| {
        acct.and_then(|a| a.get(k))
            .and_then(|v| v.as_str())
            .unwrap_or("")
    };
    let (name, tag) = (field("game_name"), field("tag_line"));
    let riot_id = if name.is_empty() {
        puuid.chars().take(8).collect()
    } else {
        format!("{name}#{tag}")
    };
    let remembered = find_value(text, "persist:").is_none_or(|v| v == "true");
    Some(Identity {
        puuid,
        riot_id,
        remembered,
    })
}

/// First `key: value` line in the YAML, value unquoted. The file is simple
/// enough that a line scan avoids pulling in a YAML parser.
pub(crate) fn find_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| {
            l.trim_start()
                .strip_prefix(key)
                .map(|v| v.trim().trim_matches('"'))
        })
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_session(dir: &Path, claims: &str, persist: &str) {
        let token = format!("eyJhbGciOiJub25lIn0.{}.sig", URL_SAFE_NO_PAD.encode(claims));
        let yaml = format!(
            "psl:\n    authorization:\n        riot-client:\n            id_token: \"{token}\"\nriot-login:\n    persist: {persist}\nrso-authenticator:\n    tdid:\n        persistent: false\n"
        );
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(SESSION_FILE), yaml).unwrap();
    }

    #[test]
    fn reads_riot_id_and_puuid() {
        let dir =
            std::env::temp_dir().join(format!("riot-switcher-session-{}", std::process::id()));
        write_session(
            &dir,
            r#"{"sub":"abc-123","acct":{"game_name":"Player","tag_line":"EUW"}}"#,
            "true",
        );
        let id = read_identity(&dir).unwrap();
        assert_eq!(
            (id.puuid.as_str(), id.riot_id.as_str(), id.remembered),
            ("abc-123", "Player#EUW", true)
        );

        write_session(&dir, r#"{"sub":"abcdefgh-999"}"#, "false");
        let id = read_identity(&dir).unwrap();
        assert_eq!((id.riot_id.as_str(), id.remembered), ("abcdefgh", false));

        std::fs::write(dir.join(SESSION_FILE), "riot-login:\n    persist: true\n").unwrap();
        assert!(read_identity(&dir).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
