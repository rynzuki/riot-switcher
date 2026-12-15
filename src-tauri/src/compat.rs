//! Canary for Riot changing its session file format under us.

use crate::session::{find_value, parse_identity};

/// Returns a short reason when the session file no longer looks like what
/// Switcher knows how to swap, `None` when it looks fine or can't be judged.
///
/// Called a while after the client reported a signed-in session. Only a
/// session that should have been kept ("Stay signed in" was ticked) can be
/// judged: without it, Riot legitimately leaves no token in the file. A
/// missing file can't be judged either, the client may simply not have
/// written it yet.
pub fn check(text: Option<&str>, remembered_expected: bool) -> Option<&'static str> {
    let text = text?;
    if !remembered_expected {
        return None;
    }
    let has_section = text
        .lines()
        .any(|l| l.trim_end() == "riot-login:" && !l.starts_with(char::is_whitespace));
    if !has_section || find_value(text, "persist:").is_none() {
        return Some("The Riot session file no longer has the sign-in settings Switcher expects.");
    }
    if parse_identity(text).is_none() {
        return Some("The Riot session file no longer has a sign-in token Switcher can read.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    fn session(token: &str, login: &str) -> String {
        format!(
            "psl:\n    authorization:\n        riot-client:\n            id_token: \"{token}\"\n{login}rso-authenticator:\n    tdid:\n        persistent: false\n"
        )
    }

    fn token() -> String {
        format!(
            "eyJhbGciOiJub25lIn0.{}.sig",
            URL_SAFE_NO_PAD.encode(r#"{"sub":"abc-123"}"#)
        )
    }

    const LOGIN: &str = "riot-login:\n    persist: true\n";

    #[test]
    fn healthy_file_passes() {
        assert_eq!(check(Some(&session(&token(), LOGIN)), true), None);
    }

    #[test]
    fn cannot_judge_without_file_or_remembered_session() {
        assert_eq!(check(None, true), None);
        assert_eq!(check(Some(""), false), None);
        assert_eq!(check(Some(&session("garbage", "")), false), None);
    }

    #[test]
    fn flags_unreadable_token() {
        for bad in ["", "garbage", "eyJhbGciOiJub25lIn0.!!!.sig"] {
            assert!(check(Some(&session(bad, LOGIN)), true).is_some(), "{bad}");
        }
        let no_token = format!("psl:\n    authorization: {{}}\n{LOGIN}");
        assert!(check(Some(&no_token), true).is_some());
    }

    #[test]
    fn flags_missing_login_keys() {
        let t = token();
        assert!(check(Some(&session(&t, "")), true).is_some());
        assert!(check(Some(&session(&t, "riot-login:\n    other: 1\n")), true).is_some());
        assert!(
            check(
                Some(&session(&t, "riot-login2:\n    persist: true\n")),
                true
            )
            .is_some()
        );
        // `persist` alone, without its section, doesn't count either.
        assert!(check(Some(&session(&t, "other:\n    persist: true\n")), true).is_some());
    }
}
