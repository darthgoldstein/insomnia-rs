//! Client TLS settings shared by WebSocket and gRPC connections: the collection's CA certificate, a client
//! certificate, and the per-request switch that turns certificate checking off.

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::sync::Arc;

/// What one connection trusts and presents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlsSettings {
    /// A PEM file of extra CA certificates to trust, besides the public roots. Empty for none.
    pub ca: String,
    /// The client certificate and private key files to present, when the server asks for one.
    pub client: Option<(String, String)>,
    /// Check the server's certificate. Off accepts any certificate.
    pub verify: bool,
}

impl Default for TlsSettings {
    fn default() -> Self {
        TlsSettings {
            ca: String::new(),
            client: None,
            verify: true,
        }
    }
}

impl TlsSettings {
    /// Whether these settings differ from the public roots with no client certificate.
    pub fn is_custom(&self) -> bool {
        !self.verify || !self.ca.trim().is_empty() || self.client.is_some()
    }
}

/// Accepts any server certificate. Used only when the request turns certificate checking off.
#[derive(Debug)]
struct AcceptAnyCertificate(Arc<rustls::crypto::CryptoProvider>);

impl rustls::client::danger::ServerCertVerifier for AcceptAnyCertificate {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// The certificate chain and private key in a client certificate's files.
pub fn load_identity(cert: &str, key: &str) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), String> {
    let cert_pem = std::fs::read(cert).map_err(|e| format!("Could not read client certificate {cert}: {e}"))?;
    let chain = CertificateDer::pem_slice_iter(&cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Invalid client certificate {cert}: {e}"))?;
    if chain.is_empty() {
        return Err(format!("No certificate in {cert}"));
    }
    let key_pem = std::fs::read(key).map_err(|e| format!("Could not read private key {key}: {e}"))?;
    let key = PrivateKeyDer::from_pem_slice(&key_pem).map_err(|e| format!("Invalid private key {key}: {e}"))?;
    Ok((chain, key))
}

/// The rustls client configuration for these settings, offering the given ALPN protocols (such as `h2`).
// The ring provider is deprecated only for missing post-quantum key exchange; the rest of the app's TLS
// (tungstenite's own connector, reqwest) uses the same default.
#[allow(deprecated)]
pub fn client_config(s: &TlsSettings, alpn: &[&[u8]]) -> Result<Arc<rustls::ClientConfig>, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?;
    let builder = if s.verify {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let ca = s.ca.trim();
        if !ca.is_empty() {
            let pem = std::fs::read(ca).map_err(|e| format!("Could not read CA certificate {ca}: {e}"))?;
            for cert in CertificateDer::pem_slice_iter(&pem) {
                let cert = cert.map_err(|e| format!("Invalid CA certificate {ca}: {e}"))?;
                roots
                    .add(cert)
                    .map_err(|e| format!("Invalid CA certificate {ca}: {e}"))?;
            }
        }
        builder.with_root_certificates(roots)
    } else {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AcceptAnyCertificate(provider)))
    };
    let mut config = match &s.client {
        Some((cert, key)) => {
            let (chain, key) = load_identity(cert, key)?;
            builder
                .with_client_auth_cert(chain, key)
                .map_err(|e| format!("The client certificate and key do not match: {e}"))?
        }
        None => builder.with_no_client_auth(),
    };
    config.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Ok(Arc::new(config))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A self-signed certificate for `localhost` as (certificate PEM, key PEM).
    pub(crate) fn self_signed() -> (String, String) {
        let c = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("certificate");
        (c.cert.pem(), c.signing_key.serialize_pem())
    }

    /// Write `text` to a file unique to one test.
    pub(crate) fn scratch_file(name: &str, text: &str) -> String {
        let path = std::env::temp_dir().join(format!("insomnia-tls-{name}-{}", std::process::id()));
        std::fs::write(&path, text).expect("write");
        path.display().to_string()
    }

    #[test]
    fn the_default_settings_use_the_public_roots_only() {
        let s = TlsSettings::default();
        assert!(!s.is_custom());
        let c = client_config(&s, &[b"h2"]).unwrap();
        assert_eq!(c.alpn_protocols, [b"h2".to_vec()]);
    }

    #[test]
    fn a_ca_file_and_a_client_certificate_load() {
        let (cert, key) = self_signed();
        let ca = scratch_file("ca.pem", &cert);
        let (c, k) = (scratch_file("client.pem", &cert), scratch_file("client.key", &key));
        let s = TlsSettings {
            ca: ca.clone(),
            client: Some((c.clone(), k.clone())),
            verify: true,
        };
        assert!(s.is_custom());
        client_config(&s, &[]).expect("loads");
        let (chain, _) = load_identity(&c, &k).unwrap();
        assert_eq!(chain.len(), 1);
    }

    #[test]
    fn unreadable_or_invalid_files_say_which_file() {
        let missing = TlsSettings {
            ca: "/nonexistent/ca.pem".into(),
            ..TlsSettings::default()
        };
        assert!(
            client_config(&missing, &[])
                .unwrap_err()
                .contains("/nonexistent/ca.pem")
        );
        let junk = scratch_file(
            "junk.pem",
            "-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n",
        );
        let bad = TlsSettings {
            ca: junk.clone(),
            ..TlsSettings::default()
        };
        assert!(client_config(&bad, &[]).unwrap_err().contains("Invalid CA certificate"));
        assert!(
            load_identity("/nonexistent/c.pem", "k")
                .unwrap_err()
                .contains("Could not read client certificate")
        );
        let empty = scratch_file("empty.pem", "");
        assert!(load_identity(&empty, &empty).unwrap_err().contains("No certificate"));
        let (cert, _) = self_signed();
        let c = scratch_file("only-cert.pem", &cert);
        assert!(
            load_identity(&c, "/nonexistent/k.pem")
                .unwrap_err()
                .contains("Could not read private key")
        );
        assert!(load_identity(&c, &c).unwrap_err().contains("Invalid private key"));
    }

    #[test]
    fn a_key_that_belongs_to_another_certificate_is_refused() {
        let (cert, _) = self_signed();
        let (_, other_key) = self_signed();
        let s = TlsSettings {
            client: Some((
                scratch_file("mismatch.pem", &cert),
                scratch_file("mismatch.key", &other_key),
            )),
            ..TlsSettings::default()
        };
        assert!(client_config(&s, &[]).unwrap_err().contains("do not match"));
    }

    #[test]
    fn turning_checks_off_builds_a_config_that_trusts_anything() {
        let s = TlsSettings {
            verify: false,
            ..TlsSettings::default()
        };
        assert!(s.is_custom());
        client_config(&s, &[]).expect("builds");
    }

    #[test]
    fn a_certificate_file_without_certificates_is_refused() {
        let (_, key) = self_signed();
        let empty = scratch_file("no-cert", "nothing here\n");
        let key = scratch_file("no-cert-key", &key);
        let err = load_identity(&empty, &key).unwrap_err();
        assert!(err.starts_with("No certificate in"), "{err}");
    }

    #[test]
    fn a_ca_file_holding_a_broken_certificate_is_refused() {
        let broken = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
        let ca = scratch_file("broken-ca", broken);
        let s = TlsSettings {
            ca,
            ..TlsSettings::default()
        };
        let err = client_config(&s, &[]).unwrap_err();
        assert!(err.starts_with("Invalid CA certificate"), "{err}");
    }

    /// With checks off, a TLS 1.2 server is still talked to, and its handshake signature is still checked.
    #[test]
    #[allow(deprecated)]
    fn a_tls12_server_is_reached_with_checks_off() {
        use std::io::{Read, Write};
        let (cert, key) = self_signed();
        let chain = CertificateDer::pem_slice_iter(cert.as_bytes())
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let key = PrivateKeyDer::from_pem_slice(key.as_bytes()).unwrap();
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let server = Arc::new(
            rustls::ServerConfig::builder_with_provider(provider)
                .with_protocol_versions(&[&rustls::version::TLS12])
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(chain, key)
                .unwrap(),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            let mut tls = rustls::StreamOwned::new(rustls::ServerConnection::new(server).unwrap(), tcp);
            let mut buf = [0u8; 2];
            tls.read_exact(&mut buf).unwrap();
            tls.write_all(&buf).unwrap();
            tls.flush().unwrap();
        });
        let cfg = client_config(
            &TlsSettings {
                verify: false,
                ..TlsSettings::default()
            },
            &[],
        )
        .unwrap();
        let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
        let tcp = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut tls = rustls::StreamOwned::new(rustls::ClientConnection::new(cfg, name).unwrap(), tcp);
        tls.write_all(b"hi").unwrap();
        let mut back = [0u8; 2];
        tls.read_exact(&mut back).unwrap();
        assert_eq!(&back, b"hi");
        assert_eq!(tls.conn.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_2));
        srv.join().unwrap();
    }
}
