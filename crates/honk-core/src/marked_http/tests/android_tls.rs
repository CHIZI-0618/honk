use std::sync::Arc;
use std::time::Duration;

use tokio_rustls::{TlsAcceptor, TlsConnector, rustls};

#[test]
fn standalone_system_roots_verify_chain_and_name() {
    const CHILD: &str = "HONK_ANDROID_CA_TEST";
    if let Ok(mode) = std::env::var(CHILD) {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(check_store(&mode));
        return;
    }
    for mode in ["file", "directory", "empty"] {
        let dir = tempfile::tempdir().unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "marked_http::tests::android_tls::standalone_system_roots_verify_chain_and_name",
                "--nocapture",
            ])
            .env(CHILD, mode)
            .env_remove("SSL_CERT_FILE")
            .env_remove("SSL_CERT_DIR");
        if mode == "file" {
            child.env("SSL_CERT_FILE", dir.path().join("ca.pem"));
        } else {
            child.env("SSL_CERT_DIR", dir.path());
        }
        let output = child.output().unwrap();
        assert!(
            output.status.success(),
            "{mode}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
}

fn certificates() -> (String, Arc<rustls::ServerConfig>) {
    use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};

    let mut params = rcgen::CertificateParams::default();
    params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    params.key_usages = vec![rcgen::KeyUsagePurpose::KeyCertSign];
    let issuer = rcgen::Issuer::new(params.clone(), rcgen::KeyPair::generate().unwrap());
    let root = params.self_signed(issuer.key()).unwrap();
    let key = rcgen::KeyPair::generate().unwrap();
    let leaf = rcgen::CertificateParams::new(vec!["localhost".into()])
        .unwrap()
        .signed_by(&key, &issuer)
        .unwrap();
    let server = rustls::ServerConfig::builder_with_provider(
        rustls::crypto::aws_lc_rs::default_provider().into(),
    )
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(
        vec![leaf.der().clone()],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
    )
    .unwrap();
    (root.pem(), Arc::new(server))
}

async fn handshake(
    config: &rustls::ClientConfig,
    server: Arc<rustls::ServerConfig>,
    name: &'static str,
) -> bool {
    tokio::time::timeout(Duration::from_secs(5), async {
        let (client, peer) = tokio::io::duplex(65536);
        let accept = TlsAcceptor::from(server).accept(peer);
        let connector = TlsConnector::from(Arc::new(config.clone()));
        let connect = connector.connect(name.try_into().unwrap(), client);
        let (client, _) = tokio::join!(connect, accept);
        client.is_ok()
    })
    .await
    .expect("loopback TLS handshake timed out")
}

async fn check_store(mode: &str) {
    let (root, trusted) = certificates();
    if mode == "empty" {
        assert!(super::super::android_tls_config().is_err());
        return;
    }
    let path = if mode == "file" {
        std::path::PathBuf::from(std::env::var_os("SSL_CERT_FILE").unwrap())
    } else {
        std::path::PathBuf::from(std::env::var_os("SSL_CERT_DIR").unwrap()).join("01234567.0")
    };
    std::fs::write(&path, root).unwrap();
    let config = super::super::android_tls_config().unwrap();
    assert!(handshake(&config, trusted.clone(), "localhost").await);
    assert!(!handshake(&config, trusted, "wrong.example").await);
    let (_, unrelated) = certificates();
    assert!(!handshake(&config, unrelated, "localhost").await);
}
