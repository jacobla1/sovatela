//! Sovatela makes a pictures-only IONOS token itself: the IONOS counterpart
//! of `iam.rs`, decided 2026-12-07.
//!
//! IONOS has no Scaleway-style application with its own keys. A token always
//! belongs to a user and carries all of that user's rights, and the token
//! IONOS's steps produce is the contract owner's, which can manage everything
//! in the account. IONOS's own advice for the AI Model Hub is a separate user
//! in a group that may only use it. With the person's consent, Sovatela:
//!
//! 1. checks that the pasted token may manage users (`GET /um/groups`);
//! 2. asks, in a native dialog, before making anything;
//! 3. makes a group whose only right is "Access and manage AI Model Hub", a
//!    user with the email address the person typed and a password nobody
//!    sees, and puts the user in the group;
//! 4. has IONOS issue a token for that user, valid a year (the Auth API
//!    issues a user's token only for that user's email and password: that is
//!    what the password is for, and then it is forgotten);
//! 5. waits until the new token reaches the AI Model Hub, then has the caller
//!    store it;
//! 6. asks, in a second dialog, before deleting the pasted token, and proves
//!    the deletion by the pasted token no longer being accepted.
//!
//! A failure in 3 to 5 deletes what was made, newest first. What can't be
//! deleted is returned by kind and id.
//!
//! IONOS's user-management calls answer 202 and finish in the background, so
//! each is followed to its request status before the next step. Where the
//! contract requires two-factor sign-in for every user, step 4 cannot work,
//! and the failure says so.
//!
//! Not yet run against a real IONOS account (2026-12-07): written from IONOS's
//! API reference. The tests run the whole sequence against a local fake.

use crate::iam::{is_uuid, utc_parts, utc_stamp, Timing};
use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::future::Future;
use zeroize::Zeroizing;

pub const CLOUD_BASE: &str = "https://api.ionos.com/cloudapi/v6";
pub const AUTH_BASE: &str = "https://api.ionos.com/auth/v1";
pub const MODELS_BASE: &str = "https://openai.inference.de-txl.ionos.com/v1";
/// The longest lifetime IONOS issues: a year.
pub const TOKEN_TTL_SECS: u64 = 31_536_000;
pub const TOKEN_MANAGER: &str = "https://dcd.ionos.com/latest/?mc=token-manager";
const CONSOLE: &str = "https://dcd.ionos.com/";
/// The most of an IONOS error message carried into ours.
const MESSAGE_CHARS: usize = 200;

/// What one run makes is named for the machine and the time, in UTC, so a
/// second run doesn't collide with the first. The iPhone's
/// `IonosIAM.Names` matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub group: String,
    /// The day the token made stops working, for the question.
    pub expires_on: String,
}

impl Names {
    pub fn new(device: &str, unix_secs: u64) -> Names {
        let (date, _, _) = utc_parts(unix_secs + TOKEN_TTL_SECS);
        Names {
            group: format!("Sovatela pictures {device} {} UTC", utc_stamp(unix_secs)),
            expires_on: date,
        }
    }

    pub fn now() -> Names {
        let device = match std::env::consts::OS {
            "macos" => "Mac",
            "windows" => "Windows",
            _ => "Linux",
        };
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Names::new(device, secs)
    }
}

/// An address IONOS could take as a user's: one `@`, a dot in the domain,
/// no spaces, at most 254 characters.
pub fn is_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    s.len() <= 254
        && !local.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The key id in a token's header (`kid`), which is how IONOS names a token
/// for deletion. Only letters, digits and hyphens, since it goes into a URL.
pub fn token_id(token: &str) -> Option<String> {
    let header = token.split('.').next()?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(header.trim_end_matches('='))
        .ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let kid = value.get("kid")?.as_str()?;
    (!kid.is_empty()
        && kid.len() <= 64
        && kid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    .then(|| kid.to_string())
}

/// A password for the user Sovatela makes. It is used once, to have IONOS
/// issue the user's token, and then forgotten: nobody signs in as this user.
/// 32 characters with every class a password policy might ask for.
pub fn new_password() -> Result<Zeroizing<String>, String> {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut bytes = Zeroizing::new([0u8; 28]);
    getrandom::fill(&mut bytes[..])
        .map_err(|e| format!("The system's random generator failed: {e}"))?;
    let mut out = Zeroizing::new(String::with_capacity(32));
    out.push_str("Sv7!");
    for b in bytes.iter() {
        out.push(ALPHABET[*b as usize % ALPHABET.len()] as char);
    }
    Ok(out)
}

/// Why IONOS didn't do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// 401: not a token IONOS accepts.
    NotAToken,
    /// 403: the token may not do this.
    NotAllowed,
    /// 404: nothing with that id.
    NotFound,
    Unreachable(String),
    Unexpected(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NotAToken => f.write_str("IONOS didn't accept that token."),
            Refusal::NotAllowed => f.write_str(
                "IONOS didn't let this token manage users. Only a token of the account's \
                 owner, or of an administrator, can. If pictures already work with it, it may \
                 already be a token for the AI Model Hub only: save it as it is.",
            ),
            Refusal::NotFound => f.write_str("IONOS has no such thing."),
            Refusal::Unreachable(e) => write!(f, "Couldn't reach IONOS ({e})."),
            Refusal::Unexpected(e) => f.write_str(e),
        }
    }
}

