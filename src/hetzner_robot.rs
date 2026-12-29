//! Hetzner Robot (bare metal) via the public Robot webservice.
//!
//! Only `list` and adopting an existing server by server number
//! (`provision`) are implemented. Ordering hardware is not part of this
//! client, and `destroy` refuses to cancel bare-metal servers.

use crate::http::request_json;
use crate::{Machine, Provider, ProvisionCfg};
use anyhow::{bail, Context, Result};
use base64::Engine;
use serde_json::Value;

/// Hetzner Robot API client (HTTP Basic auth).
pub struct HetznerRobot {
    user: String,
    password: String,
}

impl HetznerRobot {
    /// Credentials from `HETZNER_ROBOT_USER` / `HETZNER_ROBOT_PASSWORD`.
    ///
    /// # Errors
    ///
    /// Returns an error when either environment variable is missing.
    pub fn from_env() -> Result<Self> {
        let user = std::env::var("HETZNER_ROBOT_USER").context("HETZNER_ROBOT_USER not set")?;
        let password =
            std::env::var("HETZNER_ROBOT_PASSWORD").context("HETZNER_ROBOT_PASSWORD not set")?;
        Ok(Self { user, password })
    }

    /// Create a client with explicit credentials.
    #[must_use]
    pub fn new(user: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            user: user.into(),
            password: password.into(),
        }
    }

    const BASE: &'static str = "https://robot-ws.your-server.de";

    fn auth(&self) -> String {
        let raw = format!("{}:{}", self.user, self.password);
        let encoded = base64::engine::general_purpose::STANDARD.encode(raw.as_bytes());
        format!("Basic {encoded}")
    }
}

fn parse_server_wrapper(v: &Value) -> Option<Machine> {
    let s = v.get("server").unwrap_or(v);
    let id = match s.get("server_number")? {
        Value::Number(n) => n.to_string(),
        Value::String(text) => text.clone(),
        _ => return None,
    };
    Some(Machine {
        id,
        ip: s["server_ip"].as_str().unwrap_or("").to_string(),
        ssh_user: "root".to_string(),
        provider: "hetzner-robot".to_string(),
        status: s["status"].as_str().unwrap_or("").to_string(),
    })
}

impl Provider for HetznerRobot {
    fn name(&self) -> &'static str {
        "hetzner-robot"
    }

    fn list(&self) -> Result<Vec<Machine>> {
        let v = request_json("GET", &format!("{}/server", Self::BASE), &self.auth(), None)?;
        let arr = v
            .as_array()
            .context("robot /server response is not an array")?;
        Ok(arr.iter().filter_map(parse_server_wrapper).collect())
    }

    /// Adopt an existing Robot server: `cfg.name` must be the numeric Robot
    /// server number. Hardware ordering is not implemented.
    fn provision(&self, cfg: &ProvisionCfg) -> Result<Machine> {
        let number: u32 = cfg.name.parse().context(
            "for bare metal, pass the existing Robot server number as --name \
             (ordering hardware is not implemented)",
        )?;
        let v = request_json(
            "GET",
            &format!("{}/server/{number}", Self::BASE),
            &self.auth(),
            None,
        )?;
        parse_server_wrapper(&v).context("unexpected Robot /server/{number} response")
    }

    fn destroy(&self, _id: &str) -> Result<()> {
        bail!(
            "bare-metal servers are cancelled through the Robot, not this API; refusing to destroy"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_list_item_and_single_server() {
        let item = json!({"server": {
            "server_number": 12345,
            "server_ip": "203.0.113.10",
            "status": "ready"
        }});
        let m = parse_server_wrapper(&item).unwrap();
        assert_eq!(m.id, "12345");
        assert_eq!(m.ip, "203.0.113.10");
        assert_eq!(m.status, "ready");
        assert_eq!(m.provider, "hetzner-robot");

        let single = json!({"server_number": 7, "server_ip": "203.0.113.11"});
        let m = parse_server_wrapper(&single).unwrap();
        assert_eq!(m.id, "7");
        assert_eq!(m.ip, "203.0.113.11");

        assert!(parse_server_wrapper(&json!({"unexpected": true})).is_none());
    }
}
