//! Shared blocking HTTPS agent (ureq + rustls). Call from worker threads.
//!
//! TLS uses rustls with the aws-lc-rs crypto provider instead of ring. With
//! the `prefer-post-quantum` feature its first key-exchange group is the
//! hybrid X25519MLKEM768, so servers that support it (Nominatim does) get a
//! post-quantum key exchange; others still negotiate plain X25519.

use std::sync::{Arc, OnceLock};
use ureq::tls::{TlsConfig, TlsProvider};

/// The rustls crypto provider for every outgoing connection.
fn crypto_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::Rustls)
                    .unversioned_rustls_crypto_provider(crypto_provider())
                    .build(),
            )
            .build()
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_hybrid_post_quantum_key_exchange() {
        let provider = crypto_provider();
        let first = provider.kx_groups.first().expect("provider has kx groups");
        assert_eq!(first.name(), rustls::NamedGroup::X25519MLKEM768);
    }

    /// Cloudflare's trace endpoint reports the negotiated key exchange.
    /// Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs network"]
    fn live_handshake_negotiates_x25519mlkem768() {
        let body = agent()
            .get("https://www.cloudflare.com/cdn-cgi/trace")
            .call()
            .expect("request")
            .body_mut()
            .read_to_string()
            .expect("body");
        assert!(body.lines().any(|l| l == "kex=X25519MLKEM768"), "{body}");
    }
}
