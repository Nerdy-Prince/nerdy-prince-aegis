//! Proxy profiles: what the user wants to route through.
//!
//! Aegis does not ship a tunnel engine; it configures *your* proxy/tunnel and then
//! verifies that it actually holds. The profile is pure data with validation, so the
//! same value can be used for a reachability probe and for applying a system proxy.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::CoreError;

/// Proxy protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProxyKind {
    /// SOCKS5 (`socks5://`).
    Socks5,
    /// HTTP CONNECT proxy (`http://`).
    Http,
    /// TLS CONNECT proxy (`https://`).
    Https,
}

impl ProxyKind {
    /// Stable wire/URI scheme.
    #[must_use]
    pub const fn scheme(self) -> &'static str {
        match self {
            Self::Socks5 => "socks5",
            Self::Http => "http",
            Self::Https => "https",
        }
    }

    /// Human label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Socks5 => "SOCKS5",
            Self::Http => "HTTP",
            Self::Https => "HTTPS",
        }
    }

    /// Conventional default port.
    #[must_use]
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Socks5 => 1080,
            Self::Http | Self::Https => 8080,
        }
    }

    /// Whether this kind is a SOCKS5 proxy.
    #[must_use]
    pub const fn is_socks(self) -> bool {
        matches!(self, Self::Socks5)
    }
}

/// A configured proxy endpoint. Passwords are never logged or displayed in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProxyProfile {
    /// Friendly name shown in the UI.
    pub label: String,
    /// Protocol.
    pub kind: ProxyKind,
    /// Host or IP address.
    pub host: String,
    /// Port.
    pub port: u16,
    /// Optional username.
    pub username: Option<String>,
    /// Optional password (kept only in memory / encrypted at rest later).
    pub password: Option<String>,
    /// Exclude loopback/private ranges from the proxy.
    pub bypass_local: bool,
}

impl Default for ProxyProfile {
    fn default() -> Self {
        Self {
            label: "Local tunnel".to_owned(),
            kind: ProxyKind::Socks5,
            host: "127.0.0.1".to_owned(),
            port: 1080,
            username: None,
            password: None,
            bypass_local: true,
        }
    }
}

impl ProxyProfile {
    /// `host:port` endpoint string.
    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// URI without credentials, safe for logs.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("{}://{}", self.kind.scheme(), self.endpoint())
    }

    /// URI with credentials for a client library. Never log this.
    #[must_use]
    pub fn uri_with_auth(&self) -> String {
        match (&self.username, &self.password) {
            (Some(user), Some(pass)) if !user.is_empty() => format!(
                "{}://{}:{}@{}",
                self.kind.scheme(),
                user,
                pass,
                self.endpoint()
            ),
            (Some(user), None) if !user.is_empty() => {
                format!("{}://{}@{}", self.kind.scheme(), user, self.endpoint())
            }
            _ => self.uri(),
        }
    }

    /// Validate host/port and credential sanity.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::Validation`] with a user-facing explanation.
    pub fn validated(&self) -> Result<(), CoreError> {
        let host = self.host.trim();
        if host.is_empty() {
            return Err(CoreError::validation("Enter the proxy host or IP address."));
        }
        if host.len() > 253 {
            return Err(CoreError::validation("That host name is too long."));
        }
        let bad_host = host.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '@' | '?' | '#')
        });
        if bad_host {
            return Err(CoreError::validation(
                "The host contains characters that are not allowed.",
            ));
        }
        if self.port == 0 {
            return Err(CoreError::validation(
                "The port must be between 1 and 65535.",
            ));
        }
        if let Some(password) = &self.password {
            if password.chars().any(char::is_control) {
                return Err(CoreError::validation(
                    "The proxy password contains control characters.",
                ));
            }
            if password.len() > 512 {
                return Err(CoreError::validation("The proxy password is too long."));
            }
        }
        if let Some(username) = &self.username {
            if username.len() > 256 || username.chars().any(char::is_control) {
                return Err(CoreError::validation("The proxy username is not valid."));
            }
        }
        Ok(())
    }

    /// Whether any credentials are configured.
    #[must_use]
    pub fn has_auth(&self) -> bool {
        self.username
            .as_deref()
            .is_some_and(|value| !value.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let profile = ProxyProfile::default();
        assert!(profile.validated().is_ok());
        assert_eq!(profile.endpoint(), "127.0.0.1:1080");
        assert_eq!(profile.uri(), "socks5://127.0.0.1:1080");
    }

    #[test]
    fn rejects_bad_hosts_and_ports() {
        let mut profile = ProxyProfile {
            host: "   ".to_owned(),
            ..Default::default()
        };
        assert!(profile.validated().is_err());

        profile.host = "good.example".to_owned();
        profile.port = 0;
        assert!(profile.validated().is_err());

        profile.port = 1080;
        profile.host = "bad host".to_owned();
        assert!(profile.validated().is_err());
    }

    #[test]
    fn builds_authorised_uri() {
        let profile = ProxyProfile {
            username: Some("user".to_owned()),
            password: Some("pw".to_owned()),
            ..Default::default()
        };
        assert_eq!(profile.uri_with_auth(), "socks5://user:pw@127.0.0.1:1080");
        assert!(profile.has_auth());
        assert!(!profile.uri().contains("pw"));
    }
}
