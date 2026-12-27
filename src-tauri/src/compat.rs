//! Canary for Riot changing its session file format under us.

use crate::session::{parse_identity, signed_out};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Check {
    Passed,
    /// Nobody is signed in, so the file says nothing about the format.
    NotJudged,
    /// A short reason for the user.
    Failed(&'static str),
}

/// Whether the session file still looks like what Switcher knows how to swap:
/// it has to be able to read whose session it is. Called a while after the
/// client reported a signed-in session.
pub fn check(text: &str) -> Check {
    if parse_identity(text).is_some() {
        Check::Passed
    } else if signed_out(text) {
        Check::NotJudged
    } else {
        Check::Failed("The Riot session file no longer has a sign-in token Switcher can read.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    /// The client's entry with `line` where the sign-in token goes.
    fn session(line: &str) -> String {
        format!(
            "psl:\n    authorization:\n        riot-client:\n            claims: \"x\"\n            {line}\n            refresh_token: \"r\"\nrso-authenticator:\n    tdid:\n        persistent: true\n"
        )
    }

    fn token() -> String {
        format!(
            "eyJhbGciOiJub25lIn0.{}.sig",
            URL_SAFE_NO_PAD.encode(r#"{"sub":"abc-123"}"#)
        )
    }

    #[test]
    fn readable_account_passes_in_every_known_layout() {
        let current = session(&format!("id_token: \"{}\"", token()));
        assert_eq!(check(&current), Check::Passed);
        for persist in ["true", "false", "null"] {
            let old = format!("{current}riot-login:\n    persist: {persist}\n");
            assert_eq!(check(&old), Check::Passed, "{persist}");
        }
    }

    #[test]
    fn unreadable_token_fails() {
        for bad in [
            "id_token: \"garbage\"".to_string(),
            "id_token: \"eyJhbGciOiJub25lIn0.!!!.sig\"".into(),
            "id_token: null".into(),
            format!("identity_token: \"{}\"", token()),
        ] {
            assert!(matches!(check(&session(&bad)), Check::Failed(_)), "{bad}");
        }
    }

    #[test]
    fn signed_out_is_not_judged() {
        for text in [
            "",
            "{}\n",
            "psl:\n    authorization:\n        riot-client: null\n",
            "rso-authenticator:\n    tdid:\n        persistent: true\n",
        ] {
            assert_eq!(check(text), Check::NotJudged, "{text}");
        }
    }
}
