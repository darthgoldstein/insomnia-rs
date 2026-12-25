//! Client TLS settings shared by HTTP, WebSocket and gRPC connections: the collection's CA certificate, a client
//! certificate, and the per-request switch that turns certificate checking off.
//!
//! A client certificate is either a PEM certificate with a PEM key (plain, or encrypted PKCS#8 unlocked with a
//! passphrase), or a PKCS#12 bundle (`.p12`, `.pfx`) holding both, unlocked with its passphrase.

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use std::sync::Arc;

/// What one connection trusts and presents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlsSettings {
    /// A PEM file of extra CA certificates to trust, besides the public roots. Empty for none.
    pub ca: String,
    /// The client certificate to present, when the server asks for one.
    pub client: Option<ClientFiles>,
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

/// The files of a client certificate and the passphrase that unlocks them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClientFiles {
    /// A PEM certificate (chain), or a PKCS#12 bundle.
    pub cert: String,
    /// A PEM private key. Empty for a PKCS#12 bundle, which holds its own key.
    pub key: String,
    /// Unlocks an encrypted key or a PKCS#12 bundle. Empty for none.
    pub passphrase: String,
}

impl ClientFiles {
    pub fn new(cert: impl Into<String>, key: impl Into<String>) -> Self {
        ClientFiles {
            cert: cert.into(),
            key: key.into(),
            passphrase: String::new(),
        }
    }

    /// Whether the certificate file is a PKCS#12 bundle, judged by its name or by having no separate key.
    pub fn is_pkcs12(&self) -> bool {
        is_bundle_path(&self.cert) || self.key.trim().is_empty()
    }
}

