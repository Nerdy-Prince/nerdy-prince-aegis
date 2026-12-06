//! A **pure planner** for a whole-system tunnel: it turns a small, validated set of
//! parameters into the exact ordered command sequence a privileged helper would run.
//!
//! This module performs **no I/O and changes nothing**. It exists so the dangerous part of
//! Aegis (TUN + routes + a fail-closed kill switch) can be reviewed and unit-tested before a
//! privileged helper is ever allowed to apply it. The plan is *fail-closed by construction*:
//! the default-deny firewall is installed **before** the default route is moved into the
//! tunnel, so a tunnel that drops leaves no window where traffic escapes.

use crate::error::CoreError;

/// One executable step: `program` plus its `args`, run verbatim by the helper.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Command {
    /// Program to run (for example `ip` or `nft`).
    pub program: String,
    /// Arguments, one per element.
    pub args: Vec<String>,
}

impl Command {
    fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
        }
    }

    /// A copy-pasteable line, for review and tests.
    #[must_use]
    pub fn line(&self) -> String {
        let mut out = self.program.clone();
        for arg in &self.args {
            out.push(' ');
            out.push_str(arg);
        }
        out
    }
}

/// Keeps the tunnel's own transport to its exit off the tunnel (an "underlay" host route),
/// so the tunnel cannot route its own packets into itself.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PinnedEndpoint {
    /// The exit address, as a `/32` or `/128` CIDR.
    pub cidr: String,
    /// The physical interface that reaches the exit directly.
    pub underlay_iface: String,
    /// Optional gateway for that interface.
    pub via: Option<String>,
}

/// A validated, reviewable tunnel plan. Nothing here has been applied.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TunnelPlan {
    /// TUN interface name (for example `aegis0`).
    pub iface: String,
    /// IPv4 address of the interface, as a CIDR (for example `10.66.0.1/24`).
    pub inet4: String,
    /// DNS server to advertise inside the tunnel.
    pub dns: String,
    /// Interface MTU.
    pub mtu: u32,
    /// Pinned exit endpoint, when the transport is not itself tunneled.
    pub pin_exit: Option<PinnedEndpoint>,
    /// When true, non-tunnel IPv6 is dropped (fail-closed for IPv6).
    pub block_ipv6: bool,
    /// When true, install the default-deny kill switch before routing.
    pub kill_switch: bool,
}

impl TunnelPlan {
    /// A sensible default plan for an exit reached directly (no pinned endpoint).
    #[must_use]
    pub fn default_for(iface: &str) -> Self {
        Self {
            iface: iface.to_owned(),
            inet4: "10.66.0.1/24".to_owned(),
            dns: "10.66.0.1".to_owned(),
            mtu: 1380,
            pin_exit: None,
            block_ipv6: true,
            kill_switch: true,
        }
    }

