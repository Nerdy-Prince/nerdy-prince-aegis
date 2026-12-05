//! Application state and snapshot assembly.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, RwLock},
};

use aegis_core::{
    audit::{
        AuditActor, AuditEntry, AuditKind, AuditSeverity, AuditStore, AuditSummary, NewAuditEvent,
    },
    clock::{self, ClockAlignment},
    features::{self, FeatureCard},
    regions::{self, RegionProfile},
    report::{self, LeakReport},
    settings::{self, PermissionState, Settings},
    status::{HostInfo, ShieldState, ShieldStatus, SystemStatus, VaultState, VerifiedMoment},
    DEMO_BUILD,
};
use chrono::{DateTime, Offset, SecondsFormat, Utc};
use tauri::async_runtime;

use crate::error::AegisError;

/// Runtime shield state (demo only; the real engine lands with Feature 1).
#[derive(Debug, Clone)]
pub struct ShieldRuntime {
    pub state: ShieldState,
    pub since: Option<String>,
}

/// Shared state managed by Tauri.
#[derive(Clone)]
pub struct AppState {
    started_at: DateTime<Utc>,
    data_dir: PathBuf,
    audit: Arc<Mutex<AuditStore>>,
    settings: Arc<RwLock<Settings>>,
    shield: Arc<RwLock<ShieldRuntime>>,
    last_verified: Arc<RwLock<Option<VerifiedMoment>>>,
}

impl AppState {
    /// Load the journal and settings, then seed a first-run journal.
    pub fn bootstrap(data_dir: PathBuf) -> Result<Self, AegisError> {
        std::fs::create_dir_all(&data_dir)?;

        let settings_path = data_dir.join("settings.json");
        let settings = load_settings(&settings_path);
        let settings = settings.validated()?;

        let audit_path = data_dir.join("audit.jsonl");
        let mut audit = AuditStore::open(audit_path)?;
        audit.seed_if_empty(vec![
            NewAuditEvent {
                kind: AuditKind::SystemBoot,
                severity: AuditSeverity::Info,
                actor: AuditActor::System,
                message: "Aegis core started in local-only mode.".to_owned(),
                detail: None,
                simulated: false,
            },
            NewAuditEvent {
                kind: AuditKind::Diagnostics,
                severity: AuditSeverity::Verified,
                actor: AuditActor::System,
                message: "Audit journal verified and sealed with a SHA-256 hash chain.".to_owned(),
                detail: Some(
                    "Each entry carries the previous hash; edits break the chain.".to_owned(),
                ),
                simulated: false,
            },
            NewAuditEvent {
                kind: AuditKind::Demo,
                severity: AuditSeverity::Notice,
                actor: AuditActor::System,
                message: "Demo build: network checks are simulated. No network stack is linked."
                    .to_owned(),
                detail: None,
                simulated: true,
            },
        ])?;

        let verified_at = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let chain_ok = audit.chain_valid();

        Ok(Self {
            started_at: Utc::now(),
            data_dir,
            audit: Arc::new(Mutex::new(audit)),
            settings: Arc::new(RwLock::new(settings)),
            shield: Arc::new(RwLock::new(ShieldRuntime {
                state: ShieldState::Standby,
                since: None,
            })),
            last_verified: Arc::new(RwLock::new(Some(VerifiedMoment {
                at: verified_at,
                label: if chain_ok {
                    "audit chain sealed"
                } else {
                    "audit chain check failed"
                }
                .to_owned(),
            }))),
        })
    }

    /// App data directory (audit journal, settings).
    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    /// Append an audit event on a blocking thread.
    pub async fn append_audit(&self, event: NewAuditEvent) -> Result<AuditEntry, AegisError> {
        let audit = Arc::clone(&self.audit);
        async_runtime::spawn_blocking(move || {
            let mut store = audit.lock().map_err(|_| AegisError::Lock)?;
            store.append(event).map_err(AegisError::from)
        })
        .await
        .map_err(|error| AegisError::Join(error.to_string()))?
    }

    /// Read recent entries on a blocking thread.
    pub async fn recent_audit(&self, limit: usize) -> Result<Vec<AuditEntry>, AegisError> {
        let audit = Arc::clone(&self.audit);
        async_runtime::spawn_blocking(move || {
            let store = audit.lock().map_err(|_| AegisError::Lock)?;
            Ok(store.recent(limit))
        })
        .await
        .map_err(|error| AegisError::Join(error.to_string()))?
    }

    /// Current audit summary.
    pub fn audit_summary(&self) -> Result<AuditSummary, AegisError> {
        let store = self.audit.lock().map_err(|_| AegisError::Lock)?;
        Ok(store.summary())
    }

    /// Current settings clone.
    pub fn settings(&self) -> Result<Settings, AegisError> {
        let guard = self.settings.read().map_err(|_| AegisError::Lock)?;
        Ok(guard.clone())
    }