/// Whether a file name is that of a PKCS#12 bundle (`.p12` or `.pfx`, any case).
pub fn is_bundle_path(path: &str) -> bool {
    let lower = path.trim().to_ascii_lowercase();
    lower.ends_with(".p12") || lower.ends_with(".pfx")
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

type Identity = (Vec<CertificateDer<'static>>, PrivateKeyDer<'static>);

/// The certificate chain and private key in a client certificate's files.
pub fn load_identity(c: &ClientFiles) -> Result<Identity, String> {
    if c.is_pkcs12() {
        return load_pkcs12(c.cert.trim(), &c.passphrase);
    }
    let (cert, key) = (c.cert.trim(), c.key.trim());
    let cert_pem = std::fs::read(cert).map_err(|e| format!("Could not read client certificate {cert}: {e}"))?;
    let chain = CertificateDer::pem_slice_iter(&cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Invalid client certificate {cert}: {e}"))?;
    if chain.is_empty() {
        return Err(format!("No certificate in {cert}"));
    }
    let key_pem = std::fs::read(key).map_err(|e| format!("Could not read private key {key}: {e}"))?;
    Ok((chain, load_key(key, &key_pem, &c.passphrase)?))
}

/// A PEM private key, decrypting an encrypted PKCS#8 key with the passphrase.
fn load_key(path: &str, pem: &[u8], passphrase: &str) -> Result<PrivateKeyDer<'static>, String> {
    let text = String::from_utf8_lossy(pem);
    if text.contains("Proc-Type: 4,ENCRYPTED") {
        return Err(format!(
            "The private key {path} uses OpenSSL's older encryption, which is not supported. Convert it to an \
             encrypted PKCS#8 key with: openssl pkcs8 -topk8 -in {path} -out key-pkcs8.pem"
        ));
    }
    if !text.contains("-----BEGIN ENCRYPTED PRIVATE KEY-----") {
        return PrivateKeyDer::from_pem_slice(pem).map_err(|e| format!("Invalid private key {path}: {e}"));
    }
    if passphrase.is_empty() {
        return Err(format!("The private key {path} is encrypted: enter its passphrase"));
    }
    let (label, der) = pkcs8::der::pem::decode_vec(pem).map_err(|e| format!("Invalid private key {path}: {e}"))?;
    if label != "ENCRYPTED PRIVATE KEY" {
        return Err(format!("Invalid private key {path}: unexpected {label} block"));
    }
    let info = pkcs8::EncryptedPrivateKeyInfoRef::try_from(der.as_slice())
        .map_err(|e| format!("Invalid private key {path}: {e}"))?;
    let plain = info
        .decrypt(passphrase)
        .map_err(|_| format!("Could not unlock the private key {path}: wrong passphrase or unsupported encryption"))?;
    Ok(PrivateKeyDer::Pkcs8(plain.as_bytes().to_vec().into()))
}

/// The first private key in a PKCS#12 bundle and the certificate chain that goes with it.
fn load_pkcs12(path: &str, passphrase: &str) -> Result<Identity, String> {
    let data = std::fs::read(path).map_err(|e| format!("Could not read client certificate {path}: {e}"))?;
    let store = p12_keystore::KeyStore::from_pkcs12(&data, passphrase, p12_keystore::Pkcs12ImportPolicy::Relaxed)
        .map_err(|e| format!("Could not open the PKCS#12 bundle {path} (wrong passphrase or damaged file): {e}"))?;
    let (_, chain) = store
        .private_key_chain()
        .ok_or_else(|| format!("The PKCS#12 bundle {path} holds no private key"))?;
    let certs: Vec<CertificateDer<'static>> = chain
        .certs()
        .iter()
        .map(|c| CertificateDer::from(c.as_der().to_vec()))
        .collect();
    if certs.is_empty() {
        return Err(format!("The PKCS#12 bundle {path} holds no certificate for its key"));
    }
    Ok((certs, PrivateKeyDer::Pkcs8(chain.key().as_der().to_vec().into())))
}

/// The certificate chain and key as one PEM text, the form reqwest takes for a client identity.
pub fn identity_pem(c: &ClientFiles) -> Result<Vec<u8>, String> {
    use pkcs8::der::pem::{LineEnding, encode_string};
    let (chain, key) = load_identity(c)?;
    let mut out = String::new();
    for cert in &chain {
        out.push_str(&encode_string("CERTIFICATE", LineEnding::LF, cert.as_ref()).map_err(|e| e.to_string())?);
    }
    out.push_str(&encode_string(key_label(&key), LineEnding::LF, key.secret_der()).map_err(|e| e.to_string())?);
    Ok(out.into_bytes())
}

/// The PEM label for a kind of private key.
fn key_label(key: &PrivateKeyDer<'_>) -> &'static str {
    match key {
        PrivateKeyDer::Pkcs1(_) => "RSA PRIVATE KEY",
        PrivateKeyDer::Sec1(_) => "EC PRIVATE KEY",
        _ => "PRIVATE KEY",
    }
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
        Some(c) => {
            let (chain, key) = load_identity(c)?;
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

    /// A self-signed client certificate and its key in a PKCS#12 bundle locked with `passphrase`; returns the
    /// bundle's path and the certificate PEM.
    pub(crate) fn pkcs12_file(name: &str, passphrase: &str) -> (String, String) {
        use p12_keystore::{Certificate, KeyStore, KeyStoreEntry, PrivateKey, PrivateKeyChain};
        let c = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("certificate");
        let chain = PrivateKeyChain::new(
            "client",
            PrivateKey::from_der(&c.signing_key.serialize_der()).expect("key"),
            [Certificate::from_der(c.cert.der()).expect("certificate")],
        );
        let mut store = KeyStore::new();
        store.add_entry("client", KeyStoreEntry::PrivateKeyChain(chain));
        let bytes = store.writer(passphrase).write().expect("bundle");
        let path = std::env::temp_dir().join(format!("rustomnia-tls-{name}-{}.p12", std::process::id()));
        std::fs::write(&path, bytes).expect("write");
        (path.display().to_string(), c.cert.pem())
    }

    /// `key_pem` (a plain PKCS#8 key) encrypted with `passphrase`, as PEM.
    pub(crate) fn encrypt_key(key_pem: &str, passphrase: &str) -> String {
        let (_, der) = pkcs8::der::pem::decode_vec(key_pem.as_bytes()).expect("pem");
        let info = pkcs8::PrivateKeyInfoRef::try_from(der.as_slice()).expect("pkcs8");
        info.encrypt_with_rng(&mut p12_keystore::rand::rng(), passphrase)
            .expect("encrypt")
            .to_pem("ENCRYPTED PRIVATE KEY", pkcs8::der::pem::LineEnding::LF)
            .expect("pem")
            .to_string()
    }

    /// Write `text` to a file unique to one test.
    pub(crate) fn scratch_file(name: &str, text: &str) -> String {
        let path = std::env::temp_dir().join(format!("rustomnia-tls-{name}-{}", std::process::id()));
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
            client: Some(ClientFiles::new(c.clone(), k.clone())),
            verify: true,
        };
        assert!(s.is_custom());
        client_config(&s, &[]).expect("loads");
        let (chain, _) = load_identity(&ClientFiles::new(&c, &k)).unwrap();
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
            load_identity(&ClientFiles::new("/nonexistent/c.pem", "k"))
                .unwrap_err()
                .contains("Could not read client certificate")
        );
        let empty = scratch_file("empty.pem", "");
        assert!(
            load_identity(&ClientFiles::new(&empty, &empty))
                .unwrap_err()
                .contains("No certificate")
        );
        let (cert, _) = self_signed();
        let c = scratch_file("only-cert.pem", &cert);
        assert!(
            load_identity(&ClientFiles::new(&c, "/nonexistent/k.pem"))
                .unwrap_err()
                .contains("Could not read private key")
        );
        assert!(
            load_identity(&ClientFiles::new(&c, &c))
                .unwrap_err()
                .contains("Invalid private key")
        );
    }

    #[test]
    fn a_key_that_belongs_to_another_certificate_is_refused() {
        let (cert, _) = self_signed();
        let (_, other_key) = self_signed();
        let s = TlsSettings {
            client: Some(ClientFiles::new(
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
        let err = load_identity(&ClientFiles::new(&empty, &key)).unwrap_err();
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

    #[test]
    fn a_pkcs12_bundle_loads_with_its_passphrase_only() {
        let (bundle, cert) = pkcs12_file("bundle", "s3cret");
        let mut files = ClientFiles::new(&bundle, "");
        assert!(files.is_pkcs12());
        let err = load_identity(&files).unwrap_err();
        assert!(err.contains("wrong passphrase or damaged file"), "{err}");
        files.passphrase = "s3cret".into();
        let (chain, _) = load_identity(&files).unwrap();
        let expected = CertificateDer::from_pem_slice(cert.as_bytes()).unwrap();
        assert_eq!(chain, [expected]);
        // A .pfx name with a key file still counts as a bundle; the key file is ignored.
        assert!(ClientFiles::new("C:/certs/Client.PFX", "k.pem").is_pkcs12());
        assert!(!ClientFiles::new("c.pem", "k.pem").is_pkcs12());
    }

    #[test]
    fn a_pkcs12_bundle_without_a_key_or_with_garbage_is_refused() {
        let garbage = scratch_file("garbage.p12", "not a bundle");
        let err = load_identity(&ClientFiles {
            passphrase: "x".into(),
            ..ClientFiles::new(&garbage, "")
        })
        .unwrap_err();
        assert!(err.contains("Could not open the PKCS#12 bundle"), "{err}");
        let err = load_identity(&ClientFiles::new("/nonexistent/c.p12", "")).unwrap_err();
        assert!(err.starts_with("Could not read client certificate"), "{err}");

        let c = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let mut store = p12_keystore::KeyStore::new();
        store.add_entry(
            "ca",
            p12_keystore::KeyStoreEntry::Certificate(p12_keystore::Certificate::from_der(c.cert.der()).unwrap()),
        );
        let path = std::env::temp_dir().join(format!("rustomnia-tls-certonly-{}.p12", std::process::id()));
        std::fs::write(&path, store.writer("pw").write().unwrap()).unwrap();
        let err = load_identity(&ClientFiles {
            passphrase: "pw".into(),
            ..ClientFiles::new(path.display().to_string(), "")
        })
        .unwrap_err();
        assert!(err.contains("holds no private key"), "{err}");
    }

    #[test]
    fn an_encrypted_pkcs8_key_needs_the_right_passphrase() {
        let (cert, key) = self_signed();
        let cert = scratch_file("enc-cert.pem", &cert);
        let key = scratch_file("enc-key.pem", &encrypt_key(&key, "open sesame"));
        let mut files = ClientFiles::new(&cert, &key);
        let err = load_identity(&files).unwrap_err();
        assert!(err.contains("is encrypted: enter its passphrase"), "{err}");
        files.passphrase = "wrong".into();
        let err = load_identity(&files).unwrap_err();
        assert!(err.contains("wrong passphrase"), "{err}");
        files.passphrase = "open sesame".into();
        let (_, k) = load_identity(&files).unwrap();
        assert!(matches!(k, PrivateKeyDer::Pkcs8(_)));
        let pem = String::from_utf8(identity_pem(&files).unwrap()).unwrap();
        assert!(
            pem.contains("BEGIN CERTIFICATE") && pem.contains("BEGIN PRIVATE KEY"),
            "{pem}"
        );
    }

    #[test]
    fn an_old_style_encrypted_or_broken_key_explains_itself() {
        let (cert, _) = self_signed();
        let cert = scratch_file("old-cert.pem", &cert);
        // Assembled at run time so secret scanners do not take the test text for a real key.
        let pem = |label: &str, body: &str| format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n");
        let old = pem(
            "RSA PRIVATE KEY",
            "Proc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,00\n\nAAAA",
        );
        let key = scratch_file("old-key.pem", &old);
        let err = load_identity(&ClientFiles::new(&cert, &key)).unwrap_err();
        assert!(err.contains("openssl pkcs8 -topk8"), "{err}");
        let key = scratch_file("broken-enc-key.pem", &pem("ENCRYPTED PRIVATE KEY", "AAAA"));
        let err = load_identity(&ClientFiles {
            passphrase: "x".into(),
            ..ClientFiles::new(&cert, &key)
        })
        .unwrap_err();
        assert!(err.starts_with("Invalid private key"), "{err}");
    }

    #[test]
    fn identity_pem_labels_each_kind_of_key() {
        let (cert, key) = self_signed();
        let cert = scratch_file("label-cert.pem", &cert);
        let key = scratch_file("label-key.pem", &key);
        let pem = String::from_utf8(identity_pem(&ClientFiles::new(&cert, &key)).unwrap()).unwrap();
        assert!(pem.contains("-----BEGIN PRIVATE KEY-----"));
        assert!(identity_pem(&ClientFiles::new(&cert, "/nonexistent/k.pem")).is_err());
        assert_eq!(key_label(&PrivateKeyDer::Pkcs1(vec![1].into())), "RSA PRIVATE KEY");
        assert_eq!(key_label(&PrivateKeyDer::Sec1(vec![1].into())), "EC PRIVATE KEY");
        let broken = scratch_file(
            "broken-cert.pem",
            "-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n",
        );
        let err = load_identity(&ClientFiles::new(&broken, &key)).unwrap_err();
        assert!(err.starts_with("Invalid client certificate"), "{err}");
    }
}
