//! Hetzner Cloud (thin `ureq` client over the v1 API).

use crate::http::request_json;
use crate::{Machine, Provider, ProvisionCfg};
use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};

/// Hetzner Cloud API client.
pub struct HetznerCloud {
    token: String,
}

impl HetznerCloud {
    /// Read the API token from `HCLOUD_TOKEN`.
    ///
    /// # Errors
    ///
    /// Returns an error when the environment variable is missing.
    pub fn from_env() -> Result<Self> {
        let token = std::env::var("HCLOUD_TOKEN").context("HCLOUD_TOKEN not set")?;
        Ok(Self { token })
    }

    /// Create a client with an explicit API token.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
        }
    }

    const BASE: &'static str = "https://api.hetzner.cloud/v1";

    fn auth(&self) -> String {
        format!("Bearer {}", self.token)
    }
}

fn parse_server(s: &Value) -> Machine {
    Machine {
        id: s["id"].to_string(),
        ip: s["public_net"]["ipv4"]["ip"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        ssh_user: "root".to_string(),
        provider: "hetzner-cloud".to_string(),
        status: s["status"].as_str().unwrap_or("").to_string(),
    }
}

impl Provider for HetznerCloud {
    fn name(&self) -> &'static str {
        "hetzner-cloud"
    }

    fn list(&self) -> Result<Vec<Machine>> {
        let v = request_json(
            "GET",
            &format!("{}/servers", Self::BASE),
            &self.auth(),
            None,
        )?;
        Ok(v["servers"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_server)
            .collect())
    }

    fn provision(&self, cfg: &ProvisionCfg) -> Result<Machine> {
        let name = if cfg.name.is_empty() {
            "machine"
        } else {
            &cfg.name
        };
        let mut body = json!({
            "name": name,
            "server_type": cfg.server_type.clone().unwrap_or_else(|| "cx22".into()),
            "image": cfg.image.clone().unwrap_or_else(|| "ubuntu-24.04".into()),
            "location": cfg.region.clone().unwrap_or_else(|| "nbg1".into()),
            "start_after_create": true,
        });
        if let Some(k) = &cfg.ssh_key {
            body["ssh_keys"] = json!([k]);
        }
        let v = request_json(
            "POST",
            &format!("{}/servers", Self::BASE),
            &self.auth(),
            Some(body),
        )?;
        let id = v["server"]["id"]
            .as_u64()
            .ok_or_else(|| anyhow!("create failed: {v}"))?;
        for _ in 0..72 {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let s = request_json(
                "GET",
                &format!("{}/servers/{id}", Self::BASE),
                &self.auth(),
                None,
            )?;
            let server = parse_server(&s["server"]);
            if server.status == "running" && !server.ip.is_empty() {
                return Ok(server);
            }
        }
        anyhow::bail!("hetzner server {id} did not become running in time")
    }

    fn destroy(&self, id: &str) -> Result<()> {
        request_json(
            "DELETE",
            &format!("{}/servers/{id}", Self::BASE),
            &self.auth(),
            None,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_server_reads_public_ip() {
        let v = json!({
            "id": 42,
            "status": "running",
            "public_net": {"ipv4": {"ip": "203.0.113.7"}}
        });
        let m = parse_server(&v);
        assert_eq!(m.id, "42");
        assert_eq!(m.ip, "203.0.113.7");
        assert_eq!(m.status, "running");
        assert_eq!(m.provider, "hetzner-cloud");
        assert_eq!(m.ssh_user, "root");
    }
}
