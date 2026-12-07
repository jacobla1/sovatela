//! Sovatela makes the models-only key itself (`docs/PLAN-MODELS-ONLY-KEY.md`,
//! private; register § 5/§ 7, decided 2026-10-18 and 2026-11-18).
//!
//! The person pastes the key they have, usually their user's key with every
//! permission they hold, together with its Access Key ID. With their consent,
//! Sovatela:
//!
//! 1. looks the key up (`GET /iam/v1alpha1/api-keys/{access key}`, then its
//!    user or application) to learn the Organization;
//! 2. asks, in a native dialog, before making anything;
//! 3. makes an application, a policy giving it only
//!    `GenerativeApisModelAccess` in all Projects, and a key for it (two, if
//!    the terminal gets its own);
//! 4. waits until the new key reaches the models (a new policy takes a while
//!    to apply), then has the caller store it;
//! 5. asks, in a second native dialog, before deleting the pasted key, and
//!    proves the deletion by the pasted secret no longer being accepted.
//!
//! A failure in 3 or 4 deletes what was made, in reverse order. What can't be
//! deleted is returned by name and id, so nothing is left half-made without
//! the person being told.
//!
//! The pasted secret is never stored. It lives in the caller's `Zeroizing`
//! for one command and goes only to `api.scaleway.com`. Scaleway's API can't
//! map a secret to its Access Key ID, so the person types the ID. A typo
//! could name another key; the delete dialog shows that key's description,
//! date and owner first, and step 5 reports when the pasted secret still
//! works afterwards.
//!
//! Everything here takes its base addresses as arguments, so the tests run
//! the whole sequence against a local fake of Scaleway.

use serde::Serialize;
use serde_json::{json, Value};
use std::future::Future;
use std::time::Duration;
use zeroize::Zeroizing;

pub const IAM_BASE: &str = "https://api.scaleway.com";
pub const PERMISSION_SET: &str = "GenerativeApisModelAccess";
pub const TAG: &str = "sovatela";

/// What one run makes is named for the machine and the time, in UTC:
/// Scaleway refuses a second application or policy with a name already in
/// the Organization (409, "resource already exists"), so fixed names failed
/// on any account where this, or the iPhone's, had run before. Letters,
/// digits, spaces and hyphens only. The iPhone's `ScalewayIAM.Names` matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub application: String,
    pub policy: String,
    /// When the keys made expire, as Scaleway takes it (RFC 3339, UTC), and
    /// the day alone, for the question. A year on: a copied key stops
    /// working by itself, like the one-year expiry the key steps advise.
    pub expires_at: String,
    pub expires_on: String,
}

/// How long a key Sovatela makes stays valid.
pub const KEY_LIFETIME_DAYS: u64 = 365;

impl Names {
    pub fn new(device: &str, unix_secs: u64) -> Names {
        let stamp = format!("{device} {} UTC", utc_stamp(unix_secs));
        let (date, hour, minute) = utc_parts(unix_secs + KEY_LIFETIME_DAYS * 86_400);
        Names {
            application: format!("Sovatela {stamp}"),
            policy: format!("Sovatela AI models only {stamp}"),
            expires_at: format!("{date}T{hour:02}:{minute:02}:00Z"),
            expires_on: date,
        }
    }

    /// For this machine, now.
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

/// `2026-12-06 0941` for a Unix time, in UTC (days to civil date, as in
/// Howard Hinnant's `civil_from_days`).
pub(crate) fn utc_stamp(secs: u64) -> String {
    let (date, hour, minute) = utc_parts(secs);
    format!("{date} {hour:02}{minute:02}")
}

/// The UTC date (`2026-12-06`), hour and minute of a Unix time.
pub(crate) fn utc_parts(secs: u64) -> (String, u64, u64) {
    let days = (secs / 86_400) as i64;
    let minute = secs % 86_400 / 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        format!("{year:04}-{month:02}-{day:02}"),
        minute / 60,
        minute % 60,
    )
}
const DESCRIPTION: &str =
    "Made by Sovatela. Its keys can call the AI models (Generative APIs) and nothing else.";
const CHAT_KEY_DESCRIPTION: &str = "Sovatela chat";
const TERMINAL_KEY_DESCRIPTION: &str = "Sovatela terminal (claude-glm)";
/// The most of a Scaleway error message carried into ours.
const MESSAGE_CHARS: usize = 200;

/// `SCW` and 17 capitals or digits: the form of a Scaleway Access Key ID.
/// Checked before it goes into a URL.
pub fn is_access_key(s: &str) -> bool {
    s.len() == 20
        && s.starts_with("SCW")
        && s.bytes()
            .skip(3)
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// A UUID in either case: the form of a Scaleway id. Checked before an id
/// from a response goes into a URL.
pub(crate) fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// Why Scaleway didn't do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// 401: not a key Scaleway knows.
    NotAKey,
    /// 403: the key may not do this. For the first look-up that usually
    /// means it can only reach the models, which is already the right kind.
    NotAllowed,
    /// 404: nothing with that id.
    NotFound,
    Unreachable(String),
    Unexpected(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NotAKey => f.write_str("Scaleway didn't accept that secret key."),
            Refusal::NotAllowed => f.write_str(
                "Scaleway didn't let this key manage the account. If it already reaches \
                 the models, it is the right kind of key: save it as it is.",
            ),
            Refusal::NotFound => f.write_str(
                "Scaleway has no key with that Access Key ID. Copy it again from the \
                 line where you made the key (it starts with SCW).",
            ),
            Refusal::Unreachable(e) => write!(f, "Couldn't reach Scaleway ({e})."),
            Refusal::Unexpected(e) => f.write_str(e),
        }
    }
}