    /// Validate the parameters. Rejects values a helper must never run.
    ///
    /// # Errors
    /// Returns [`CoreError::Validation`] for a bad interface name, address, DNS or MTU.
    pub fn validated(self) -> Result<Self, CoreError> {
        if self.iface.trim().is_empty()
            || self.iface.len() > 15
            || !self
                .iface
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(CoreError::validation(format!(
                "Invalid interface name: {}",
                self.iface
            )));
        }
        if !self.inet4.contains('/') {
            return Err(CoreError::validation(format!(
                "Interface address must be CIDR: {}",
                self.inet4
            )));
        }
        if self.dns.trim().is_empty() {
            return Err(CoreError::validation("DNS server is empty".to_owned()));
        }
        if !(576..=9000).contains(&self.mtu) {
            return Err(CoreError::validation(format!(
                "MTU out of range: {}",
                self.mtu
            )));
        }
        if let Some(pin) = &self.pin_exit {
            if !pin.cidr.contains('/') {
                return Err(CoreError::validation(format!(
                    "Pinned endpoint must be CIDR: {}",
                    pin.cidr
                )));
            }
            if pin.underlay_iface.trim().is_empty() {
                return Err(CoreError::validation(
                    "Underlay interface is empty".to_owned(),
                ));
            }
        }
        Ok(self)
    }

    /// The ordered Linux command sequence a helper would run.
    ///
    /// Order is the guarantee: the TUN is created, then the **fail-closed** firewall is
    /// installed, then the underlay exit route is pinned, and only then is the default route
    /// moved into the tunnel.
    ///
    /// # Errors
    /// Returns any validation error from [`TunnelPlan::validated`].
    pub fn linux_commands(&self) -> Result<Vec<Command>, CoreError> {
        let plan = self.clone().validated()?;
        let iface = plan.iface.as_str();
        let mut commands = Vec::new();

        // 1. Create the TUN device.
        commands.push(Command::new(
            "ip",
            &["tuntap", "add", "dev", iface, "mode", "tun"],
        ));
        commands.push(Command::new(
            "ip",
            &["addr", "add", &plan.inet4, "dev", iface],
        ));
        commands.push(Command::new(
            "ip",
            &["link", "set", iface, "mtu", &plan.mtu.to_string(), "up"],
        ));

        // 2. Install the fail-closed firewall BEFORE any routing change.
        if plan.kill_switch {
            commands.push(Command::new("nft", &["add", "table", "inet", "aegis"]));
            commands.push(Command::new(
                "nft",
                &[
                    "add", "chain", "inet", "aegis", "out", "{", "type", "filter", "hook",
                    "output", "priority", "0", ";", "policy", "drop", ";", "}",
                ],
            ));
            commands.push(Command::new(
                "nft",
                &["add", "rule", "inet", "aegis", "out", "oif", "lo", "accept"],
            ));
            commands.push(Command::new(
                "nft",
                &[
                    "add", "rule", "inet", "aegis", "out", "oifname", iface, "accept",
                ],
            ));
            if plan.block_ipv6 {
                commands.push(Command::new(
                    "nft",
                    &[
                        "add", "rule", "inet", "aegis", "out", "meta", "nfproto", "ipv6", "drop",
                    ],
                ));
            }
            commands.push(Command::new(
                "nft",
                &[
                    "add",
                    "rule",
                    "inet",
                    "aegis",
                    "out",
                    "ct",
                    "state",
                    "established,related",
                    "accept",
                ],
            ));
            if let Some(pin) = &plan.pin_exit {
                commands.push(Command::new(
                    "nft",
                    &[
                        "add", "rule", "inet", "aegis", "out", "ip", "daddr", &pin.cidr, "accept",
                    ],
                ));
            }
        }

        // 3. Pin the exit's underlay route (keep the transport off the tunnel).
        if let Some(pin) = &plan.pin_exit {
            let mut args = vec!["route", "add", pin.cidr.as_str()];
            if let Some(via) = &pin.via {
                args.push("via");
                args.push(via.as_str());
            }
            args.push("dev");
            args.push(pin.underlay_iface.as_str());
            commands.push(Command::new("ip", &args));
        }

        // 4. Move the default route into the tunnel — the last step, so there is no window.
        commands.push(Command::new(
            "ip",
            &["route", "add", "default", "dev", iface],
        ));

        Ok(commands)
    }

    /// The commands that tear the plan down, in reverse order.
    ///
    /// # Errors
    /// Returns any validation error from [`TunnelPlan::validated`].
    pub fn linux_teardown(&self) -> Result<Vec<Command>, CoreError> {
        let plan = self.clone().validated()?;
        let iface = plan.iface.as_str();
        let mut commands = vec![
            Command::new("ip", &["route", "del", "default", "dev", iface]),
            Command::new("nft", &["delete", "table", "inet", "aegis"]),
            Command::new("ip", &["link", "set", iface, "down"]),
            Command::new("ip", &["tuntap", "del", "dev", iface, "mode", "tun"]),
        ];
        if let Some(pin) = &plan.pin_exit {
            commands.insert(1, Command::new("ip", &["route", "del", pin.cidr.as_str()]));
        }
        Ok(commands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_plan_is_valid() {
        assert!(TunnelPlan::default_for("aegis0").validated().is_ok());
    }

    #[test]
    fn rejects_bad_iface_and_mtu() {
        assert!(TunnelPlan {
            iface: "bad name".to_owned(),
            ..TunnelPlan::default_for("aegis0")
        }
        .validated()
        .is_err());
        assert!(TunnelPlan {
            mtu: 40,
            ..TunnelPlan::default_for("aegis0")
        }
        .validated()
        .is_err());
    }

    #[test]
    fn kill_switch_is_installed_before_the_default_route() {
        let commands = TunnelPlan::default_for("aegis0")
            .linux_commands()
            .expect("plan");
        let positions = |needle: &str| {
            commands
                .iter()
                .position(|c| c.line().contains(needle))
                .unwrap_or_else(|| panic!("missing: {needle}"))
        };
        let drop_pos = positions("policy drop");
        let default_route_pos = positions("route add default dev aegis0");
        assert!(
            drop_pos < default_route_pos,
            "kill switch must precede the default route"
        );
    }

    #[test]
    fn block_ipv6_adds_an_ipv6_drop() {
        let commands = TunnelPlan::default_for("aegis0")
            .linux_commands()
            .expect("plan");
        assert!(commands.iter().any(|c| {
            let line = c.line();
            line.contains("nfproto ipv6") && line.contains("drop")
        }));
    }

    #[test]
    fn pinned_exit_is_allowed_in_firewall_and_routed_on_underlay() {
        let plan = TunnelPlan {
            pin_exit: Some(PinnedEndpoint {
                cidr: "198.51.100.7/32".to_owned(),
                underlay_iface: "eth0".to_owned(),
                via: Some("192.0.2.1".to_owned()),
            }),
            ..TunnelPlan::default_for("aegis0")
        };
        let commands = plan.linux_commands().expect("plan");
        assert!(commands
            .iter()
            .any(|c| c.line().contains("daddr 198.51.100.7/32 accept")));
        assert!(commands
            .iter()
            .any(|c| c.line() == "ip route add 198.51.100.7/32 via 192.0.2.1 dev eth0"));
    }

    #[test]
    fn teardown_reverses_the_tunnel() {
        let commands = TunnelPlan::default_for("aegis0")
            .linux_teardown()
            .expect("plan");
        assert_eq!(
            commands.first().map(Command::line).as_deref(),
            Some("ip route del default dev aegis0")
        );
        assert!(commands
            .iter()
            .any(|c| c.line() == "nft delete table inet aegis"));
        assert!(commands
            .iter()
            .any(|c| c.line() == "ip tuntap del dev aegis0 mode tun"));
    }
}
