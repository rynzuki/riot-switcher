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
    /// The client keeps this sign-in for its next start ("Stay signed in").
    /// Only false when the file clearly says no (see `remembered`).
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
    Some(Identity {
        puuid,
        riot_id,
        remembered: remembered(text),
    })
}

/// Current clients keep a sign-in as a refresh token. Older ones wrote
/// `persist: true` or `false`, which can still be in the file next to a newer
/// token. Neither one means we can't tell, and that must not stop anyone from
/// adding an account.
fn remembered(text: &str) -> bool {
    find_value(text, "refresh_token:").is_some() || find_value(text, "persist:") != Some("false")
}

/// The client threw its sign-in away: no token anywhere, and its entry is
/// missing or holds nothing. An entry with content Switcher can't read isn't a
/// sign-out, it means Riot changed the format (see `compat`).
pub fn signed_out(text: &str) -> bool {
    find_value(text, "id_token:").is_none() && !entry_has_content(text)
}

/// Whether anything under `riot-client:` could be a sign-in. Counters, flags
/// and the list of scopes can stay behind after one is gone.
fn entry_has_content(text: &str) -> bool {
    const ENTRY: &str = "riot-client:";
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(entry) = lines.find(|l| l.trim_start().starts_with(ENTRY)) else {
        // Named in a way this scan doesn't follow, such as JSON: a new layout,
        // not a sign-out.
        return text.contains("riot-client") || text.contains("id_token");
    };
    if value(&entry.trim_start()[ENTRY.len()..]).is_some() {
        return true;
    }
    lines
        .take_while(|l| indent(l) > indent(entry))
        .any(|l| match l.split_once(':') {
            Some((_, v)) => value(v)
                .is_some_and(|v| !matches!(v, "true" | "false") && v.parse::<f64>().is_err()),
            None => !l.trim_start().starts_with('-'),
        })
}

/// First `key: value` line in the YAML, value unquoted. The file is simple
/// enough that a line scan avoids pulling in a YAML parser.
pub(crate) fn find_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.trim_start().strip_prefix(key))
        .and_then(value)
}

/// The value after a key, unquoted; `None` for YAML's ways of saying nothing.
fn value(raw: &str) -> Option<&str> {
    let v = raw.trim().trim_matches('"');
    (!matches!(v, "" | "null" | "~" | "{}" | "[]")).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(claims: &str) -> String {
        format!("eyJhbGciOiJub25lIn0.{}.sig", URL_SAFE_NO_PAD.encode(claims))
    }

    /// A session file as current clients write it, with `extra` lines in the entry.
    fn session(claims: &str, extra: &str) -> String {
        format!(
            "psl:\n    authorization:\n        riot-client:\n            claims: \"{{}}\"\n            id_token: \"{}\"\n{extra}            refresh_token_write_count: 3\n            refresh_tokens_session_id: \"s\"\n            scopes:\n            - openid\nrso-authenticator:\n    tdid:\n        persistent: true\n",
            token(claims)
        )
    }

    const REFRESH: &str = "            refresh_token: \"r\"\n";

    fn write_session(dir: &Path, text: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(SESSION_FILE), text).unwrap();
    }

    #[test]
    fn reads_riot_id_and_puuid() {
        let dir =
            std::env::temp_dir().join(format!("riot-switcher-session-{}", std::process::id()));
        let claims = r#"{"sub":"abc-123","acct":{"game_name":"Player","tag_line":"EUW"}}"#;
        write_session(&dir, &session(claims, REFRESH));
        let id = read_identity(&dir).unwrap();
        assert_eq!(
            (id.puuid.as_str(), id.riot_id.as_str(), id.remembered),
            ("abc-123", "Player#EUW", true)
        );

        write_session(&dir, &session(r#"{"sub":"abcdefgh-999"}"#, REFRESH));
        assert_eq!(read_identity(&dir).unwrap().riot_id, "abcdefgh");

        write_session(&dir, "riot-login:\n    persist: true\n");
        assert!(read_identity(&dir).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn remembered_unless_the_file_clearly_says_no() {
        let old = |persist: &str| format!("riot-login:\n    persist: {persist}\n");
        let with = |refresh: &str, tail: &str| session(r#"{"sub":"a"}"#, refresh) + tail;
        for (text, expected) in [
            (with(REFRESH, ""), true),
            // Left over from an older client next to a newer sign-in.
            (with(REFRESH, &old("null")), true),
            (with(REFRESH, &old("false")), true),
            // Older clients, before refresh tokens.
            (with("", &old("true")), true),
            (with("", &old("false")), false),
            (
                with("            refresh_token: null\n", &old("false")),
                false,
            ),
            // Can't tell.
            (with("", ""), true),
            (with("", &old("null")), true),
        ] {
            assert_eq!(
                parse_identity(&text).unwrap().remembered,
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn signed_out_only_when_nothing_is_left() {
        let entry = |body: &str| {
            format!(
                "psl:\n    authorization:\n        riot-client:{body}\nrso-authenticator:\n    tdid:\n        name: tdid\n"
            )
        };
        for text in [
            String::new(),
            "{}\n".into(),
            "rso-authenticator:\n    tdid:\n        name: tdid\n".into(),
            entry(""),
            entry(" null"),
            entry(" ~"),
            entry(" {}"),
            entry("\n            id_token: null\n            refresh_token: \"\""),
            entry(
                "\n            is_dpop_bound: false\n            refresh_token_write_count: 3\n            scopes:\n            - openid",
            ),
        ] {
            assert!(signed_out(&text), "{text}");
        }
        for text in [
            session(r#"{"sub":"a"}"#, REFRESH),
            entry("\n            id_token: \"garbage\""),
            entry("\n            identity: \"renamed\""),
            entry("\n            id_token: null\n            claims: \"x\""),
            entry(" {id_token: x}"),
            entry("\n            id_token:\n                eyJ"),
            // Layouts Switcher has never seen.
            "psl:\n    authorization: {riot-client: {id_token: x}}\n".into(),
            "\"psl\":\n    \"authorization\":\n        \"riot-client\":\n            \"id_token\": \"x\"\n".into(),
            r#"{"psl":{"authorization":{"riot-client":{"id_token":"x"}}}}"#.into(),
        ] {
            assert!(!signed_out(&text), "{text}");
        }
        // Windows line endings read the same.
        assert!(signed_out(&entry(" null").replace('\n', "\r\n")));
        assert!(!signed_out(&session("{}", "").replace('\n', "\r\n")));
    }
}