/// The pasted key, as Scaleway describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyInfo {
    pub access_key: String,
    pub description: String,
    pub created_at: String,
    /// `user` or `application`.
    pub bearer_kind: String,
    /// The user's email or the application's name.
    pub bearer_name: String,
    pub organization_id: String,
}

/// What this setup made in the account, in the order it was made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Made {
    pub application: Option<String>,
    pub policy: Option<String>,
    pub keys: Vec<String>,
}

/// Something made that couldn't be deleted again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leftover {
    pub kind: String,
    pub id: String,
    pub console: String,
}

pub struct NewKey {
    pub access_key: String,
    pub secret: Zeroizing<String>,
}

/// One account call at a time, authenticated with `secret`.
pub struct Iam<'a> {
    pub client: &'a reqwest::Client,
    pub base: &'a str,
    pub secret: &'a str,
}

impl Iam<'_> {
    async fn call(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, Refusal> {
        let mut req = self
            .client
            .request(method, format!("{}{path}", self.base.trim_end_matches('/')))
            .header("X-Auth-Token", self.secret);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| Refusal::Unreachable(e.without_url().to_string()))?;
        let status = resp.status();
        let value: Value = resp.json().await.unwrap_or(Value::Null);
        match status.as_u16() {
            200..=299 => Ok(value),
            401 => Err(Refusal::NotAKey),
            403 => Err(Refusal::NotAllowed),
            404 => Err(Refusal::NotFound),
            code => {
                // Only Scaleway's `message` field, never the body: a response
                // to a key request holds a secret.
                let said: String = value
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .chars()
                    .take(MESSAGE_CHARS)
                    .collect();
                Err(Refusal::Unexpected(if said.is_empty() {
                    format!("Scaleway answered {code}.")
                } else {
                    format!("Scaleway answered {code}: {said}")
                }))
            }
        }
    }

    fn field(value: &Value, name: &str) -> Result<String, Refusal> {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| Refusal::Unexpected(format!("Scaleway's answer had no {name}.")))
    }

    fn id(value: &Value, name: &str) -> Result<String, Refusal> {
        let id = Self::field(value, name)?;
        if is_uuid(&id) {
            Ok(id)
        } else {
            Err(Refusal::Unexpected(format!(
                "Scaleway's answer had an unexpected {name}."
            )))
        }
    }

    pub async fn look_up(&self, access_key: &str) -> Result<KeyInfo, Refusal> {
        if !is_access_key(access_key) {
            return Err(Refusal::NotFound);
        }
        let key = self
            .call(
                reqwest::Method::GET,
                &format!("/iam/v1alpha1/api-keys/{access_key}"),
                None,
            )
            .await?;
        let text = |name: &str| {
            key.get(name)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        let (bearer_kind, bearer_name, organization_id) =
            if key.get("user_id").is_some_and(|v| v.is_string()) {
                let id = Self::id(&key, "user_id")?;
                let user = self
                    .call(
                        reqwest::Method::GET,
                        &format!("/iam/v1alpha1/users/{id}"),
                        None,
                    )
                    .await?;
                (
                    "user",
                    Self::field(&user, "email").unwrap_or_default(),
                    Self::id(&user, "organization_id")?,
                )
            } else {
                let id = Self::id(&key, "application_id")?;
                let app = self
                    .call(
                        reqwest::Method::GET,
                        &format!("/iam/v1alpha1/applications/{id}"),
                        None,
                    )
                    .await?;
                (
                    "application",
                    Self::field(&app, "name").unwrap_or_default(),
                    Self::id(&app, "organization_id")?,
                )
            };
        Ok(KeyInfo {
            access_key: access_key.to_string(),
            description: text("description"),
            created_at: text("created_at"),
            bearer_kind: bearer_kind.to_string(),
            bearer_name,
            organization_id,
        })
    }

    async fn make_key(
        &self,
        application: &str,
        description: &str,
        expires_at: &str,
        made: &mut Made,
    ) -> Result<NewKey, Refusal> {
        let key = self
            .call(
                reqwest::Method::POST,
                "/iam/v1alpha1/api-keys",
                Some(json!({
                    "application_id": application,
                    "description": description,
                    "expires_at": expires_at,
                })),
            )
            .await?;
        let access_key = Self::field(&key, "access_key")?;
        if !is_access_key(&access_key) {
            return Err(Refusal::Unexpected(
                "Scaleway's answer had an unexpected access_key.".into(),
            ));
        }
        made.keys.push(access_key.clone());
        let secret = Zeroizing::new(Self::field(&key, "secret_key")?);
        Ok(NewKey { access_key, secret })
    }

    /// Makes the application, its policy and its key(s), recording each in
    /// `made` as soon as it exists, so a failure part-way can be undone.
    pub async fn make(
        &self,
        organization_id: &str,
        terminal: bool,
        names: &Names,
        made: &mut Made,
    ) -> Result<(NewKey, Option<NewKey>), Refusal> {
        let app = self
            .call(
                reqwest::Method::POST,
                "/iam/v1alpha1/applications",
                Some(json!({
                    "name": names.application,
                    "organization_id": organization_id,
                    "description": DESCRIPTION,
                    "tags": [TAG],
                })),
            )
            .await?;
        let application = Self::id(&app, "id")?;
        made.application = Some(application.clone());
        let policy = self
            .call(
                reqwest::Method::POST,
                "/iam/v1alpha1/policies",
                Some(json!({
                    "name": names.policy,
                    "description": DESCRIPTION,
                    "organization_id": organization_id,
                    "tags": [TAG],
                    "application_id": application,
                    "rules": [{
                        "permission_set_names": [PERMISSION_SET],
                        "organization_id": organization_id,
                    }],
                })),
            )
            .await?;
        made.policy = Some(Self::id(&policy, "id")?);
        let chat = self
            .make_key(&application, CHAT_KEY_DESCRIPTION, &names.expires_at, made)
            .await?;
        let term = if terminal {
            Some(
                self.make_key(
                    &application,
                    TERMINAL_KEY_DESCRIPTION,
                    &names.expires_at,
                    made,
                )
                .await?,
            )
        } else {
            None
        };
        Ok((chat, term))
    }

    /// Deletes what `made` lists, newest first. Something already gone counts
    /// as deleted. Returns what is still there.
    pub async fn undo(&self, made: &Made) -> Vec<Leftover> {
        let mut steps: Vec<(&str, String, &str, &str)> = made
            .keys
            .iter()
            .rev()
            .map(|k| {
                (
                    "API key",
                    k.clone(),
                    "api-keys",
                    "https://console.scaleway.com/iam/api-keys",
                )
            })
            .collect();
        if let Some(p) = &made.policy {
            steps.push((
                "policy",
                p.clone(),
                "policies",
                "https://console.scaleway.com/iam/policies",
            ));
        }
        if let Some(a) = &made.application {
            steps.push((
                "application",
                a.clone(),
                "applications",
                "https://console.scaleway.com/iam/applications",
            ));
        }
        let mut left = Vec::new();
        for (kind, id, path, console) in steps {
            match self
                .call(
                    reqwest::Method::DELETE,
                    &format!("/iam/v1alpha1/{path}/{id}"),
                    None,
                )
                .await
            {
                Ok(_) | Err(Refusal::NotFound) => {}
                Err(_) => left.push(Leftover {
                    kind: kind.to_string(),
                    id,
                    console: console.to_string(),
                }),
            }
        }
        left
    }

    pub async fn delete_key(&self, access_key: &str) -> Result<(), Refusal> {
        if !is_access_key(access_key) {
            return Err(Refusal::NotFound);
        }
        self.call(
            reqwest::Method::DELETE,
            &format!("/iam/v1alpha1/api-keys/{access_key}"),
            None,
        )
        .await
        .map(|_| ())
    }

    /// Whether this secret has stopped working. It read the key before, so a
    /// refusal now (401, or the 403 Scaleway gives some unknown keys) means
    /// it was deleted; a 404 or a 200 means it still works and the deleted
    /// key was another one.
    async fn revoked(&self, access_key: &str) -> Option<bool> {
        match self
            .call(
                reqwest::Method::GET,
                &format!("/iam/v1alpha1/api-keys/{access_key}"),
                None,
            )
            .await
        {
            Err(Refusal::NotAKey) | Err(Refusal::NotAllowed) => Some(true),
            Ok(_) | Err(Refusal::NotFound) => Some(false),
            Err(_) => None,
        }
    }
}

