//! The HTTP client for nodejs.org.

use anyhow::{Context, Result};
use reqwest::{Certificate, Client};

pub fn client() -> Result<Client> {
    // The certificates of the system first: a company network can have its own one there.
    if let Ok(client) = Client::builder().build() {
        return Ok(client);
    }
    // A slim container image has no certificates.
    let bundled = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .filter_map(|certificate| Certificate::from_der(certificate).ok());
    Client::builder()
        .tls_certs_only(bundled)
        .build()
        .context("Failed to start the HTTP client")
}
