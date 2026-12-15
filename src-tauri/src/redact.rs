//! Keeps identifying details out of logs and the diagnostics report.

use std::sync::RwLock;

/// Per-install salt, so the short ids in one user's report can't be matched
/// against a puuid seen elsewhere.
static SALT: RwLock<String> = RwLock::new(String::new());

/// Sets the install salt (`Settings.install_salt`) once at startup.
pub fn set_salt(s: &str) {
    if let Ok(mut salt) = SALT.write() {
        *salt = s.to_string();
    }
}

/// Short, stable stand-in for a puuid: FNV-1a 64 over salt ‖ puuid, first 6
/// hex digits. Enough to tell accounts apart in a log, useless for lookup.
pub fn id(puuid: &str) -> String {
    let salt = SALT.read().map(|s| s.clone()).unwrap_or_default();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in salt.bytes().chain(puuid.bytes()) {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")[..6].to_string()
}

/// Removes tokens, puuids, Riot IDs, labels and user paths from `text`.
///
/// `known` holds the labels and Riot IDs to hide (from saved and removed
/// accounts); they become `<name>`. UUID-shaped tokens become their `id`,
/// `eyJ…` runs (JWTs) become `<token>`, `Basic`/`Bearer` credentials become
/// `<redacted>` and the user profile folder becomes `%USERPROFILE%`.
pub fn scrub(text: &str, known: &[&str]) -> String {
    scrub_with(text, known, std::env::var("USERPROFILE").ok().as_deref())
}

/// `scrub` with the profile folder passed in, so tests don't depend on the
/// machine. One pass over the text, so a replacement is never scanned again
/// and one rule can't cut another's match in half.
fn scrub_with(text: &str, known: &[&str], home: Option<&str>) -> String {
    // The profile folder as written in plain text, in Debug output (doubled
    // backslashes) and with forward slashes.
    let mut homes: Vec<String> = home
        .filter(|h| h.len() >= 3)
        .map(|h| vec![h.to_string(), h.replace('\\', r"\\"), h.replace('\\', "/")])
        .unwrap_or_default();
    homes.dedup();
    // Very short names would blank out ordinary words; longest first so
    // "Alt#EUW" wins over "Alt".
    let mut names: Vec<&str> = known
        .iter()
        .copied()
        .filter(|k| k.chars().count() >= 3)
        .collect();
    names.sort_by_key(|k| std::cmp::Reverse(k.len()));

    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(h) = homes.iter().find(|h| starts_with_ci(rest, h)) {
            out.push_str("%USERPROFILE%");
            i += h.len();
            continue;
        }
        if let Some(k) = names.iter().find(|k| starts_with_ci(rest, k)) {
            out.push_str("<name>");
            i += k.len();
            continue;
        }
        if i == 0 || !bytes[i - 1].is_ascii_alphanumeric() {
            if rest.starts_with("eyJ") {
                let n = run(rest, |b| b.is_ascii_alphanumeric() || b"-_.=".contains(&b));
                if n >= 10 {
                    out.push_str("<token>");
                    i += n;
                    continue;
                }
            }
            if let Some(n) = uuid_len(rest) {
                out.push_str(&id(&rest[..n]));
                i += n;
                continue;
            }
            if let Some(scheme) = ["Basic ", "Bearer "]
                .into_iter()
                .find(|s| starts_with_ci(rest, s))
            {
                let n = run(&rest[scheme.len()..], |b| {
                    b.is_ascii_alphanumeric() || b"+/=-_.".contains(&b)
                });
                // Real credentials are long; this keeps "Basic settings" readable.
                if n >= 12 {
                    out.push_str(&rest[..scheme.len()]);
                    out.push_str("<redacted>");
                    i += scheme.len() + n;
                    continue;
                }
            }
        }
        let c = rest.chars().next().unwrap_or_default();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// ASCII case-insensitive prefix test. Non-ASCII bytes must match exactly,
/// so a match always ends on a char boundary.
fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// Length of the leading run of ASCII bytes matching `ok`.
fn run(text: &str, ok: impl Fn(u8) -> bool) -> usize {
    text.bytes().take_while(|&b| ok(b)).count()
}

/// Length of a leading `8-4-4-4-12` hex token not followed by more of a word.
fn uuid_len(text: &str) -> Option<usize> {
    let b = text.as_bytes().get(..36)?;
    let shaped = b.iter().enumerate().all(|(i, c)| match i {
        8 | 13 | 18 | 23 => *c == b'-',
        _ => c.is_ascii_hexdigit(),
    });
    let ends = text
        .as_bytes()
        .get(36)
        .is_none_or(|c| !c.is_ascii_alphanumeric());
    (shaped && ends).then_some(36)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_is_short_stable_and_salted() {
        // Both halves in one test: the salt is global, so parallel tests would race.
        set_salt("");
        // FNV-1a 64 of "a" is af63dc4c8601ec8c.
        assert_eq!(id("a"), "af63dc");
        assert_eq!(id("abc-123"), id("abc-123"));
        assert_ne!(id("abc-123"), id("abc-124"));
        let unsalted = id("abc-123");
        set_salt("1234567890");
        assert_eq!(id("abc-123").len(), 6);
        assert_ne!(id("abc-123"), unsalted);

        // Puuids map to the same id the logs use. Kept in this test for the
        // same reason: it reads the global salt.
        set_salt("");
        let puuid = "0a1b2c3d-4e5f-6789-abcd-ef0123456789";
        let line = format!(r"Couldn't load the saved session: profiles\{puuid}\Data missing");
        assert_eq!(
            scrub_with(&line, &[], None),
            format!(
                r"Couldn't load the saved session: profiles\{}\Data missing",
                id(puuid)
            )
        );
        // Not a uuid: too short, or glued to more of a word.
        for keep in [
            "0a1b2c3d-4e5f-6789-abcd-ef012345678",
            &format!("{puuid}x"),
            &format!("x{puuid}"),
        ] {
            assert_eq!(scrub_with(keep, &[], None), keep);
        }
        set_salt("");
    }

    const HOME: &str = r"C:\Users\Jane Doe";

    #[test]
    fn scrubs_profile_folder_in_every_spelling() {
        let io = r#"Couldn't save the session: copy check failed: C:\Users\Jane Doe\AppData\Roaming\dev.ryn.riotswitcher\profiles\x\Data missing"#;
        assert_eq!(
            scrub_with(io, &[], Some(HOME)),
            r"Couldn't save the session: copy check failed: %USERPROFILE%\AppData\Roaming\dev.ryn.riotswitcher\profiles\x\Data missing"
        );
        let debug = r#"path: "c:\\users\\jane doe\\AppData" and C:/Users/Jane Doe/x"#;
        assert_eq!(
            scrub_with(debug, &[], Some(HOME)),
            r#"path: "%USERPROFILE%\\AppData" and %USERPROFILE%/x"#
        );
        assert_eq!(scrub_with("C:\\Users", &[], Some("")), "C:\\Users");
    }

    #[test]
    fn scrubs_known_names_longest_first() {
        let known = ["Alt", "Alt#EUW", "Élodie#FR1", "x", ""];
        assert_eq!(
            scrub_with(
                "Switched to Alt#EUW (label Alt), then élodie#fr1 and ÉLODIE#FR1, x",
                &known,
                None
            ),
            "Switched to <name> (label <name>), then élodie#fr1 and <name>, x"
        );
    }

    #[test]
    fn scrubs_tokens_and_credentials() {
        let jwt = "eyJhbGciOiJub25lIn0.eyJzdWIiOiJhYmMifQ.sig-_=";
        assert_eq!(
            scrub_with(&format!("id_token: \"{jwt}\"\n"), &[], None),
            "id_token: \"<token>\"\n"
        );
        assert_eq!(
            scrub_with("keyJabcdefghijklmn", &[], None),
            "keyJabcdefghijklmn"
        );
        assert_eq!(
            scrub_with(
                "Authorization: Basic cmlvdDpzZWNyZXQtcGFzcw==; next",
                &[],
                None
            ),
            "Authorization: Basic <redacted>; next"
        );
        assert_eq!(
            scrub_with("authorization: bearer abcdefghijklmnop", &[], None),
            "authorization: bearer <redacted>"
        );
        assert_eq!(scrub_with("Basic settings", &[], None), "Basic settings");
        assert_eq!(scrub_with("", &["Alt"], Some(HOME)), "");
    }
}