/// Whether `secret` reaches the models: the check the key page already makes.
pub async fn models_accept(client: &reqwest::Client, models_base: &str, secret: &str) -> bool {
    client
        .get(format!("{}/models", models_base.trim_end_matches('/')))
        .bearer_auth(secret)
        .send()
        .await
        .is_ok_and(|r| r.status().is_success())
}

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub attempts: u32,
    pub interval: Duration,
}

/// A native dialog's text. The caller shows it and returns the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialog {
    pub title: String,
    pub message: String,
    pub confirm: String,
}

fn make_dialog(info: &KeyInfo, terminal: bool, names: &Names) -> Dialog {
    let (keys, they) = if terminal {
        (
            "two keys for that application: one for chat, one for the terminal",
            "The new keys work",
        )
    } else {
        ("a key for that application", "The new key works")
    };
    Dialog {
        title: "Make a key for the AI models only?".into(),
        message: format!(
            "Sovatela will make these in your Scaleway Organization:\n\n\
             • an application named \u{201c}{}\u{201d}\n\
             • a policy \u{201c}{}\u{201d}, giving it {PERMISSION_SET} in all Projects\n\
             • {keys}\n\n\
             Nothing else in the account is changed. If a step fails, Sovatela deletes what it made.\n\n\
             {they} until {}. After that, make a key as you did the first time, paste it, and run this again.\n\n\
             Afterwards it will ask before deleting the key you pasted ({}).",
            names.application,
            names.policy,
            names.expires_on,
            info.access_key
        ),
        confirm: "Make the key".into(),
    }
}