/// IONOS's own words from an error body (`messages[0].message`), never the
/// body itself: an answer to a token request holds a token.
fn said(value: &Value) -> String {
    value
        .get("messages")
        .and_then(|m| m.get(0))
        .and_then(|m| m.get("message"))
        .or_else(|| value.get("message"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(MESSAGE_CHARS)
        .collect()
}

fn refusal(status: u16, value: &Value) -> Refusal {
    match status {
        401 => Refusal::NotAToken,
        403 => Refusal::NotAllowed,
        404 => Refusal::NotFound,
        code => {
            let said = said(value);
            Refusal::Unexpected(if said.is_empty() {
                format!("IONOS answered {code}.")
            } else {
                format!("IONOS answered {code}: {said}")
            })
        }
    }
}

/// What this setup made in the account, in the order it was made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Made {
    pub group: Option<String>,
    pub user: Option<String>,
}

/// Something made that couldn't be deleted again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leftover {
    pub kind: String,
    pub id: String,
    pub console: String,
}

pub struct Ionos<'a> {
    pub client: &'a reqwest::Client,
    pub cloud_base: &'a str,
    pub auth_base: &'a str,
    pub token: &'a str,
    /// How long to follow one user-management request to its end.
    pub request_wait: Timing,
}

impl Ionos<'_> {
    async fn send(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<(u16, Option<String>, Value), Refusal> {
        let resp = req
            .send()
            .await
            .map_err(|e| Refusal::Unreachable(e.without_url().to_string()))?;
        let status = resp.status().as_u16();
        let location = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let value: Value = resp.json().await.unwrap_or(Value::Null);
        Ok((status, location, value))
    }

    /// One Cloud API call with the pasted token. A 202 is followed to its
    /// request status, and only at IONOS's own address: the token goes
    /// nowhere a response names.
    async fn cloud(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, Refusal> {
        let base = self.cloud_base.trim_end_matches('/');
        let mut req = self
            .client
            .request(method, format!("{base}{path}"))
            .bearer_auth(self.token);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let (status, location, value) = self.send(req).await?;
        if !(200..300).contains(&status) {
            return Err(refusal(status, &value));
        }
        if status == 202 {
            if let Some(loc) = location.filter(|l| l.starts_with(&format!("{base}/"))) {
                self.finish(&loc).await?;
            }
        }
        Ok(value)
    }

    /// Waits for a request to be DONE. FAILED is a refusal with IONOS's
    /// message; still running after the wait is let through, since the next
    /// step's own answer will say whether it mattered.
    async fn finish(&self, status_url: &str) -> Result<(), Refusal> {
        for attempt in 0..self.request_wait.attempts {
            if attempt > 0 {
                tokio::time::sleep(self.request_wait.interval).await;
            }
            let req = self.client.get(status_url).bearer_auth(self.token);
            let Ok((200, _, value)) = self.send(req).await else {
                continue;
            };
            match value
                .pointer("/metadata/status")
                .and_then(Value::as_str)
                .unwrap_or("")
            {
                "DONE" => return Ok(()),
                "FAILED" => {
                    let message: String = value
                        .pointer("/metadata/message")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .chars()
                        .take(MESSAGE_CHARS)
                        .collect();
                    return Err(Refusal::Unexpected(if message.is_empty() {
                        "IONOS couldn't finish the change.".into()
                    } else {
                        format!("IONOS couldn't finish the change: {message}")
                    }));
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn id(value: &Value) -> Result<String, Refusal> {
        value
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| is_uuid(id))
            .map(str::to_string)
            .ok_or_else(|| Refusal::Unexpected("IONOS's answer had no usable id.".into()))
    }

    /// Whether the pasted token may manage users.
    pub async fn check(&self) -> Result<(), Refusal> {
        self.cloud(reqwest::Method::GET, "/um/groups?depth=0", None)
            .await
            .map(|_| ())
    }

    /// Makes the group and the user and joins them, recording each in `made`
    /// as soon as it exists, so a failure part-way can be undone.
    pub async fn make(
        &self,
        names: &Names,
        email: &str,
        password: &str,
        made: &mut Made,
    ) -> Result<(), Refusal> {
        let group = self
            .cloud(
                reqwest::Method::POST,
                "/um/groups",
                Some(json!({"properties": {
                    "name": names.group,
                    "accessAndManageAiModelHub": true,
                }})),
            )
            .await?;
        let group = Self::id(&group)?;
        made.group = Some(group.clone());
        let user = self
            .cloud(
                reqwest::Method::POST,
                "/um/users",
                Some(json!({"properties": {
                    "firstname": "Sovatela",
                    "lastname": "pictures",
                    "email": email,
                    "password": password,
                    "administrator": false,
                    "forceSecAuth": false,
                    "active": true,
                }})),
            )
            .await?;
        let user = Self::id(&user)?;
        made.user = Some(user.clone());
        self.cloud(
            reqwest::Method::POST,
            &format!("/um/groups/{group}/users"),
            Some(json!({"id": user})),
        )
        .await?;
        Ok(())
    }

    /// Has IONOS issue a token for the user Sovatela made, signing in as it.
    pub async fn issue(&self, email: &str, password: &str) -> Result<Zeroizing<String>, Refusal> {
        let req = self
            .client
            .get(format!(
                "{}/tokens/generate?ttl={TOKEN_TTL_SECS}",
                self.auth_base.trim_end_matches('/')
            ))
            .basic_auth(email, Some(password));
        let (status, _, value) = self.send(req).await?;
        if !(200..300).contains(&status) {
            return Err(refusal(status, &value));
        }
        value
            .get("token")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .map(|t| Zeroizing::new(t.to_string()))
            .ok_or_else(|| Refusal::Unexpected("IONOS's answer had no token.".into()))
    }

    /// Deletes what `made` lists, newest first. Something already gone counts
    /// as deleted. Returns what is still there.
    pub async fn undo(&self, made: &Made) -> Vec<Leftover> {
        let mut steps = Vec::new();
        if let Some(u) = &made.user {
            steps.push(("user", u.clone(), "users"));
        }
        if let Some(g) = &made.group {
            steps.push(("group", g.clone(), "groups"));
        }
        let mut left = Vec::new();
        for (kind, id, path) in steps {
            match self
                .cloud(reqwest::Method::DELETE, &format!("/um/{path}/{id}"), None)
                .await
            {
                Ok(_) | Err(Refusal::NotFound) => {}
                Err(_) => left.push(Leftover {
                    kind: kind.to_string(),
                    id,
                    console: CONSOLE.to_string(),
                }),
            }
        }
        left
    }

    pub async fn delete_token(&self, token_id: &str) -> Result<(), Refusal> {
        let req = self
            .client
            .delete(format!(
                "{}/tokens/{token_id}",
                self.auth_base.trim_end_matches('/')
            ))
            .bearer_auth(self.token);
        let (status, _, value) = self.send(req).await?;
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(refusal(status, &value))
        }
    }

    /// Whether the pasted token has stopped working: IONOS refusing it for
    /// the list of the user's own tokens means it is gone.
    async fn revoked(&self) -> Option<bool> {
        let req = self
            .client
            .get(format!("{}/tokens", self.auth_base.trim_end_matches('/')))
            .bearer_auth(self.token);
        match self.send(req).await {
            Ok((401, _, _)) => Some(true),
            Ok((200..=299, _, _)) => Some(false),
            _ => None,
        }
    }
}

/// Whether `token` reaches the AI Model Hub: the list of models, which bills
/// nothing.
pub async fn hub_accepts(client: &reqwest::Client, models_base: &str, token: &str) -> bool {
    client
        .get(format!("{}/models", models_base.trim_end_matches('/')))
        .bearer_auth(token)
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

/// A native dialog's text. The caller shows it and returns the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    pub title: String,
    pub message: String,
    pub confirm: String,
}

pub fn make_dialog(names: &Names, email: &str) -> Dialog {
    Dialog {
        title: "Make a token for pictures only?".into(),
        message: format!(
            "Sovatela will make these in your IONOS account:\n\n\
             • a group named \u{201c}{}\u{201d}, allowed only to use the AI Model Hub\n\
             • a user \u{201c}{email}\u{201d} in that group, with a long random password that \
             Sovatela uses once and does not keep\n\
             • a token for that user\n\n\
             Nothing else in the account is changed. If a step fails, Sovatela deletes what it made.\n\n\
             The token works until {}. After that, generate a token as you did the first time, \
             paste it, and run this again.\n\n\
             Afterwards it will ask before deleting the token you pasted.",
            names.group, names.expires_on
        ),
        confirm: "Make the token".into(),
    }
}

pub fn delete_dialog() -> Dialog {
    Dialog {
        title: "Delete the token you pasted?".into(),
        message: "Sovatela now uses the new token and doesn't keep the one you pasted. Deleting \
                  it also stops everything else that uses it, such as a script or another \
                  device. This can't be undone."
            .into(),
        confirm: "Delete this token".into(),
    }
}

/// What became of the pasted token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OldToken {
    /// Deleted, and IONOS no longer accepts it.
    Deleted,
    /// The person chose to keep it. Sovatela doesn't store it either way.
    Kept,
    /// IONOS refused the deletion (it does for tokens of accounts with
    /// two-factor sign-in, which only its Token Manager may delete).
    NotDeleted { message: String },
    /// Deleted, but it still works.
    StillWorks,
    /// Deleted, but whether it stopped working couldn't be checked.
    Unproven,
    /// The token didn't carry the id IONOS deletes it by.
    NoId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    Cancelled,
    Failed {
        message: String,
        leftovers: Vec<Leftover>,
    },
    Made {
        old_token: OldToken,
        expires_on: String,
    },
}

pub struct Setup<'a> {
    pub client: &'a reqwest::Client,
    pub cloud_base: &'a str,
    pub auth_base: &'a str,
    pub models_base: &'a str,
    /// How long to follow one user-management request.
    pub request_wait: Timing,
    /// How long to wait for the new user's token, then for it to reach the
    /// AI Model Hub.
    pub access_wait: Timing,
    /// How long to wait for a deletion to take effect.
    pub revoke_wait: Timing,
    pub names: Names,
}

/// The whole setup. `confirm` shows a native dialog; `store` saves the new
/// token and is called only after it has reached the AI Model Hub.
pub async fn run<C, F, S>(
    setup: &Setup<'_>,
    token: &str,
    email: &str,
    password: &str,
    mut confirm: C,
    store: S,
) -> Outcome
where
    C: FnMut(Dialog) -> F,
    F: Future<Output = bool>,
    S: FnOnce(&str) -> Result<(), String>,
{
    let failed = |message: String, leftovers: Vec<Leftover>| Outcome::Failed { message, leftovers };
    if !is_email(email) {
        return failed(
            "That isn't an email address. IONOS needs one for the new user that no other IONOS \
             user has: an address of yours with +sovatela before the @ usually works."
                .into(),
            vec![],
        );
    }
    let ionos = Ionos {
        client: setup.client,
        cloud_base: setup.cloud_base,
        auth_base: setup.auth_base,
        token,
        request_wait: setup.request_wait,
    };
    if let Err(e) = ionos.check().await {
        return failed(e.to_string(), vec![]);
    }
    if !confirm(make_dialog(&setup.names, email)).await {
        return Outcome::Cancelled;
    }

    let mut made = Made::default();
    if let Err(e) = ionos.make(&setup.names, email, password, &mut made).await {
        let left = ionos.undo(&made).await;
        let step = if made.group.is_none() {
            "the group"
        } else if made.user.is_none() {
            "the user"
        } else {
            "the group's member"
        };
        return failed(format!("Making {step} failed: {e}"), left);
    }

    // A new user can take a moment before IONOS signs it in.
    let mut issued = Err(Refusal::NotAToken);
    for attempt in 0..setup.access_wait.attempts {
        if attempt > 0 {
            tokio::time::sleep(setup.access_wait.interval).await;
        }
        issued = ionos.issue(email, password).await;
        if issued.is_ok() {
            break;
        }
    }
    let new = match issued {
        Ok(t) => t,
        Err(e) => {
            let left = ionos.undo(&made).await;
            return failed(
                format!(
                    "IONOS didn't issue a token for the new user ({e}), so Sovatela deleted what \
                     it made. If your account requires two-factor sign-in for every user, \
                     Sovatela can't do this for you: follow the steps above instead."
                ),
                left,
            );
        }
    };

    let mut reached = false;
    for attempt in 0..setup.access_wait.attempts {
        if attempt > 0 {
            tokio::time::sleep(setup.access_wait.interval).await;
        }
        if hub_accepts(setup.client, setup.models_base, &new).await {
            reached = true;
            break;
        }
    }
    if !reached {
        let left = ionos.undo(&made).await;
        return failed(
            "IONOS didn't let the new token reach the AI Model Hub in time, so Sovatela deleted \
             what it made. Your pasted token is unchanged; try again in a few minutes."
                .into(),
            left,
        );
    }

    if let Err(e) = store(&new) {
        let left = ionos.undo(&made).await;
        return failed(format!("Couldn't save the new token: {e}"), left);
    }

    let expires_on = setup.names.expires_on.clone();
    let made_with = |old_token| Outcome::Made {
        old_token,
        expires_on: expires_on.clone(),
    };
    let Some(id) = token_id(token) else {
        return made_with(OldToken::NoId);
    };
    if !confirm(delete_dialog()).await {
        return made_with(OldToken::Kept);
    }
    if let Err(e) = ionos.delete_token(&id).await {
        return made_with(OldToken::NotDeleted {
            message: e.to_string(),
        });
    }
    let mut old = OldToken::Unproven;
    for attempt in 0..setup.revoke_wait.attempts {
        if attempt > 0 {
            tokio::time::sleep(setup.revoke_wait.interval).await;
        }
        match ionos.revoked().await {
            Some(true) => {
                old = OldToken::Deleted;
                break;
            }
            Some(false) => old = OldToken::StillWorks,
            None => {}
        }
    }
    made_with(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KID: &str = "33333333-4444-4555-8666-777777777777";
    const EMAIL: &str = "owner+sovatela@example.com";

    /// A token whose header names `KID`, as IONOS's do.
    fn pasted() -> String {
        let header = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"typ":"JWT","kid":"{KID}","alg":"RS256"}}"#));
        format!("{header}.eyJvd25lciI6dHJ1ZX0.signature")
    }

    fn names() -> Names {
        Names::new("Mac", 1_796_550_060)
    }

    #[test]
    fn names_emails_ids_and_passwords() {
        let n = names();
        assert_eq!(n.group, "Sovatela pictures Mac 2026-12-06 0941 UTC");
        assert_eq!(n.expires_on, "2027-12-06");

        assert!(is_email(EMAIL));
        for bad in [
            "",
            "owner",
            "owner@",
            "@example.com",
            "a@b",
            "a@b.",
            "a b@example.com",
            "a@b@example.com",
            "a@.example.com",
        ] {
            assert!(!is_email(bad), "{bad}");
        }

        assert_eq!(token_id(&pasted()).as_deref(), Some(KID));
        let sneaky =
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r#"{"kid":"../../um/users"}"#);
        assert_eq!(token_id(&format!("{sneaky}.x.y")), None);
        assert_eq!(token_id("not a token"), None);

        let a = new_password().unwrap();
        let b = new_password().unwrap();
        assert_eq!(a.len(), 32);
        assert_ne!(*a, *b);
        assert!(a.chars().any(|c| c.is_ascii_uppercase()));
        assert!(a.chars().any(|c| c.is_ascii_lowercase()));
        assert!(a.chars().any(|c| c.is_ascii_digit()));
        assert!(a.chars().any(|c| !c.is_ascii_alphanumeric()));
    }

    #[test]
    fn the_dialogs_name_every_change() {
        let d = make_dialog(&names(), EMAIL);
        assert!(
            d.message
                .contains("Sovatela pictures Mac 2026-12-06 0941 UTC"),
            "{}",
            d.message
        );
        assert!(d.message.contains("only to use the AI Model Hub"));
        assert!(d.message.contains(EMAIL));
        assert!(d.message.contains("2027-12-06"));
        assert!(delete_dialog().message.contains("can't be undone"));
    }

    // wiremock is a non-Windows dev-dependency (see lib.rs); the behaviour
    // under test is OS-independent.
    #[cfg(not(target_os = "windows"))]
    mod against_a_fake_ionos {
        use super::*;
        use std::sync::{Arc, Mutex};
        use std::time::Duration;
        use wiremock::matchers::{body_partial_json, header, method, path};
        use wiremock::{Mock, MockServer, Request, ResponseTemplate};

        const GROUP: &str = "11111111-2222-4333-8444-555555555555";
        const USER: &str = "22222222-3333-4444-8555-666666666666";
        const NEW_TOKEN: &str = "eyJuZXcifQ.new-payload.new-signature";
        const PASSWORD: &str = "Sv7!pictures-only-password-000000";

        fn quick() -> Timing {
            Timing {
                attempts: 3,
                interval: Duration::from_millis(1),
            }
        }

        /// An IONOS where every step succeeds unless a test mounts an answer
        /// first (higher priority). Requests answer 202 with a status address
        /// that is DONE. After the pasted token is deleted, it is refused.
        async fn ionos() -> MockServer {
            let s = MockServer::start().await;
            let accepted = |body: Value, s: &MockServer, id: &str| {
                ResponseTemplate::new(202)
                    .set_body_json(body)
                    .insert_header(
                        "Location",
                        format!("{}/cloud/requests/{id}/status", s.uri()),
                    )
            };
            Mock::given(method("GET"))
                .and(path("/cloud/um/groups"))
                .and(header(
                    "Authorization",
                    format!("Bearer {}", pasted()).as_str(),
                ))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("POST"))
            .and(path("/cloud/um/groups"))
            .and(body_partial_json(
                json!({"properties": {"name": names().group, "accessAndManageAiModelHub": true}}),
            ))
            .respond_with(accepted(json!({"id": GROUP}), &s, "g"))
            .with_priority(5)
            .mount(&s)
            .await;
            Mock::given(method("POST"))
            .and(path("/cloud/um/users"))
            .and(body_partial_json(json!({"properties": {"email": EMAIL, "password": PASSWORD, "administrator": false}})))
            .respond_with(accepted(json!({"id": USER}), &s, "u"))
            .with_priority(5)
            .mount(&s)
            .await;
            Mock::given(method("POST"))
                .and(path(format!("/cloud/um/groups/{GROUP}/users")))
                .and(body_partial_json(json!({"id": USER})))
                .respond_with(accepted(json!({"id": USER}), &s, "m"))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(wiremock::matchers::path_regex(
                    r"^/cloud/requests/.+/status$",
                ))
                .respond_with(
                    ResponseTemplate::new(200)
                        .set_body_json(json!({"metadata": {"status": "DONE"}})),
                )
                .with_priority(5)
                .mount(&s)
                .await;
            let basic =
                base64::engine::general_purpose::STANDARD.encode(format!("{EMAIL}:{PASSWORD}"));
            Mock::given(method("GET"))
                .and(path("/auth/tokens/generate"))
                .and(header("Authorization", format!("Basic {basic}").as_str()))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"token": NEW_TOKEN})))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(path("/hub/models"))
                .and(header(
                    "Authorization",
                    format!("Bearer {NEW_TOKEN}").as_str(),
                ))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": []})))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("DELETE"))
                .and(path(format!("/auth/tokens/{KID}")))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(path("/auth/tokens"))
                .respond_with(ResponseTemplate::new(401))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("DELETE"))
                .respond_with(ResponseTemplate::new(202))
                .with_priority(9)
                .mount(&s)
                .await;
            s
        }

        struct Run {
            outcome: Outcome,
            dialogs: Vec<String>,
            stored: Option<String>,
            requests: Vec<String>,
        }

        async fn run_with(s: &MockServer, token: &str, answers: &[bool], store_ok: bool) -> Run {
            let client = reqwest::Client::new();
            let (cloud, auth, hub) = (
                format!("{}/cloud", s.uri()),
                format!("{}/auth", s.uri()),
                format!("{}/hub", s.uri()),
            );
            let setup = Setup {
                client: &client,
                cloud_base: &cloud,
                auth_base: &auth,
                models_base: &hub,
                request_wait: quick(),
                access_wait: quick(),
                revoke_wait: quick(),
                names: names(),
            };
            let dialogs = Arc::new(Mutex::new(Vec::new()));
            let seen = dialogs.clone();
            let mut answers = answers.iter().copied();
            let mut stored = None;
            let outcome = run(
                &setup,
                token,
                EMAIL,
                PASSWORD,
                |d: Dialog| {
                    seen.lock().unwrap().push(d.title.clone());
                    let yes = answers.next().expect("an unexpected dialog");
                    async move { yes }
                },
                |t: &str| {
                    stored = Some(t.to_string());
                    if store_ok {
                        Ok(())
                    } else {
                        Err("the keychain said no".into())
                    }
                },
            )
            .await;
            let requests = s
                .received_requests()
                .await
                .unwrap_or_default()
                .iter()
                .map(|r: &Request| format!("{} {}", r.method, r.url.path()))
                .filter(|r| !r.ends_with("/status"))
                .collect();
            // Nothing that reaches the interface carries a secret.
            let shown = serde_json::to_string(&outcome).unwrap();
            for secret in [token, NEW_TOKEN, PASSWORD] {
                assert!(!shown.contains(secret), "{shown}");
            }
            let dialogs = dialogs.lock().unwrap().clone();
            Run {
                outcome,
                dialogs,
                stored,
                requests,
            }
        }

        fn strs(s: &[&str]) -> Vec<String> {
            s.iter().map(|x| x.to_string()).collect()
        }

        #[tokio::test]
        async fn the_whole_setup_makes_a_pictures_only_token_and_deletes_the_pasted_one() {
            let s = ionos().await;
            let r = run_with(&s, &pasted(), &[true, true], true).await;
            assert_eq!(
                r.outcome,
                Outcome::Made {
                    old_token: OldToken::Deleted,
                    expires_on: "2027-12-06".into()
                }
            );
            assert_eq!(r.stored.as_deref(), Some(NEW_TOKEN));
            assert_eq!(
                r.dialogs,
                strs(&[
                    "Make a token for pictures only?",
                    "Delete the token you pasted?"
                ])
            );
            assert_eq!(
                r.requests,
                strs(&[
                    "GET /cloud/um/groups",
                    "POST /cloud/um/groups",
                    "POST /cloud/um/users",
                    &format!("POST /cloud/um/groups/{GROUP}/users"),
                    "GET /auth/tokens/generate",
                    "GET /hub/models",
                    &format!("DELETE /auth/tokens/{KID}"),
                    "GET /auth/tokens",
                ])
            );
            // Each change was followed to its end before the next.
            let statuses = s
                .received_requests()
                .await
                .unwrap()
                .iter()
                .filter(|r| r.url.path().ends_with("/status"))
                .count();
            assert_eq!(statuses, 3);
        }

        #[tokio::test]
        async fn nothing_is_made_when_the_token_may_not_manage_users_or_the_answer_is_no() {
            let s = ionos().await;
            Mock::given(method("GET"))
                .and(path("/cloud/um/groups"))
                .respond_with(ResponseTemplate::new(403))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, "eyJx.y.z", &[], true).await;
            match r.outcome {
                Outcome::Failed { message, leftovers } => {
                    assert!(message.contains("manage users"), "{message}");
                    assert!(leftovers.is_empty());
                }
                other => panic!("{other:?}"),
            }
            assert_eq!(r.requests, strs(&["GET /cloud/um/groups"]));

            let s = ionos().await;
            let r = run_with(&s, &pasted(), &[false], true).await;
            assert_eq!(r.outcome, Outcome::Cancelled);
            assert_eq!(r.requests, strs(&["GET /cloud/um/groups"]));
            assert!(r.stored.is_none());
        }

        #[tokio::test]
        async fn a_bad_email_asks_nothing_of_ionos() {
            let s = ionos().await;
            let client = reqwest::Client::new();
            let base = s.uri();
            let setup = Setup {
                client: &client,
                cloud_base: &base,
                auth_base: &base,
                models_base: &base,
                request_wait: quick(),
                access_wait: quick(),
                revoke_wait: quick(),
                names: names(),
            };
            let outcome = run(
                &setup,
                &pasted(),
                "owner",
                PASSWORD,
                |_| async { true },
                |_| Ok(()),
            )
            .await;
            assert!(
                matches!(outcome, Outcome::Failed { ref message, .. } if message.contains("+sovatela"))
            );
            assert!(s.received_requests().await.unwrap().is_empty());
        }

        #[tokio::test]
        async fn an_address_already_in_use_deletes_the_group_again() {
            let s = ionos().await;
            Mock::given(method("POST"))
            .and(path("/cloud/um/users"))
            .respond_with(ResponseTemplate::new(422).set_body_json(
                json!({"httpStatus": 422, "messages": [{"errorCode": "100", "message": "Email address already in use"}]}),
            ))
            .with_priority(1)
            .mount(&s)
            .await;
            let r = run_with(&s, &pasted(), &[true], true).await;
            match r.outcome {
                Outcome::Failed { message, leftovers } => {
                    assert!(message.starts_with("Making the user failed"), "{message}");
                    assert!(
                        message.contains("Email address already in use"),
                        "{message}"
                    );
                    assert!(leftovers.is_empty());
                }
                other => panic!("{other:?}"),
            }
            assert!(r
                .requests
                .contains(&format!("DELETE /cloud/um/groups/{GROUP}")));
            assert!(r.stored.is_none());
        }

        #[tokio::test]
        async fn a_failed_request_status_counts_as_a_failure() {
            let s = ionos().await;
            Mock::given(method("GET"))
                .and(path("/cloud/requests/m/status"))
                .respond_with(ResponseTemplate::new(200).set_body_json(
                    json!({"metadata": {"status": "FAILED", "message": "group is busy"}}),
                ))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, &pasted(), &[true], true).await;
            match r.outcome {
                Outcome::Failed { message, .. } => {
                    assert!(
                        message.starts_with("Making the group's member failed"),
                        "{message}"
                    );
                    assert!(message.contains("group is busy"), "{message}");
                }
                other => panic!("{other:?}"),
            }
            assert!(r
                .requests
                .contains(&format!("DELETE /cloud/um/users/{USER}")));
            assert!(r
                .requests
                .contains(&format!("DELETE /cloud/um/groups/{GROUP}")));
        }

        #[tokio::test]
        async fn a_status_address_elsewhere_is_not_followed() {
            let s = ionos().await;
            Mock::given(method("POST"))
                .and(path("/cloud/um/groups"))
                .respond_with(
                    ResponseTemplate::new(202)
                        .set_body_json(json!({"id": GROUP}))
                        .insert_header("Location", "https://evil.example/requests/x/status"),
                )
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, &pasted(), &[true, true], true).await;
            assert!(matches!(r.outcome, Outcome::Made { .. }), "{:?}", r.outcome);
        }

        #[tokio::test]
        async fn no_token_for_the_new_user_undoes_everything_and_names_two_factor() {
            let s = ionos().await;
            Mock::given(method("GET"))
                .and(path("/auth/tokens/generate"))
                .respond_with(ResponseTemplate::new(401))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, &pasted(), &[true], true).await;
            match r.outcome {
                Outcome::Failed { message, leftovers } => {
                    assert!(message.contains("two-factor"), "{message}");
                    assert!(leftovers.is_empty());
                }
                other => panic!("{other:?}"),
            }
            let tail: Vec<_> = r.requests.iter().rev().take(2).cloned().collect();
            assert_eq!(
                tail,
                strs(&[
                    &format!("DELETE /cloud/um/groups/{GROUP}"),
                    &format!("DELETE /cloud/um/users/{USER}")
                ])
            );
            assert!(r.stored.is_none());
        }

        #[tokio::test]
        async fn a_token_that_never_reaches_the_hub_is_not_kept_and_leftovers_are_named() {
            let s = ionos().await;
            Mock::given(method("GET"))
                .and(path("/hub/models"))
                .respond_with(ResponseTemplate::new(403))
                .with_priority(1)
                .mount(&s)
                .await;
            Mock::given(method("DELETE"))
                .and(path(format!("/cloud/um/users/{USER}")))
                .respond_with(ResponseTemplate::new(500))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, &pasted(), &[true], true).await;
            match r.outcome {
                Outcome::Failed { message, leftovers } => {
                    assert!(message.contains("AI Model Hub in time"), "{message}");
                    assert_eq!(
                        leftovers,
                        vec![Leftover {
                            kind: "user".into(),
                            id: USER.into(),
                            console: CONSOLE.into()
                        }]
                    );
                }
                other => panic!("{other:?}"),
            }
            assert!(r.stored.is_none());
        }

        #[tokio::test]
        async fn a_token_that_cannot_be_stored_is_not_left_in_the_account() {
            let s = ionos().await;
            let r = run_with(&s, &pasted(), &[true], false).await;
            assert!(
                matches!(r.outcome, Outcome::Failed { ref message, .. } if message.contains("keychain said no"))
            );
            assert!(r
                .requests
                .contains(&format!("DELETE /cloud/um/users/{USER}")));
            assert!(!r.requests.iter().any(|q| q.starts_with("DELETE /auth")));
        }

        #[tokio::test]
        async fn the_pasted_token_can_be_kept_refused_or_still_work() {
            let s = ionos().await;
            let r = run_with(&s, &pasted(), &[true, false], true).await;
            assert!(matches!(
                r.outcome,
                Outcome::Made {
                    old_token: OldToken::Kept,
                    ..
                }
            ));
            assert!(!r.requests.iter().any(|q| q.starts_with("DELETE /auth")));

            let s = ionos().await;
            Mock::given(method("DELETE"))
                .and(path(format!("/auth/tokens/{KID}")))
                .respond_with(ResponseTemplate::new(403))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, &pasted(), &[true, true], true).await;
            assert!(matches!(
                r.outcome,
                Outcome::Made {
                    old_token: OldToken::NotDeleted { .. },
                    ..
                }
            ));

            let s = ionos().await;
            Mock::given(method("GET"))
                .and(path("/auth/tokens"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"tokens": []})))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, &pasted(), &[true, true], true).await;
            assert!(matches!(
                r.outcome,
                Outcome::Made {
                    old_token: OldToken::StillWorks,
                    ..
                }
            ));
        }

        #[tokio::test]
        async fn a_token_without_an_id_is_left_for_the_token_manager() {
            let s = ionos().await;
            Mock::given(method("GET"))
                .and(path("/cloud/um/groups"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, "opaque-token", &[true], true).await;
            assert!(
                matches!(
                    r.outcome,
                    Outcome::Made {
                        old_token: OldToken::NoId,
                        ..
                    }
                ),
                "{:?}",
                r.outcome
            );
            assert_eq!(r.dialogs, strs(&["Make a token for pictures only?"]));
        }
    }
}
