//! Tiny CLI to exercise the provider layer by hand:
//!
//! ```text
//! machine-providers --provider hetzner-cloud list
//! machine-providers --provider digitalocean provision --name machine-1 --region fra1
//! machine-providers --provider hetzner-robot provision --name 1234567
//! machine-providers --provider hetzner-cloud destroy 12345
//! ```

use anyhow::Result;
use clap::{Parser, Subcommand};
use machine_providers::{
    DigitalOcean, GenericSsh, HetznerCloud, HetznerRobot, Provider, ProvisionCfg,
};

#[derive(Parser)]
#[command(
    name = "machine-providers",
    version,
    about = "Provision and list machines across cloud providers"
)]
struct Cli {
    #[arg(long, default_value = "hetzner-cloud")]
    provider: String,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List machines in the account (or MACHINE_HOSTS)
    List,
    /// Create a machine (or adopt an existing one for Robot/SSH)
    Provision {
        /// machine name (Robot: existing server number)
        #[arg(long, default_value = "")]
        name: String,
        /// instance size / server type
        #[arg(long)]
        server_type: Option<String>,
        /// region / location
        #[arg(long)]
        region: Option<String>,
        /// image name or slug
        #[arg(long)]
        image: Option<String>,
        /// existing provider SSH key name/fingerprint
        #[arg(long)]
        ssh_key: Option<String>,
    },
    /// Destroy a machine by provider id (refused for Robot/SSH)
    Destroy {
        /// provider-specific machine id
        id: String,
    },
}

fn build(name: &str) -> Result<Box<dyn Provider>> {
    Ok(match name {
        "hetzner-robot" | "robot" => Box::new(HetznerRobot::from_env()?),
        "hetzner-cloud" | "hcloud" => Box::new(HetznerCloud::from_env()?),
        "digitalocean" | "do" => Box::new(DigitalOcean::from_env()?),
        "generic-ssh" | "ssh" => Box::new(GenericSsh::from_env()?),
        other => anyhow::bail!("unknown provider '{other}'"),
    })
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let provider = build(&cli.provider)?;
    match cli.cmd {
        Cmd::List => {
            for m in provider.list()? {
                println!("{}\t{}\t{}\t{}", m.provider, m.id, m.ip, m.status);
            }
        }
        Cmd::Provision {
            name,
            server_type,
            region,
            image,
            ssh_key,
        } => {
            let cfg = ProvisionCfg {
                name,
                server_type,
                region,
                image,
                ssh_key,
            };
            let m = provider.provision(&cfg)?;
            println!(
                "{}",
                serde_json::json!({
                    "provider": m.provider, "id": m.id, "ip": m.ip, "ssh_user": m.ssh_user
                })
            );
        }
        Cmd::Destroy { id } => {
            provider.destroy(&id)?;
            println!("destroyed {id}");
        }
    }
    Ok(())
}