fn delete_dialog(info: &KeyInfo) -> Dialog {
    let clip = |s: &str| -> String { s.chars().take(MESSAGE_CHARS).collect() };
    let description = if info.description.trim().is_empty() {
        "(none)".to_string()
    } else {
        clip(&info.description)
    };
    let created: String = info.created_at.chars().take(10).collect();
    let owner = match info.bearer_kind.as_str() {
        "user" => format!("the user {}", clip(&info.bearer_name)),
        _ => format!("the application {}", clip(&info.bearer_name)),
    };
    Dialog {
        title: "Delete the key you pasted?".into(),
        message: format!(
            "Access Key ID: {}\nDescription: {description}\nCreated: {created}\nBelongs to: {owner}\n\n\
             Sovatela now uses the new key and no longer keeps this one. Deleting it also stops \
             everything else that uses it: the scw command, Terraform, a CI job. This can't be undone.",
            info.access_key
        ),
        confirm: "Delete this key".into(),
    }
}

/// What became of the pasted key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OldKey {
    /// Deleted, and the pasted secret no longer works.
    Deleted,
    /// The person chose to keep it. Sovatela doesn't store it either way.
    Kept,
    /// Scaleway refused the deletion.
    NotDeleted { message: String },
    /// A key was deleted, but the pasted secret still works: the Access Key
    /// ID named another key.
    StillWorks,
    /// Deleted, but whether the secret stopped working couldn't be checked.
    Unproven,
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
        terminal: bool,
        old_key: OldKey,
    },
}

pub struct Setup<'a> {
    pub client: &'a reqwest::Client,
    pub iam_base: &'a str,
    pub models_base: &'a str,
    /// How long to wait for the new policy to apply (about three minutes).
    pub policy_wait: Timing,
    /// How long to wait for a deletion to take effect.
    pub revoke_wait: Timing,
    /// What this run's application and policy are called.
    pub names: Names,
}

