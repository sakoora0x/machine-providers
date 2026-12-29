//! DigitalOcean droplets (thin `ureq` client over the v2 API).

use crate::http::request_json;
use crate::{Machine, Provider, ProvisionCfg};
use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};

/// DigitalOcean API client.
pub struct DigitalOcean {
    token: String,
}

impl DigitalOcean {
    /// Read the API token from `DIGITALOCEAN_TOKEN` (or `DO_TOKEN`).
    ///
    /// # Errors
    ///
    /// Returns an error when neither environment variable is set.
    pub fn from_env() -> Result<Self> {
        let token = std::env::var("DIGITALOCEAN_TOKEN")
            .or_else(|_| std::env::var("DO_TOKEN"))
            .context("DIGITALOCEAN_TOKEN not set")?;
        Ok(Self { token })
    }

    /// Create a client with an explicit API token.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
        }
    }

    const BASE: &'static str = "https://api.digitalocean.com/v2";

    fn auth(&self) -> String {
        format!("Bearer {}", self.token)
    }
}

fn public_ipv4(droplet: &Value) -> String {
    droplet["networks"]["v4"]
        .as_array()
        .map(|nets| {
            nets.iter()
                .find(|n| n["type"].as_str() == Some("public"))
                .and_then(|n| n["ip_address"].as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}

fn parse_droplet(d: &Value) -> Machine {
    Machine {
        id: d["id"].to_string(),
        ip: public_ipv4(d),
        ssh_user: "root".to_string(),
        provider: "digitalocean".to_string(),
        status: d["status"].as_str().unwrap_or("").to_string(),
    }
}

impl Provider for DigitalOcean {
    fn name(&self) -> &'static str {
        "digitalocean"
    }

    fn list(&self) -> Result<Vec<Machine>> {
        let v = request_json(
            "GET",
            &format!("{}/droplets", Self::BASE),
            &self.auth(),
            None,
        )?;
        Ok(v["droplets"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(parse_droplet)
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
            "region": cfg.region.clone().unwrap_or_else(|| "fra1".into()),
            "size": cfg.server_type.clone().unwrap_or_else(|| "s-2vcpu-4gb".into()),
            "image": cfg.image.clone().unwrap_or_else(|| "ubuntu-24-04-x64".into()),
            "tags": ["machine-providers"],
        });
        if let Some(k) = &cfg.ssh_key {
            body["ssh_keys"] = json!([k]);
        }
        let v = request_json(
            "POST",
            &format!("{}/droplets", Self::BASE),
            &self.auth(),
            Some(body),
        )?;
        let id = v["droplet"]["id"]
            .as_u64()
            .ok_or_else(|| anyhow!("create failed: {v}"))?;
        for _ in 0..72 {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let d = request_json(
                "GET",
                &format!("{}/droplets/{id}", Self::BASE),
                &self.auth(),
                None,
            )?;
            let droplet = parse_droplet(&d["droplet"]);
            if droplet.status == "active" && !droplet.ip.is_empty() {
                return Ok(droplet);
            }
        }
        anyhow::bail!("droplet {id} did not become active in time")
    }

    fn destroy(&self, id: &str) -> Result<()> {
        request_json(
            "DELETE",
            &format!("{}/droplets/{id}", Self::BASE),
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
    fn parse_droplet_picks_public_ipv4() {
        let v = json!({
            "id": 7,
            "status": "active",
            "networks": {"v4": [
                {"type": "private", "ip_address": "10.0.0.2"},
                {"type": "public", "ip_address": "198.51.100.9"}
            ]}
        });
        let m = parse_droplet(&v);
        assert_eq!(m.id, "7");
        assert_eq!(m.ip, "198.51.100.9");
        assert_eq!(m.status, "active");
        assert_eq!(m.provider, "digitalocean");
    }

    #[test]
    fn parse_droplet_without_network_is_empty() {
        let m = parse_droplet(&json!({"id": 8, "status": "new"}));
        assert_eq!(m.ip, "");
    }
}
