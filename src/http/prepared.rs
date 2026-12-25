//! The fully resolved request handed to the sender, and TLS material.

/// A fully-resolved request, after variable interpolation.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: PreparedBody,
    /// (username, password) when Digest auth is selected; resolved against the server challenge at send time.
    pub digest: Option<(String, String)>,
    /// OAuth 2 token request: (token_url, client_id, client_secret, scope, grant, username, password)
    pub oauth: Option<[String; 7]>,
}

#[derive(Clone, Debug)]
pub enum PreparedBody {
    None,
    Raw(String),
    Form(Vec<(String, String)>),
    Multipart(Vec<(String, String)>),
    /// The bytes of this file, read when the request is sent.
    File(String),
}

/// TLS material for one request: optional extra CA bundle and a matching client certificate (cert PEM path, key PEM path).
#[derive(Clone, Debug, Default)]
pub struct Tls {
    pub ca: String,
    pub client: Option<crate::tls::ClientFiles>,
    /// Accept any server certificate for this request (the request's "Verify TLS certificate" switch is off).
    pub skip_verify: bool,
}