/// The whole setup. `confirm` shows a native dialog; `store` saves the new
/// key(s) in the credential store and is called only after the chat key has
/// reached the models.
pub async fn run<C, F, S>(
    setup: &Setup<'_>,
    secret: &str,
    access_key: &str,
    terminal: bool,
    mut confirm: C,
    store: S,
) -> Outcome
where
    C: FnMut(Dialog) -> F,
    F: Future<Output = bool>,
    S: FnOnce(&NewKey, Option<&NewKey>) -> Result<(), String>,
{
    let failed = |message: String, leftovers: Vec<Leftover>| Outcome::Failed { message, leftovers };
    let iam = Iam {
        client: setup.client,
        base: setup.iam_base,
        secret,
    };
    if !is_access_key(access_key) {
        return failed(
            "That isn't an Access Key ID. It starts with SCW and has 20 characters; Scaleway shows \
             it beside the secret key."
                .into(),
            vec![],
        );
    }
    let info = match iam.look_up(access_key).await {
        Ok(i) => i,
        Err(e) => return failed(e.to_string(), vec![]),
    };
    if !confirm(make_dialog(&info, terminal, &setup.names)).await {
        return Outcome::Cancelled;
    }

    let mut made = Made::default();
    let (chat, term) = match iam
        .make(&info.organization_id, terminal, &setup.names, &mut made)
        .await
    {
        Ok(k) => k,
        Err(e) => {
            let left = iam.undo(&made).await;
            // Which step: what was made before it failed says.
            let step = if made.application.is_none() {
                "the application"
            } else if made.policy.is_none() {
                "the policy"
            } else {
                "the key"
            };
            return failed(format!("Making {step} failed: {e}"), left);
        }
    };

    let mut reached = false;
    for attempt in 0..setup.policy_wait.attempts {
        if attempt > 0 {
            tokio::time::sleep(setup.policy_wait.interval).await;
        }
        if models_accept(setup.client, setup.models_base, &chat.secret).await {
            reached = true;
            break;
        }
    }
    if !reached {
        let left = iam.undo(&made).await;
        return failed(
            "Scaleway didn't let the new key reach the models in time, so Sovatela deleted what it \
             made. Your pasted key is unchanged; try again in a few minutes."
                .into(),
            left,
        );
    }

    if let Err(e) = store(&chat, term.as_ref()) {
        let left = iam.undo(&made).await;
        return failed(format!("Couldn't save the new key: {e}"), left);
    }

    if !confirm(delete_dialog(&info)).await {
        return Outcome::Made {
            terminal,
            old_key: OldKey::Kept,
        };
    }
    if let Err(e) = iam.delete_key(access_key).await {
        return Outcome::Made {
            terminal,
            old_key: OldKey::NotDeleted {
                message: e.to_string(),
            },
        };
    }
    let mut old_key = OldKey::Unproven;
    for attempt in 0..setup.revoke_wait.attempts {
        if attempt > 0 {
            tokio::time::sleep(setup.revoke_wait.interval).await;
        }
        match iam.revoked(access_key).await {
            Some(true) => {
                old_key = OldKey::Deleted;
                break;
            }
            Some(false) => old_key = OldKey::StillWorks,
            None => {}
        }
    }
    Outcome::Made { terminal, old_key }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AK: &str = "SCWABCDEFGHJK1234567";

    #[test]
    fn ids_are_checked_before_they_go_into_a_url() {
        assert!(is_access_key(AK));
        for bad in [
            "",
            "SCW",
            "scwABCDEFGHJK1234567",
            "SCWABCDEFGHJK123456",
            "SCWABCDEFGHJK12345678",
            "SCWABCDEFGHJK123456/",
            "SCWABCDEFGHJK12345..",
        ] {
            assert!(!is_access_key(bad), "{bad:?}");
        }
        assert!(is_uuid("4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a20"));
        assert!(is_uuid("4B0E5F3A-9C2D-4E71-8A6B-1D3F5C7E9A20"));
        for bad in [
            "",
            "../users/x",
            "4b0e5f3a-9c2d-4e71-8a6b-1d3f5c7e9a2/",
            "4b0e5f3a9c2d4e718a6b1d3f5c7e9a20xxxx",
        ] {
            assert!(!is_uuid(bad), "{bad:?}");
        }
    }

    #[test]
    fn each_run_is_named_for_the_machine_and_the_time() {
        let n = Names::new("Mac", 1_796_550_060);
        assert_eq!(n.application, "Sovatela Mac 2026-12-06 0941 UTC");
        assert_eq!(n.policy, "Sovatela AI models only Mac 2026-12-06 0941 UTC");
        assert_eq!(n.expires_at, "2027-12-06T09:41:00Z");
        assert_eq!(n.expires_on, "2027-12-06");
        assert!(Names::new("Windows", 1_796_550_060).policy.len() <= 64);
        assert_eq!(utc_stamp(0), "1970-01-01 0000");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29 0000");
        assert_eq!(utc_stamp(4_107_542_399), "2100-02-28 2359");
    }

    fn info(kind: &str, description: &str) -> KeyInfo {
        KeyInfo {
            access_key: AK.into(),
            description: description.into(),
            created_at: "2026-03-04T05:06:07Z".into(),
            bearer_kind: kind.into(),
            bearer_name: "owner@example.com".into(),
            organization_id: "11111111-2222-4333-8444-555555555555".into(),
        }
    }

    #[test]
    fn the_dialogs_name_every_change() {
        let names = Names::new("Mac", 1_796_550_060);
        let d = make_dialog(&info("user", ""), false, &names);
        for part in [
            names.application.as_str(),
            names.policy.as_str(),
            PERMISSION_SET,
            "all Projects",
            "a key for that application",
            "The new key works until 2027-12-06",
            AK,
            "deletes what it made",
        ] {
            assert!(d.message.contains(part), "{part}: {}", d.message);
        }
        assert!(make_dialog(&info("user", ""), true, &names)
            .message
            .contains("one for the terminal"));
        let d = delete_dialog(&info("user", "laptop CLI"));
        for part in [
            AK,
            "laptop CLI",
            "2026-03-04",
            "the user owner@example.com",
            "scw command",
            "can't be undone",
        ] {
            assert!(d.message.contains(part), "{part}: {}", d.message);
        }
        assert!(delete_dialog(&info("application", " "))
            .message
            .contains("Description: (none)"));
        assert!(delete_dialog(&info("application", ""))
            .message
            .contains("the application owner@example.com"));
        let long = "x".repeat(1000);
        assert!(delete_dialog(&info("user", &long)).message.len() < 800);
    }

    // wiremock is a non-Windows dev-dependency (see lib.rs); the behaviour
    // under test is OS-independent.
    #[cfg(not(target_os = "windows"))]
    mod against_a_fake_scaleway {
        use super::*;
        use std::sync::{Arc, Mutex};
        use wiremock::matchers::{body_json, header, method, path};
        use wiremock::{Mock, MockServer, Request, ResponseTemplate};

        const SECRET: &str = "aaaaaaaa-0000-4000-8000-000000000001";
        const NEW_SECRET: &str = "bbbbbbbb-0000-4000-8000-000000000002";
        const TERM_SECRET: &str = "cccccccc-0000-4000-8000-000000000003";
        const NEW_AK: &str = "SCWNEWKEY00000000001";
        const TERM_AK: &str = "SCWNEWKEY00000000002";
        const ORG: &str = "11111111-2222-4333-8444-555555555555";
        const USER: &str = "22222222-3333-4444-8555-666666666666";
        const APP: &str = "33333333-4444-4555-8666-777777777777";
        const POLICY: &str = "44444444-5555-4666-8777-888888888888";

        fn setup_names() -> Names {
            Names::new("Mac", 1_796_550_060)
        }

        fn quick() -> Timing {
            Timing {
                attempts: 3,
                interval: Duration::from_millis(1),
            }
        }

        fn ok(v: Value) -> ResponseTemplate {
            ResponseTemplate::new(200).set_body_json(v)
        }

        /// A Scaleway where every step succeeds. `models` answers the new
        /// key's model check; after the pasted key is deleted, looking it up
        /// with its own secret is refused.
        async fn scaleway(models: u16) -> MockServer {
            let s = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path(format!("/iam/v1alpha1/api-keys/{AK}")))
                .and(header("X-Auth-Token", SECRET))
                .respond_with(ok(json!({"access_key": AK, "user_id": USER, "description": "laptop", "created_at": "2025-01-02T03:04:05Z", "secret_key": null})))
                .up_to_n_times(1)
                .with_priority(1)
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(path(format!("/iam/v1alpha1/api-keys/{AK}")))
                .respond_with(ResponseTemplate::new(401))
                .with_priority(2)
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(path(format!("/iam/v1alpha1/users/{USER}")))
                .respond_with(ok(
                    json!({"id": USER, "email": "owner@example.com", "organization_id": ORG}),
                ))
                .mount(&s)
                .await;
            Mock::given(method("POST"))
                .and(path("/iam/v1alpha1/applications"))
                .respond_with(ok(json!({"id": APP, "organization_id": ORG})))
                .mount(&s)
                .await;
            Mock::given(method("POST"))
                .and(path("/iam/v1alpha1/policies"))
                .respond_with(ok(json!({"id": POLICY})))
                .mount(&s)
                .await;
            Mock::given(method("POST"))
                .and(path("/iam/v1alpha1/api-keys"))
                .and(body_json(
                    json!({"application_id": APP, "description": CHAT_KEY_DESCRIPTION, "expires_at": setup_names().expires_at}),
                ))
                .respond_with(ok(json!({"access_key": NEW_AK, "secret_key": NEW_SECRET})))
                .mount(&s)
                .await;
            Mock::given(method("POST"))
                .and(path("/iam/v1alpha1/api-keys"))
                .and(body_json(
                    json!({"application_id": APP, "description": TERMINAL_KEY_DESCRIPTION, "expires_at": setup_names().expires_at}),
                ))
                .respond_with(ok(
                    json!({"access_key": TERM_AK, "secret_key": TERM_SECRET}),
                ))
                .mount(&s)
                .await;
            Mock::given(method("DELETE"))
                .respond_with(ResponseTemplate::new(204))
                .with_priority(5)
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(path("/v1/models"))
                .and(header(
                    "Authorization",
                    format!("Bearer {NEW_SECRET}").as_str(),
                ))
                .respond_with(ResponseTemplate::new(models))
                .mount(&s)
                .await;
            s
        }

        struct Run {
            outcome: Outcome,
            dialogs: Vec<String>,
            stored: Option<(String, Option<String>)>,
            requests: Vec<String>,
        }

        async fn run_with(
            s: &MockServer,
            access_key: &str,
            terminal: bool,
            answers: &[bool],
            store_ok: bool,
        ) -> Run {
            let client = reqwest::Client::new();
            let models = format!("{}/v1", s.uri());
            let setup = Setup {
                client: &client,
                iam_base: &s.uri(),
                models_base: &models,
                policy_wait: quick(),
                revoke_wait: quick(),
                names: setup_names(),
            };
            let dialogs = Arc::new(Mutex::new(Vec::new()));
            let mut answers = answers.iter().copied();
            let seen = dialogs.clone();
            let mut stored = None;
            let outcome = run(
                &setup,
                SECRET,
                access_key,
                terminal,
                |d: Dialog| {
                    seen.lock().unwrap().push(d.title.clone());
                    let yes = answers.next().expect("an unexpected dialog");
                    async move { yes }
                },
                |chat: &NewKey, term: Option<&NewKey>| {
                    stored = Some((chat.secret.to_string(), term.map(|t| t.secret.to_string())));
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
                .collect();
            let dialogs = dialogs.lock().unwrap().clone();
            // Nothing that reaches the interface carries a secret.
            let shown = serde_json::to_string(&outcome).unwrap();
            for secret in [SECRET, NEW_SECRET, TERM_SECRET] {
                assert!(!shown.contains(secret), "{shown}");
            }
            Run {
                outcome,
                dialogs,
                stored,
                requests,
            }
        }

        fn made(s: &[&str]) -> Vec<String> {
            s.iter().map(|x| x.to_string()).collect()
        }

        #[tokio::test]
        async fn the_whole_setup_makes_a_models_only_key_and_deletes_the_pasted_one() {
            let s = scaleway(200).await;
            let r = run_with(&s, AK, false, &[true, true], true).await;
            assert_eq!(
                r.outcome,
                Outcome::Made {
                    terminal: false,
                    old_key: OldKey::Deleted
                }
            );
            assert_eq!(
                r.dialogs,
                [
                    "Make a key for the AI models only?",
                    "Delete the key you pasted?"
                ]
            );
            assert_eq!(r.stored, Some((NEW_SECRET.to_string(), None)));
            assert_eq!(
                r.requests,
                made(&[
                    &format!("GET /iam/v1alpha1/api-keys/{AK}"),
                    &format!("GET /iam/v1alpha1/users/{USER}"),
                    "POST /iam/v1alpha1/applications",
                    "POST /iam/v1alpha1/policies",
                    "POST /iam/v1alpha1/api-keys",
                    "GET /v1/models",
                    &format!("DELETE /iam/v1alpha1/api-keys/{AK}"),
                    &format!("GET /iam/v1alpha1/api-keys/{AK}"),
                ])
            );
            // The policy grants the models and nothing else, in all Projects.
            let reqs = s.received_requests().await.unwrap();
            let policy: Value = reqs
                .iter()
                .find(|r| r.url.path() == "/iam/v1alpha1/policies")
                .unwrap()
                .body_json()
                .unwrap();
            assert_eq!(
                policy,
                json!({
                    "name": setup_names().policy, "description": DESCRIPTION, "organization_id": ORG, "tags": [TAG],
                    "application_id": APP,
                    "rules": [{"permission_set_names": [PERMISSION_SET], "organization_id": ORG}],
                })
            );
            let app: Value = reqs
                .iter()
                .find(|r| r.url.path() == "/iam/v1alpha1/applications")
                .unwrap()
                .body_json()
                .unwrap();
            assert_eq!(
                app,
                json!({"name": setup_names().application, "organization_id": ORG, "description": DESCRIPTION, "tags": [TAG]})
            );
            // The pasted secret went to the account API only.
            for r in &reqs {
                let to_models = r.url.path().starts_with("/v1/");
                assert_eq!(
                    r.headers.get("X-Auth-Token").is_some(),
                    !to_models,
                    "{}",
                    r.url
                );
                if to_models {
                    assert_eq!(
                        r.headers.get("Authorization").unwrap(),
                        &format!("Bearer {NEW_SECRET}")
                    );
                }
            }
        }

        #[tokio::test]
        async fn the_terminal_can_get_its_own_key() {
            let s = scaleway(200).await;
            let r = run_with(&s, AK, true, &[true, false], true).await;
            assert_eq!(
                r.outcome,
                Outcome::Made {
                    terminal: true,
                    old_key: OldKey::Kept
                }
            );
            assert_eq!(
                r.stored,
                Some((NEW_SECRET.to_string(), Some(TERM_SECRET.to_string())))
            );
            assert_eq!(
                r.requests
                    .iter()
                    .filter(|q| *q == "POST /iam/v1alpha1/api-keys")
                    .count(),
                2
            );
            assert!(
                !r.requests.iter().any(|q| q.starts_with("DELETE")),
                "{:?}",
                r.requests
            );
        }

        #[tokio::test]
        async fn an_application_s_key_is_looked_up_through_its_application() {
            let s = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path(format!("/iam/v1alpha1/api-keys/{AK}")))
                .respond_with(ok(json!({"access_key": AK, "application_id": APP, "description": "", "created_at": "2025-01-02T03:04:05Z"})))
                .mount(&s)
                .await;
            Mock::given(method("GET"))
                .and(path(format!("/iam/v1alpha1/applications/{APP}")))
                .respond_with(ok(json!({"id": APP, "name": "ci", "organization_id": ORG})))
                .mount(&s)
                .await;
            let client = reqwest::Client::new();
            let iam = Iam {
                client: &client,
                base: &s.uri(),
                secret: SECRET,
            };
            let i = iam.look_up(AK).await.unwrap();
            assert_eq!(
                (
                    i.bearer_kind.as_str(),
                    i.bearer_name.as_str(),
                    i.organization_id.as_str()
                ),
                ("application", "ci", ORG)
            );
        }

        #[tokio::test]
        async fn nothing_is_made_when_the_look_up_or_the_first_dialog_says_no() {
            for (status, says) in [
                (401, "didn't accept"),
                (403, "right kind of key"),
                (404, "no key with that Access Key ID"),
            ] {
                let s = MockServer::start().await;
                Mock::given(method("GET"))
                    .respond_with(ResponseTemplate::new(status))
                    .mount(&s)
                    .await;
                let r = run_with(&s, AK, false, &[], true).await;
                match &r.outcome {
                    Outcome::Failed { message, leftovers } => {
                        assert!(message.contains(says), "{status}: {message}");
                        assert!(leftovers.is_empty());
                    }
                    o => panic!("{status}: {o:?}"),
                }
                assert!(
                    r.requests.iter().all(|q| q.starts_with("GET")),
                    "{:?}",
                    r.requests
                );
            }
            let s = MockServer::start().await;
            let r = run_with(&s, "SCW-not-an-id", false, &[], true).await;
            assert!(matches!(r.outcome, Outcome::Failed { .. }));
            assert!(
                r.requests.is_empty(),
                "a malformed id was sent: {:?}",
                r.requests
            );

            let s = scaleway(200).await;
            let r = run_with(&s, AK, false, &[false], true).await;
            assert_eq!(r.outcome, Outcome::Cancelled);
            assert!(
                r.requests.iter().all(|q| q.starts_with("GET")),
                "{:?}",
                r.requests
            );
            assert_eq!(r.stored, None);
        }

        #[tokio::test]
        async fn a_failure_part_way_deletes_what_was_made() {
            // The policy is refused, with a body that (like a key response)
            // holds a secret: only Scaleway's message may reach ours.
            let s = scaleway(200).await;
            Mock::given(method("POST"))
                .and(path("/iam/v1alpha1/policies"))
                .respond_with(
                    ResponseTemplate::new(500).set_body_json(
                        json!({"message": "quota reached", "secret_key": NEW_SECRET}),
                    ),
                )
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, AK, false, &[true], true).await;
            match &r.outcome {
                Outcome::Failed { message, leftovers } => {
                    assert!(
                        message.contains("Scaleway answered 500: quota reached"),
                        "{message}"
                    );
                    assert!(leftovers.is_empty(), "{leftovers:?}");
                }
                o => panic!("{o:?}"),
            }
            assert_eq!(
                r.requests.last().unwrap(),
                &format!("DELETE /iam/v1alpha1/applications/{APP}")
            );
            assert_eq!(r.stored, None);
        }

        #[tokio::test]
        async fn a_key_that_never_reaches_the_models_is_not_kept() {
            let s = scaleway(403).await;
            let r = run_with(&s, AK, true, &[true], true).await;
            assert!(
                matches!(&r.outcome, Outcome::Failed { message, leftovers } if message.contains("in time") && leftovers.is_empty()),
                "{:?}",
                r.outcome
            );
            assert_eq!(
                r.requests.iter().filter(|q| *q == "GET /v1/models").count(),
                3
            );
            assert_eq!(r.stored, None);
            // Newest first: both keys, then the policy, then the application.
            let deletes: Vec<_> = r
                .requests
                .iter()
                .filter(|q| q.starts_with("DELETE"))
                .cloned()
                .collect();
            assert_eq!(
                deletes,
                made(&[
                    &format!("DELETE /iam/v1alpha1/api-keys/{TERM_AK}"),
                    &format!("DELETE /iam/v1alpha1/api-keys/{NEW_AK}"),
                    &format!("DELETE /iam/v1alpha1/policies/{POLICY}"),
                    &format!("DELETE /iam/v1alpha1/applications/{APP}"),
                ])
            );
        }

        #[tokio::test]
        async fn a_policy_that_applies_late_is_waited_for() {
            let s = scaleway(200).await;
            Mock::given(method("GET"))
                .and(path("/v1/models"))
                .respond_with(ResponseTemplate::new(403))
                .up_to_n_times(2)
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, AK, false, &[true, false], true).await;
            assert_eq!(
                r.outcome,
                Outcome::Made {
                    terminal: false,
                    old_key: OldKey::Kept
                }
            );
            assert_eq!(
                r.requests.iter().filter(|q| *q == "GET /v1/models").count(),
                3
            );
        }

        #[tokio::test]
        async fn what_cannot_be_undone_is_named() {
            let s = scaleway(403).await;
            Mock::given(method("DELETE"))
                .and(path(format!("/iam/v1alpha1/applications/{APP}")))
                .respond_with(ResponseTemplate::new(500))
                .with_priority(1)
                .mount(&s)
                .await;
            Mock::given(method("DELETE"))
                .and(path(format!("/iam/v1alpha1/policies/{POLICY}")))
                .respond_with(ResponseTemplate::new(404))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, AK, false, &[true], true).await;
            match r.outcome {
                Outcome::Failed { leftovers, .. } => assert_eq!(
                    leftovers,
                    vec![Leftover {
                        kind: "application".into(),
                        id: APP.into(),
                        console: "https://console.scaleway.com/iam/applications".into(),
                    }]
                ),
                o => panic!("{o:?}"),
            }
        }

        #[tokio::test]
        async fn a_key_that_cannot_be_stored_is_not_left_in_the_account() {
            let s = scaleway(200).await;
            let r = run_with(&s, AK, false, &[true], false).await;
            assert!(
                matches!(&r.outcome, Outcome::Failed { message, .. } if message.contains("the keychain said no")),
                "{:?}",
                r.outcome
            );
            assert!(r
                .requests
                .contains(&format!("DELETE /iam/v1alpha1/api-keys/{NEW_AK}")));
            assert!(!r
                .requests
                .contains(&format!("DELETE /iam/v1alpha1/api-keys/{AK}")));
        }

        #[tokio::test]
        async fn a_refused_deletion_is_reported() {
            let s = scaleway(200).await;
            Mock::given(method("DELETE"))
                .and(path(format!("/iam/v1alpha1/api-keys/{AK}")))
                .respond_with(ResponseTemplate::new(403))
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, AK, false, &[true, true], true).await;
            assert!(
                matches!(
                    &r.outcome,
                    Outcome::Made {
                        old_key: OldKey::NotDeleted { .. },
                        ..
                    }
                ),
                "{:?}",
                r.outcome
            );
            assert_eq!(r.stored, Some((NEW_SECRET.to_string(), None)));
        }

        #[tokio::test]
        async fn deleting_another_key_than_the_pasted_one_is_reported() {
            let s = scaleway(200).await;
            // The pasted secret still works, and the id it was given is gone:
            // the id named another key.
            Mock::given(method("GET"))
                .and(path(format!("/iam/v1alpha1/api-keys/{AK}")))
                .respond_with(ResponseTemplate::new(404))
                // After the one look-up (also priority 1, mounted first).
                .with_priority(1)
                .mount(&s)
                .await;
            let r = run_with(&s, AK, false, &[true, true], true).await;
            assert_eq!(
                r.outcome,
                Outcome::Made {
                    terminal: false,
                    old_key: OldKey::StillWorks
                }
            );
        }
    }
}
