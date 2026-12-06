//! Read another password manager's export. Today: Google Password Manager and Chrome
//! (`name,url,username,password,note`, the "note" column is newer and optional).
//!
//! Imported passwords cannot be rebuilt, so each entry keeps its old password (encrypted in the
//! vault body) until the user switches the site to the Talus password (`Change::SwitchToRebuilt`).

use serde::Serialize;
use zeroize::Zeroizing;

use crate::{Error, Result};

/// The largest export we read (Google's exports are a few hundred KB for thousands of logins).
pub const MAX_BYTES: usize = 20 * 1024 * 1024;

/// One login from an export. `Debug` never prints the password.
#[derive(Clone)]
pub struct ImportRow {
    pub title: String,
    pub site: String,
    pub url: String,
    pub login: String,
    pub note: String,
    pub password: Zeroizing<String>,
}

impl std::fmt::Debug for ImportRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportRow")
            .field("title", &self.title)
            .field("site", &self.site)
            .field("login", &self.login)
            .finish_non_exhaustive()
    }
}

/// What the import dialog shows before anything is written. No passwords.
#[derive(Clone, Debug, Serialize)]
pub struct Preview {
    pub rows: Vec<PreviewRow>,
    /// Rows with no password, which are left out.
    pub without_password: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct PreviewRow {
    pub title: String,
    pub site: String,
    pub login: String,
}

/// "https://www.github.com/login" → "github.com"; "android://hash@com.example.app/" → "com.example.app".
pub fn site_of(url: &str) -> String {
    let u = url.trim();
    let rest = u.split_once("://").map_or(u, |(_, r)| r);
    let rest = rest.rsplit_once('@').map_or(rest, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host
        .rsplit_once(':')
        .filter(|(_, p)| p.bytes().all(|b| b.is_ascii_digit()))
        .map_or(host, |(h, _)| h);
    host.trim_start_matches("www.").to_lowercase()
}

/// Parse a Google Password Manager / Chrome CSV export.
pub fn parse_google_csv(text: &str) -> Result<(Vec<ImportRow>, usize)> {
    if text.len() > MAX_BYTES {
        return Err(Error::Invalid(
            "that file is larger than 20 MB; is it a password export?".into(),
        ));
    }
    let text = text.trim_start_matches('\u{feff}');
    let mut rd = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = rd
        .headers()
        .map_err(|e| Error::Invalid(format!("not a CSV file: {e}")))?
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    let col = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str()));
    let (Some(url_i), Some(user_i), Some(pw_i)) = (
        col(&["url", "origin_url"]),
        col(&["username", "username_value"]),
        col(&["password", "password_value"]),
    ) else {
        return Err(Error::Invalid("this does not look like a Google Passwords export: it needs url, username and password columns".into()));
    };
    let name_i = col(&["name"]);
    let note_i = col(&["note", "notes"]);
    let (mut rows, mut without_password) = (Vec::new(), 0);
    for rec in rd.records() {
        let rec = rec.map_err(|e| {
            Error::Invalid(format!(
                "the CSV is damaged near line {}: {e}",
                e.position().map_or(0, |p| p.line())
            ))
        })?;
        let get = |i: Option<usize>| {
            i.and_then(|i| rec.get(i))
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let password = Zeroizing::new(rec.get(pw_i).unwrap_or_default().to_string());
        let url = get(Some(url_i));
        let name = get(name_i);
        let site = Some(site_of(&url))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| name.to_lowercase());
        if password.is_empty() || site.is_empty() {
            without_password += 1;
            continue;
        }
        rows.push(ImportRow {
            title: if name.is_empty() { site.clone() } else { name },
            site,
            url,
            login: get(Some(user_i)),
            note: get(note_i),
            password,
        });
    }
    Ok((rows, without_password))
}

