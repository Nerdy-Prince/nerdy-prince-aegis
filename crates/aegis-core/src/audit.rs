//! Append-only, hash-chained audit journal.
//!
//! Every entry hashes a canonical, versioned payload that includes the previous hash.
//! The result is tamper-evident: editing or reordering a line breaks the chain, and the
//! store refuses further appends rather than overwriting evidence.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;
use uuid::Uuid;

use crate::error::CoreError;

/// Hash used by the first entry in a journal.
pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Maximum characters allowed in an audit message.
pub const MAX_MESSAGE_CHARS: usize = 280;

/// Maximum characters allowed in an audit detail field.
pub const MAX_DETAIL_CHARS: usize = 2_000;

/// Maximum entries kept in memory; older entries remain on disk.
const MAX_IN_MEMORY: usize = 5_000;

/// Canonical payload version. Bump only with a migration plan.
const CANONICAL_VERSION: &str = "aegis.audit.v1";

/// Unit separator used in the canonical payload; cannot appear in validated text.
const SEP: char = '\u{1f}';

/// Category of an audit entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AuditKind {
    /// Application boot.
    SystemBoot,
    /// A verification run completed.
    VerificationRun,
    /// The shield was armed.
    ShieldArmed,
    /// The shield was disarmed.
    ShieldDisarmed,
    /// Settings were changed.
    SettingsUpdated,
    /// A locked permission was requested.
    PermissionDenied,
    /// Demo-only interaction.
    Demo,
    /// Local journal or shell diagnostics.
    Diagnostics,
}

impl AuditKind {
    /// Stable wire representation used inside the hash payload.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SystemBoot => "system_boot",
            Self::VerificationRun => "verification_run",
            Self::ShieldArmed => "shield_armed",
            Self::ShieldDisarmed => "shield_disarmed",
            Self::SettingsUpdated => "settings_updated",
            Self::PermissionDenied => "permission_denied",
            Self::Demo => "demo",
            Self::Diagnostics => "diagnostics",
        }
    }
}

/// Visual importance of an audit entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AuditSeverity {
    /// Routine information.
    Info,
    /// Worth noticing.
    Notice,
    /// A positive verified outcome.
    Verified,
    /// Something needs attention.
    Alert,
}

impl AuditSeverity {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Notice => "notice",
            Self::Verified => "verified",
            Self::Alert => "alert",
        }
    }
}

/// Who caused the entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AuditActor {
    /// A person using the app.
    User,
    /// The Aegis shell itself.
    System,
    /// A demo-only flow.
    Demo,
}

impl AuditActor {
    const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::System => "system",
            Self::Demo => "demo",
        }
    }
}

/// A persisted, hash-chained audit entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuditEntry {
    /// Monotonic sequence number starting at 1.
    pub seq: u32,
    /// Random identifier for UI keys.
    pub id: String,
    /// RFC 3339 UTC timestamp with millisecond precision.
    pub at: String,
    /// Category.
    pub kind: AuditKind,
    /// Visual importance.
    pub severity: AuditSeverity,
    /// Actor.
    pub actor: AuditActor,
    /// Short, validated message.
    pub message: String,
    /// Optional validated context.
    pub detail: Option<String>,
    /// True when the entry describes a simulated effect.
    pub simulated: bool,
    /// Hash of the previous entry (`GENESIS_HASH` for the first).
    pub prev_hash: String,
    /// SHA-256 of the canonical payload.
    pub hash: String,
}

impl AuditEntry {
    /// Recompute the hash from the entry's current fields.
    #[must_use]
    pub fn compute_hash(&self) -> String {
        let payload = format!(
            "{CANONICAL_VERSION}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}",
            self.seq,
            self.id,
            self.at,
            self.kind.as_str(),
            self.severity.as_str(),
            self.actor.as_str(),
            self.message,
            self.detail.as_deref().unwrap_or(""),
            u8::from(self.simulated),
            self.prev_hash,
        );
        sha256_hex(payload.as_bytes())
    }

    /// Check that the stored hash still matches the fields.
    #[must_use]
    pub fn has_valid_hash(&self) -> bool {
        self.hash == self.compute_hash()
    }
}

/// The validated input accepted from the shell or feature adapters.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewAuditEvent {
    /// Category.
    pub kind: AuditKind,
    /// Visual importance.
    pub severity: AuditSeverity,
    /// Actor.
    pub actor: AuditActor,
    /// Short message (3–280 characters).
    pub message: String,
    /// Optional context (up to 2,000 characters).
    pub detail: Option<String>,
    /// True when the effect is simulated.
    pub simulated: bool,
}