    /// Replace settings in memory (persistence is the command's job).
    pub fn set_settings(&self, next: Settings) -> Result<(), AegisError> {
        let mut guard = self.settings.write().map_err(|_| AegisError::Lock)?;
        *guard = next;
        Ok(())
    }

    /// Persist settings atomically with `0600` permissions.
    pub fn persist_settings(&self, next: &Settings) -> Result<(), AegisError> {
        let path = self.data_dir().join("settings.json");
        let temporary = self.data_dir().join("settings.json.tmp");
        let encoded = serde_json::to_string_pretty(next)
            .map_err(|error| AegisError::Storage(error.to_string()))?;

        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        use std::io::Write;
        let mut file = options
            .open(&temporary)
            .map_err(|error| AegisError::Storage(error.to_string()))?;
        file.write_all(encoded.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| AegisError::Storage(error.to_string()))?;
        std::fs::rename(&temporary, &path)
            .map_err(|error| AegisError::Storage(error.to_string()))?;

        Ok(())
    }

    /// Current shield status.
    pub fn shield_status(&self) -> Result<ShieldStatus, AegisError> {
        let guard = self.shield.read().map_err(|_| AegisError::Lock)?;
        Ok(ShieldStatus {
            state: guard.state,
            simulated: true,
            since: guard.since.clone(),
        })
    }

    /// Mark the shield state and return the fresh status. Audit first.
    pub fn set_shield(&self, state: ShieldState) -> Result<ShieldStatus, AegisError> {
        let mut guard = self.shield.write().map_err(|_| AegisError::Lock)?;
        if guard.state != state {
            guard.state = state;
            guard.since = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true));
        }
        Ok(ShieldStatus {
            state: guard.state,
            simulated: true,
            since: guard.since.clone(),
        })
    }

    /// Record a verified moment for the status strip.
    pub fn mark_verified(&self, label: &str) -> Result<(), AegisError> {
        let mut guard = self.last_verified.write().map_err(|_| AegisError::Lock)?;
        *guard = Some(VerifiedMoment {
            at: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
            label: label.to_owned(),
        });
        Ok(())
    }

    /// Build the complete dashboard snapshot.
    pub fn snapshot(&self) -> Result<SystemStatus, AegisError> {
        let settings = self.settings()?;
        let region = regions::find(&settings.target_region)
            .or_else(|| regions::find(regions::DEFAULT_REGION))
            .ok_or_else(|| AegisError::internal("default region is missing"))?;

        let local_offset = chrono::Local::now().offset().fix().local_minus_utc() / 60;
        let clock =
            clock::compute(local_offset, &region.timezone, Utc::now()).unwrap_or(ClockAlignment {
                local_offset_minutes: local_offset,
                target_offset_minutes: 0,
                offset_delta_minutes: 0,
                aligned: false,
                drift_measured: false,
            });

        let audit = self.audit_summary()?;
        let shield = self.shield_status()?;
        let last_verified = self
            .last_verified
            .read()
            .map_err(|_| AegisError::Lock)?
            .clone();

        let uptime = (Utc::now() - self.started_at)
            .num_seconds()
            .clamp(0, i64::from(u32::MAX));

        Ok(SystemStatus {
            app_version: aegis_core::APP_VERSION.to_owned(),
            channel: if cfg!(debug_assertions) {
                "dev"
            } else {
                "release"
            }
            .to_owned(),
            demo_build: DEMO_BUILD,
            local_only: true,
            vault: VaultState::NotProvisioned,
            audit,
            shield,
            target: region,
            clock,
            last_verified,
            uptime_seconds: u32::try_from(uptime).unwrap_or(0),
            permissions: settings::permissions(settings.allow_network),
            features: features::registry(),
            host: detect_host(),
        })
    }

    /// Simulated report bound to the current region and shield state.
    pub fn leak_report(&self, armed: bool) -> Result<LeakReport, AegisError> {
        let settings = self.settings()?;
        let region = regions::find(&settings.target_region)
            .or_else(|| regions::find(regions::DEFAULT_REGION))
            .ok_or_else(|| AegisError::internal("default region is missing"))?;
        Ok(report::simulated_preview(&region, armed))
    }

    /// Region list for the selector.
    pub fn region_profiles(&self) -> Vec<RegionProfile> {
        regions::all()
    }

    /// Permission envelope.
    pub fn permissions(&self) -> Vec<PermissionState> {
        settings::permissions(self.settings().map(|s| s.allow_network).unwrap_or(false))
    }

    /// Feature card registry.
    pub fn feature_cards(&self) -> Vec<FeatureCard> {
        features::registry()
    }
}

fn load_settings(path: &PathBuf) -> Settings {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Settings::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Detect basic host facts (best effort).
fn detect_host() -> HostInfo {
    HostInfo {
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        total_memory_mb: 0,
        cpu_cores: std::thread::available_parallelism()
            .map(|value| u32::try_from(value.get()).unwrap_or(0))
            .unwrap_or(0),
    }
}
