//! Provider trait behaviour tests that need no network.

use machine_providers::{GenericSsh, Machine, Provider, ProvisionCfg};

fn host(ip: &str) -> Machine {
    Machine {
        id: ip.to_string(),
        ip: ip.to_string(),
        ssh_user: "root".to_string(),
        provider: "generic-ssh".to_string(),
        status: "given".to_string(),
    }
}

#[test]
fn generic_ssh_lists_adopts_and_refuses_destroy() {
    let provider = GenericSsh::new(vec![host("10.0.0.1"), host("10.0.0.2")]);
    assert_eq!(provider.name(), "generic-ssh");
    assert_eq!(provider.list().unwrap().len(), 2);

    let cfg = ProvisionCfg {
        name: "10.0.0.2".to_string(),
        ..ProvisionCfg::default()
    };
    let adopted = provider.provision(&cfg).unwrap();
    assert_eq!(adopted.ip, "10.0.0.2");

    let missing = ProvisionCfg {
        name: "10.0.0.3".to_string(),
        ..ProvisionCfg::default()
    };
    assert!(provider.provision(&missing).is_err());
    assert!(provider.destroy("10.0.0.1").is_err());
}

#[test]
fn provider_is_object_safe() {
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(GenericSsh::new(vec![host("10.0.0.1")]))];
    assert_eq!(providers[0].name(), "generic-ssh");
}