impl NewAuditEvent {
    /// Validate, normalise whitespace, and reject spoofing-oriented characters.
    pub fn validate(mut self) -> Result<Self, CoreError> {
        self.message = normalize(&self.message);
        self.detail = self
            .detail
            .as_deref()
            .map(normalize)
            .filter(|d| !d.is_empty());

        validate_text(&self.message, "message", 3, MAX_MESSAGE_CHARS, false)?;
        if let Some(detail) = &self.detail {
            validate_text(detail, "detail", 1, MAX_DETAIL_CHARS, true)?;
        }
        Ok(self)
    }
}

/// Aggregate audit state shown on the dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AuditSummary {
    /// Number of valid entries.
    pub count: u32,
    /// Whether the on-disk chain verified at load time.
    pub chain_valid: bool,
    /// Head hash (full; the UI shortens it for display).
    pub head: String,
}

/// In-memory handle around the append-only journal.
#[derive(Debug)]
pub struct AuditStore {
    path: PathBuf,
    entries: Vec<AuditEntry>,
    next_seq: u32,
    last_hash: String,
    chain_valid: bool,
}

impl AuditStore {
    /// Open (or create) a journal at `path` and verify its chain.
    ///
    /// A broken chain is not an error here: the store opens in a frozen state so the UI
    /// can show the failure, while [`AuditStore::append`] refuses to write.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, CoreError> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| CoreError::storage("create audit directory", error))?;
        }

        let mut store = Self {
            path,
            entries: Vec::new(),
            next_seq: 1,
            last_hash: GENESIS_HASH.to_owned(),
            chain_valid: true,
        };

        if !store.path.exists() {
            return Ok(store);
        }

        let raw = fs::read_to_string(&store.path)
            .map_err(|error| CoreError::storage("read audit journal", error))?;

        let mut previous = GENESIS_HASH.to_owned();
        let mut expected_seq = 1_u32;
        for line in raw.lines() {
            if line.trim().is_empty() {
                continue;
            }

            let entry: AuditEntry = match serde_json::from_str(line) {
                Ok(entry) => entry,
                Err(_) => {
                    store.chain_valid = false;
                    break;
                }
            };

            let valid =
                entry.seq == expected_seq && entry.prev_hash == previous && entry.has_valid_hash();
            if !valid {
                store.chain_valid = false;
                break;
            }

            previous = entry.hash.clone();
            store.last_hash = previous.clone();
            store.next_seq = entry.seq.saturating_add(1);
            store.entries.push(entry);
            expected_seq = expected_seq.saturating_add(1);
        }

        if !store.chain_valid {
            store.next_seq = store
                .entries
                .last()
                .map_or(1, |entry| entry.seq.saturating_add(1));
        }

        trim_memory(&mut store.entries);
        Ok(store)
    }

    /// Append a line only after successful validation and persistence.
    pub fn append(&mut self, event: NewAuditEvent) -> Result<AuditEntry, CoreError> {
        if !self.chain_valid {
            return Err(CoreError::ChainBroken(
                "journal is frozen after a failed integrity check".to_owned(),
            ));
        }

        let event = event.validate()?;
        let mut entry = AuditEntry {
            seq: self.next_seq,
            id: Uuid::new_v4().to_string(),
            at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
            kind: event.kind,
            severity: event.severity,
            actor: event.actor,
            message: event.message,
            detail: event.detail,
            simulated: event.simulated,
            prev_hash: self.last_hash.clone(),
            hash: String::new(),
        };
        entry.hash = entry.compute_hash();

        self.persist(&entry)?;

        self.last_hash.clone_from(&entry.hash);
        self.next_seq = self.next_seq.saturating_add(1);
        self.entries.push(entry.clone());
        if self.entries.len() > MAX_IN_MEMORY {
            let overflow = self.entries.len() - MAX_IN_MEMORY;
            self.entries.drain(0..overflow);
        }

        Ok(entry)
    }

    /// Seed a brand-new journal with starter entries. No-op when entries exist.
    pub fn seed_if_empty(&mut self, events: Vec<NewAuditEvent>) -> Result<(), CoreError> {
        if !self.entries.is_empty() {
            return Ok(());
        }
        for event in events {
            self.append(event)?;
        }
        Ok(())
    }

    /// Return the newest `limit` entries (newest first).
    #[must_use]
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        self.entries
            .iter()
            .rev()
            .take(limit.clamp(1, 500))
            .cloned()
            .collect()
    }

    /// Whether the journal verified at load time.
    #[must_use]
    pub const fn chain_valid(&self) -> bool {
        self.chain_valid
    }

    /// Number of entries currently held in memory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the journal is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Current head hash.
    #[must_use]
    pub fn last_hash(&self) -> &str {
        &self.last_hash
    }

    /// Aggregate summary for the status DTO.
    #[must_use]
    pub fn summary(&self) -> AuditSummary {
        AuditSummary {
            count: u32::try_from(self.entries.len()).unwrap_or(u32::MAX),
            chain_valid: self.chain_valid,
            head: self.last_hash.clone(),
        }
    }

    fn persist(&self, entry: &AuditEntry) -> Result<(), CoreError> {
        let line = serde_json::to_string(entry)
            .map_err(|error| CoreError::storage("serialize audit entry", error))?;

        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        let mut file = options
            .open(&self.path)
            .map_err(|error| CoreError::storage("open audit journal", error))?;
        file.write_all(line.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
            .and_then(|()| file.sync_data())
            .map_err(|error| CoreError::storage("append audit entry", error))
    }
}

