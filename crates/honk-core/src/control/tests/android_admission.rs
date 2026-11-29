use super::*;

#[tokio::test]
async fn android_profile_rejects_public_reload_before_publication() {
    let mut config = Config::default();
    config.ensure_builtin_nodes();
    config.global.nfqueue_enable = false;
    config.routing.default_outbound = "direct".into();
    let mut backend = crate::ebpf::mock::MockEbpfBackend::new();
    backend.android_config_profile = true;
    let plane = ControlPlane::new(
        config.clone(),
        Box::new(backend),
        Router::from_config(&config.routing).unwrap(),
        Arc::new(ProxyRegistry::default_resolver().unwrap()),
        DnsResolver::new(&config.dns).unwrap(),
        udp_test_forwarder(),
    )
    .unwrap();
    let accepted = plane.config_handle().read().await.clone();
    let plan = Arc::clone(&plane.active_routing_plan.read().plan);
    for source in [
        "routing { fallback: direct(mark: 0x42) }",
        "routing { pname(app) -> direct\n fallback: direct }",
        "routing { !pname(app) -> direct\n fallback: direct }",
    ] {
        let mut candidate = config.clone();
        candidate.routing = honk_config::parser::parse_dae_config(source)
            .unwrap()
            .routing;
        assert!(
            !plane
                .reload_runtime_config(candidate, Default::default())
                .await
        );
        assert_eq!(
            plane.config_handle().read().await.as_ref(),
            accepted.as_ref()
        );
        assert!(Arc::ptr_eq(&plane.active_routing_plan.read().plan, &plan));
    }
}

#[test]
fn android_profile_admits_explicit_hotspot_interfaces() {
    let mut config = honk_config::parser::parse_dae_config(
        "global { wan_interface: wlan0\n lan_interface: ap0\n nfqueue_enable: false } routing { fallback: direct }",
    ).unwrap();
    config.ensure_builtin_nodes();
    let mut backend = crate::ebpf::mock::MockEbpfBackend::new();
    backend.android_config_profile = true;
    backend.validate_runtime_config(&config).unwrap();
}
