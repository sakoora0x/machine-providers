# machine-providers

A small synchronous Rust library and CLI that puts a uniform `list` /
`provision` / `destroy` interface over a few machine sources:

| provider | backing API | notes |
|---|---|---|
| `hetzner-cloud` | Hetzner Cloud v1 | create, wait for `running`, destroy |
| `hetzner-robot` | Hetzner Robot webservice | list servers; adopt an existing one by server number; never orders or destroys hardware |
| `digitalocean` | DigitalOcean v2 | create droplets, wait for `active`, destroy |
| `generic-ssh` | `MACHINE_HOSTS` | bring-your-own `user@host[,user@host...]` list; cannot create or destroy |

## CLI

```bash
export HCLOUD_TOKEN=...
machine-providers --provider hetzner-cloud list
machine-providers --provider hetzner-cloud provision --name machine-1 --region nbg1 --ssh-key my-key

export DIGITALOCEAN_TOKEN=...
machine-providers --provider digitalocean list

export HETZNER_ROBOT_USER=... HETZNER_ROBOT_PASSWORD=...
machine-providers --provider hetzner-robot list
machine-providers --provider hetzner-robot provision --name 1234567   # adopt server number

export MACHINE_HOSTS="root@10.0.0.1,alice@10.0.0.2"
machine-providers --provider generic-ssh list
```

Output is tab-separated for `list` (`provider id ip status`) and JSON for
`provision`.

## Library

```rust
use machine_providers::{Provider, ProvisionCfg, HetznerCloud};

fn main() -> Result<(), anyhow::Error> {
    let provider = HetznerCloud::from_env()?;
    let machines = provider.list()?;
    let cfg = ProvisionCfg { name: "worker-1".into(), ..Default::default() };
    let machine = provider.provision(&cfg)?;
    println!("{} at {}", machine.id, machine.ip);
    Ok(())
}
```

`Provider` is object-safe (`Box<dyn Provider>`). Network parsing is split from
JSON mapping so the mapping functions are unit-tested offline; the HTTP layer
is a minimal `ureq` client.

## Environment variables

| provider | variables |
|---|---|
| `hetzner-cloud` | `HCLOUD_TOKEN` |
| `hetzner-robot` | `HETZNER_ROBOT_USER`, `HETZNER_ROBOT_PASSWORD` |
| `digitalocean` | `DIGITALOCEAN_TOKEN` (or `DO_TOKEN`) |
| `generic-ssh` | `MACHINE_HOSTS` |

## Safety notes

- `destroy` is refused for bare-metal (`hetzner-robot`) and self-owned
  (`generic-ssh`) hosts.
- Creating machines costs money; the CLI only asks the provider defaults
  (`cx22`/`nbg1` on Hetzner Cloud, `s-2vcpu-4gb`/`fra1` on DigitalOcean).
- Credentials are read from the environment and never written to disk.

## Build and test

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