pub fn preview(rows: &[ImportRow], without_password: usize) -> Preview {
    Preview {
        rows: rows
            .iter()
            .map(|r| PreviewRow {
                title: r.title.clone(),
                site: r.site.clone(),
                login: r.login.clone(),
            })
            .collect(),
        without_password,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change::{Change, EntryPatch, Outcome, apply};
    use crate::entries;
    use crate::model::Actor;

    const GOOGLE: &str = "\u{feff}name,url,username,password,note\n\
github.com,https://github.com/login,mara-quill,Old-Pass-1!,\n\
Nordbank,https://www.nordbank.example:443/login?x=1,40182277,\"p,ass\"\"word\",\"PIN in safe,\nsecond line\"\n\
Example App,android://AbCd==@com.example.app/,mara@example.org,app-pass,\n\
no password,https://empty.example/,someone,,\n";

    #[test]
    fn sites_from_urls() {
        assert_eq!(site_of("https://www.GitHub.com/login"), "github.com");
        assert_eq!(
            site_of("https://nordbank.example:443/x?y"),
            "nordbank.example"
        );
        assert_eq!(
            site_of("android://AbCd==@com.example.app/"),
            "com.example.app"
        );
        assert_eq!(site_of("http://192.168.1.1"), "192.168.1.1");
        assert_eq!(site_of(""), "");
    }

    #[test]
    fn parses_google_export_with_quotes_newlines_and_bom() {
        let (rows, without) = parse_google_csv(GOOGLE).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(without, 1);
        assert_eq!(rows[1].site, "nordbank.example");
        assert_eq!(rows[1].password.as_str(), "p,ass\"word");
        assert_eq!(rows[1].note, "PIN in safe,\nsecond line");
        assert_eq!(rows[2].site, "com.example.app");
        // The old format without a note column works too.
        let (old, _) =
            parse_google_csv("name,url,username,password\nx,https://x.example,u,p\n").unwrap();
        assert_eq!(old[0].note, "");
        assert!(
            !format!("{:?}", rows[0]).contains("Old-Pass"),
            "Debug hides the password"
        );
    }

    #[test]
    fn refuses_other_files() {
        assert!(parse_google_csv("a,b,c\n1,2,3\n").is_err());
        assert!(parse_google_csv("").is_err());
    }

    #[test]
    fn import_keeps_old_passwords_until_switch() {
        let (_d, v, _s) = crate::vault::test_vault();
        apply(
            &v,
            &Actor::User,
            None,
            Change::AddEntry(EntryPatch {
                site: Some("github.com".into()),
                login: Some("Mara-Quill".into()),
                ..Default::default()
            }),
        )
        .unwrap();
        let (rows, _) = parse_google_csv(GOOGLE).unwrap();
        let Outcome::Imported {
            added,
            duplicates,
            skipped,
        } = apply(&v, &Actor::User, None, Change::Import(rows)).unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (added, duplicates, skipped),
            (2, 1, 0),
            "github.com + mara-quill was already there"
        );

        let nb = entries::list(&v, "nordbank", None, None).remove(0);
        assert!(nb.imported);
        assert_eq!(
            entries::password(&v, &nb.id).unwrap().as_str(),
            "p,ass\"word"
        );
        let rebuilt = entries::rebuilt(&v, &nb.id).unwrap();
        assert_ne!(rebuilt.as_str(), "p,ass\"word");
        let app = entries::list(&v, "example app", None, None).remove(0);
        assert_eq!(
            app.email, "mara@example.org",
            "an email login fills the email"
        );
        assert!(app.tags.contains(&"imported".to_string()));

        // The UI view never carries the old password.
        let shown =
            serde_json::to_string(&entries::get(&v, &nb.id).unwrap().for_display()).unwrap();
        assert!(!shown.contains("ass\\\"word") && shown.contains("\"imported\":true"));
        // Nor does the audit log.
        assert!(
            !v.read(|b| serde_json::to_string(&b.audit).unwrap())
                .contains("ass")
        );

        apply(
            &v,
            &Actor::User,
            None,
            Change::SwitchToRebuilt { id: nb.id.clone() },
        )
        .unwrap();
        assert_eq!(entries::password(&v, &nb.id).unwrap(), rebuilt);
        assert!(!entries::list(&v, "nordbank", None, None)[0].imported);
        assert!(
            apply(
                &v,
                &Actor::User,
                None,
                Change::SwitchToRebuilt { id: nb.id }
            )
            .is_err(),
            "only once"
        );

        // Rotating also drops an imported password.
        apply(
            &v,
            &Actor::User,
            None,
            Change::RotatePassword { id: app.id.clone() },
        )
        .unwrap();
        assert!(!entries::get(&v, &app.id).unwrap().legacy.is_some());
    }

    #[test]
    fn agents_cannot_import() {
        let (_d, v, _s) = crate::vault::test_vault();
        let agent = Actor::Agent {
            token_id: "t".into(),
            name: "a".into(),
        };
        let (rows, _) = parse_google_csv(GOOGLE).unwrap();
        assert!(
            apply(
                &v,
                &agent,
                Some(&crate::model::Scope::default()),
                Change::Import(rows)
            )
            .is_err()
        );
    }

    #[test]
    fn bad_rows_are_skipped_not_fatal() {
        let (_d, v, _s) = crate::vault::test_vault();
        let (rows, _) = parse_google_csv("name,url,username,password\nok,https://ok.example,u,p\nbad,https://bad.example,\"a\u{7}b\",p\n").unwrap();
        let Outcome::Imported { added, skipped, .. } =
            apply(&v, &Actor::User, None, Change::Import(rows)).unwrap()
        else {
            panic!()
        };
        assert_eq!((added, skipped), (1, 1));
    }
}