/// Verify a slice of entries in order.
#[must_use]
pub fn verify_chain(entries: &[AuditEntry]) -> bool {
    let mut previous = GENESIS_HASH;
    for (index, entry) in entries.iter().enumerate() {
        let expected_seq = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
        if entry.seq != expected_seq || entry.prev_hash != previous || !entry.has_valid_hash() {
            return false;
        }
        previous = &entry.hash;
    }
    true
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

fn trim_memory(entries: &mut Vec<AuditEntry>) {
    if entries.len() > MAX_IN_MEMORY {
        let overflow = entries.len() - MAX_IN_MEMORY;
        entries.drain(0..overflow);
    }
}

/// Collapse CRLF, trim, and reject bidi override controls that could spoof log lines.
fn normalize(value: &str) -> String {
    value.replace("\r\n", "\n").trim().to_owned()
}

fn validate_text(
    value: &str,
    field: &str,
    min_chars: usize,
    max_chars: usize,
    allow_newlines: bool,
) -> Result<(), CoreError> {
    let count = value.chars().count();
    if count < min_chars {
        return Err(CoreError::validation(format!(
            "The {field} is too short. Add at least {min_chars} characters."
        )));
    }
    if count > max_chars {
        return Err(CoreError::validation(format!(
            "The {field} is too long ({count} characters). The limit is {max_chars}."
        )));
    }

    let forbidden = value.chars().any(|character| {
        let control = character.is_control() && !(allow_newlines && character == '\n');
        let bidi = matches!(
            character,
            '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        );
        control || bidi
    });

    if forbidden {
        return Err(CoreError::validation(format!(
            "The {field} contains characters that are not allowed in the audit journal."
        )));
    }

    if !allow_newlines && value.contains('\n') {
        return Err(CoreError::validation(format!(
            "The {field} must stay on one line."
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(message: &str) -> NewAuditEvent {
        NewAuditEvent {
            kind: AuditKind::Demo,
            severity: AuditSeverity::Info,
            actor: AuditActor::Demo,
            message: message.to_owned(),
            detail: None,
            simulated: true,
        }
    }

    #[test]
    fn seeds_and_verifies_a_chain() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("audit.jsonl");

        let mut store = AuditStore::open(&path).expect("open");
        store
            .seed_if_empty(vec![event("first entry"), event("second entry")])
            .expect("seed");
        assert_eq!(store.len(), 2);
        assert!(store.chain_valid());
        assert!(verify_chain(&store.entries));

        drop(store);
        let reopened = AuditStore::open(&path).expect("reopen");
        assert_eq!(reopened.len(), 2);
        assert!(reopened.chain_valid());
        assert_eq!(reopened.last_hash(), reopened.entries[1].hash);
    }

    #[test]
    fn detects_tampering_and_freezes_appends() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("audit.jsonl");

        let mut store = AuditStore::open(&path).expect("open");
        store.append(event("original message")).expect("append");
        drop(store);

        let raw = fs::read_to_string(&path).expect("read");
        let mut value: serde_json::Value = serde_json::from_str(raw.trim()).expect("parse fixture");
        value["message"] = serde_json::Value::String("tampered message".to_owned());
        fs::write(&path, format!("{value}\n")).expect("write fixture");

        let mut store = AuditStore::open(&path).expect("open tampered");
        assert!(!store.chain_valid());
        let denied = store.append(event("must not append"));
        assert!(matches!(denied, Err(CoreError::ChainBroken(_))));
    }

    #[test]
    fn rejects_long_and_control_messages() {
        assert!(event(&"x".repeat(MAX_MESSAGE_CHARS + 1))
            .validate()
            .is_err());
        assert!(event("ok\u{1b}[31mred").validate().is_err());
        assert!(event("line\nbreak").validate().is_err());
        assert!(event("  padded  ").validate().is_ok());
        assert!(event("a normal note").validate().is_ok());
    }

    #[test]
    fn detects_reordered_entries() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("audit.jsonl");
        let mut store = AuditStore::open(&path).expect("open");
        store.append(event("one")).expect("append");
        store.append(event("two")).expect("append");
        let mut entries = store.entries.clone();
        entries.swap(0, 1);
        assert!(!verify_chain(&entries));
    }
}
