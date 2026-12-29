//! A small synchronous provider abstraction for renting/listing machines.
//!
//! Implementations:
//!
//! * [`HetznerCloud`] — Hetzner Cloud servers (thin `ureq` client over v1 API);
//! * [`HetznerRobot`] — Hetzner Robot bare metal (list and adopt existing
//!   servers; no ordering);
//! * [`DigitalOcean`] — DigitalOcean droplets (thin `ureq` client over v2 API);
//! * [`GenericSsh`] — bring-your-own hosts passed via `MACHINE_HOSTS`.
//!
//! Provisioning is deliberately separate from what you run on the machine.

pub mod digitalocean;
pub mod generic;
pub mod hetzner_cloud;
pub mod hetzner_robot;

pub use digitalocean::DigitalOcean;
pub use generic::GenericSsh;
pub use hetzner_cloud::HetznerCloud;
pub use hetzner_robot::HetznerRobot;

use anyhow::Result;

/// A machine we can reach/run workers on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    /// Provider-specific id (server number, droplet id, hostname, ...).
    pub id: String,
    /// Public IPv4 address.
    pub ip: String,
    /// SSH user (usually `root`).
    pub ssh_user: String,
    /// Provider tag (`hetzner-cloud`, `hetzner-robot`, `digitalocean`,
    /// `generic-ssh`).
    pub provider: String,
    /// Provider status string (`running`, `active`, `given`, ...).
    pub status: String,
}

/// Parameters for creating (or adopting) a machine.
#[derive(Debug, Clone, Default)]
pub struct ProvisionCfg {
    /// Machine name; for Hetzner Robot this is the existing server number.
    pub name: String,
    /// Instance size / server type (provider default when `None`).
    pub server_type: Option<String>,
    /// Region / location (provider default when `None`).
    pub region: Option<String>,
    /// Image name/slug (provider default when `None`).
    pub image: Option<String>,
    /// Provider SSH key name/fingerprint (must already exist in the account).
    pub ssh_key: Option<String>,
}

/// Common interface implemented by every provider.
pub trait Provider {
    /// Stable provider tag.
    fn name(&self) -> &'static str;
    /// List the account's machines.
    fn list(&self) -> Result<Vec<Machine>>;
    /// Create a machine, or adopt an existing one for providers that cannot
    /// order hardware through this API (Hetzner Robot, generic SSH).
    fn provision(&self, cfg: &ProvisionCfg) -> Result<Machine>;
    /// Destroy a machine (refused for bare metal and self-owned hosts).
    fn destroy(&self, id: &str) -> Result<()>;
}

pub(crate) mod http {
    use anyhow::{bail, Context, Result};
    use serde_json::Value;
    use std::time::Duration;

    /// Send a JSON request with a prepared `Authorization` header value and
    /// parse the JSON response (empty body -> `Value::Null`).
    pub(crate) fn request_json(
        method: &str,
        url: &str,
        authorization: &str,
        body: Option<Value>,
    ) -> Result<Value> {
        let req = ureq::request(method, url)
            .set("Authorization", authorization)
            .set("Content-Type", "application/json")
            .timeout(Duration::from_secs(30));
        let resp = match body {
            Some(b) => req.send_json(b),
            None => req.call(),
        };
        match resp {
            Ok(r) => {
                let text = r.into_string().context("read response body")?;
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                serde_json::from_str(&text).context("parse response JSON")
            }
            Err(ureq::Error::Status(code, r)) => {
                let text = r.into_string().unwrap_or_default();
                let trimmed: String = text.trim().chars().take(400).collect();
                bail!("HTTP {code}: {trimmed}")
            }
            Err(e) => Err(anyhow::Error::new(e).context("request failed")),
        }
    }
}
