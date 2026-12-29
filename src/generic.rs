//! Bring-your-own hosts: self-owned hardware or machines you already have.
//!
//! Configure a comma-separated `user@host` list in `MACHINE_HOSTS` (bare
//! `host` defaults to `root@host`).

use crate::{Machine, Provider, ProvisionCfg};
use anyhow::{bail, Result};

/// Parse `user@host[,user@host...]` into machines.
#[must_use]
pub fn parse_hosts(raw: &str) -> Vec<Machine> {
    raw.split(',')
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let s = s.trim();
            let (user, ip) = s.split_once('@').unwrap_or(("root", s));
            Machine {
                id: ip.to_string(),
                ip: ip.to_string(),
                ssh_user: user.to_string(),
                provider: "generic-ssh".to_string(),
                status: "given".to_string(),
            }
        })
        .collect()
}

/// Provider backed by a fixed list of hosts.
pub struct GenericSsh {
    hosts: Vec<Machine>,
}

impl GenericSsh {
    /// Create a provider from an explicit host list.
    #[must_use]
    pub fn new(hosts: Vec<Machine>) -> Self {
        Self { hosts }
    }

    /// Parse `MACHINE_HOSTS` as `user@host[,user@host...]`.
    ///
    /// # Errors
    ///
    /// This implementation never fails; the `Result` keeps the constructor
    /// signature uniform with the HTTP providers.
    pub fn from_env() -> Result<Self> {
        let raw = std::env::var("MACHINE_HOSTS").unwrap_or_default();
        Ok(Self::new(parse_hosts(&raw)))
    }
}

impl Provider for GenericSsh {
    fn name(&self) -> &'static str {
        "generic-ssh"
    }

    fn list(&self) -> Result<Vec<Machine>> {
        Ok(self.hosts.clone())
    }

    fn provision(&self, cfg: &ProvisionCfg) -> Result<Machine> {
        self.hosts
            .iter()
            .find(|h| h.id == cfg.name || h.ip == cfg.name)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("host '{}' not in MACHINE_HOSTS", cfg.name))
    }

    fn destroy(&self, _id: &str) -> Result<()> {
        bail!("refusing to destroy a self-owned host")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hosts_variants() {
        let hosts = parse_hosts("root@10.0.0.1, 203.0.113.5 ,alice@example.org,");
        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0].ssh_user, "root");
        assert_eq!(hosts[0].ip, "10.0.0.1");
        assert_eq!(hosts[1].ssh_user, "root");
        assert_eq!(hosts[1].ip, "203.0.113.5");
        assert_eq!(hosts[2].ssh_user, "alice");
        assert_eq!(hosts[2].id, "example.org");
        assert_eq!(hosts[0].provider, "generic-ssh");
    }
}
