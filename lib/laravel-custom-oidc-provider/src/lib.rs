//! Reusable OpenID Connect authorization-code flow for Laravel Rust applications.
//!
//! This deliberately does not implement Laravel's generic `social::Driver`: that abstraction
//! does not expose the ID-token nonce or compact signed token to a provider adapter. Instead,
//! handlers use this provider for the OIDC protocol and Laravel `Session`/`Auth` for browser
//! state and the resulting application session.

use std::{
    fmt,
    sync::{Arc, Mutex},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use openidconnect::{
    AuthorizationCode, ClaimsVerificationError, CsrfToken, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, JsonWebKey, JwsSigningAlgorithm, Nonce, OAuth2TokenResponse, PkceCodeChallenge,
    PkceCodeVerifier, SignatureVerificationError, TokenResponse,
    core::{CoreAuthenticationFlow, CoreClient, CoreJsonWebKey, CoreProviderMetadata},
    reqwest,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use subtle::ConstantTimeEq;

type DiscoveredClient = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

/// Inputs needed to discover a provider and serve logins. Populate this value from any source.
#[derive(Clone)]
pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    /// Absolute callback URL registered at the identity provider.
    pub redirect_uri: String,
    /// Optional root CA in PEM form for private OIDC deployments.
    pub ca_certificate: Option<Vec<u8>>,
    pub scopes: Vec<String>,
    pub client_auth: ClientAuth,
}

/// Token endpoint client authentication method.
#[derive(Clone, Copy, Debug, Default)]
pub enum ClientAuth {
    #[default]
    Basic,
    RequestBody,
}
impl ClientAuth {
    fn oauth(self) -> openidconnect::AuthType {
        match self {
            Self::Basic => openidconnect::AuthType::BasicAuth,
            Self::RequestBody => openidconnect::AuthType::RequestBody,
        }
    }
}

impl OidcConfig {
    pub fn new(
        issuer: impl Into<String>,
        client_id: impl Into<String>,
        redirect_uri: impl Into<String>,
    ) -> Self {
        Self {
            issuer: issuer.into(),
            client_id: client_id.into(),
            client_secret: None,
            redirect_uri: redirect_uri.into(),
            ca_certificate: None,
            scopes: vec!["openid".into(), "profile".into(), "email".into()],
            client_auth: ClientAuth::Basic,
        }
    }
}

impl fmt::Debug for OidcConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OidcConfig")
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field("redirect_uri", &self.redirect_uri)
            .field(
                "ca_certificate",
                &self.ca_certificate.as_ref().map(|_| "[configured]"),
            )
            .field("scopes", &self.scopes)
            .field("client_auth", &self.client_auth)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum OidcError {
    #[error("invalid OIDC configuration: {0}")]
    Configuration(&'static str),
    #[error("OIDC provider request failed")]
    Provider(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("OIDC callback was rejected")]
    InvalidCallback,
    #[error("OIDC ID token verification failed")]
    InvalidToken(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("OIDC provider state is unavailable")]
    StateUnavailable,
}

/// A login transaction. Store the transaction in Laravel's session before redirecting.
#[derive(Debug, Clone)]
pub struct LoginRequest {
    pub url: String,
    pub transaction: LoginTransaction,
}

/// Single-use state, nonce, and PKCE verifier persisted in Laravel's own session store.
#[derive(Clone, Serialize, Deserialize)]
pub struct LoginTransaction {
    state: String,
    nonce: String,
    pkce_verifier: String,
    issued_at: u64,
}

impl fmt::Debug for LoginTransaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginTransaction")
            .field("issued_at", &self.issued_at)
            .finish_non_exhaustive()
    }
}

impl LoginRequest {
    /// Bind the OIDC transaction to Laravel's session before redirecting the browser.
    pub fn store_in_session(&self, session: &laravel::session::Session) {
        session.put("oidc.login_transaction", &self.transaction);
    }
}

impl LoginTransaction {
    /// Remove and return the transaction from Laravel's session. Call once in the callback.
    pub fn take_from_session(session: &laravel::session::Session) -> Option<Self> {
        let transaction = session.get("oidc.login_transaction");
        session.forget("oidc.login_transaction");
        transaction
    }
}

/// OIDC identity plus every verified ID-token claim, including provider-specific roles/groups.
#[derive(Debug, Clone)]
pub struct VerifiedClaims {
    pub issuer: String,
    pub subject: String,
    pub claims: Value,
}

#[derive(Clone)]
pub struct OidcProvider(Arc<Inner>);

struct Inner {
    client: Mutex<DiscoveredClient>,
    http: reqwest::Client,
    config: OidcConfig,
}

impl OidcProvider {
    /// Discover provider metadata and signing keys at application startup.
    pub async fn discover(config: OidcConfig) -> Result<Self, OidcError> {
        let issuer_url = openidconnect::IssuerUrl::new(config.issuer.clone())
            .map_err(|_| OidcError::Configuration("issuer must be a valid HTTPS URL"))?;
        if issuer_url.url().scheme() != "https" {
            return Err(OidcError::Configuration("issuer must use HTTPS"));
        }
        if config.client_id.trim().is_empty() {
            return Err(OidcError::Configuration("client ID is required"));
        }
        let redirect_uri = openidconnect::RedirectUrl::new(config.redirect_uri.clone())
            .map_err(|_| OidcError::Configuration("redirect URI must be a valid HTTPS URL"))?;
        if redirect_uri.url().scheme() != "https" {
            return Err(OidcError::Configuration("redirect URI must use HTTPS"));
        }
        let mut builder = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20));
        if let Some(pem) = &config.ca_certificate {
            let certificate = reqwest::Certificate::from_pem(pem)
                .map_err(|error| OidcError::Provider(Box::new(error)))?;
            builder = builder.add_root_certificate(certificate);
        }
        let http = builder
            .build()
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
        let metadata = CoreProviderMetadata::discover_async(issuer_url, &http)
            .await
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
        if metadata.authorization_endpoint().url().scheme() != "https"
            || metadata.jwks_uri().url().scheme() != "https"
            || metadata
                .token_endpoint()
                .is_none_or(|url| url.url().scheme() != "https")
        {
            return Err(OidcError::Configuration(
                "discovered provider endpoints must use HTTPS",
            ));
        }
        let client = CoreClient::from_provider_metadata(
            metadata,
            openidconnect::ClientId::new(config.client_id.clone()),
            config
                .client_secret
                .as_ref()
                .map(|secret| openidconnect::ClientSecret::new(secret.clone())),
        )
        .set_redirect_uri(redirect_uri)
        .set_auth_type(config.client_auth.oauth());
        Ok(Self(Arc::new(Inner {
            client: Mutex::new(client),
            http,
            config,
        })))
    }

    /// Start a code flow. Store all four returned values in Laravel's session and consume them
    /// once on the callback before calling [`complete_login`](Self::complete_login).
    pub fn begin_login(&self) -> Result<LoginRequest, OidcError> {
        let client = self
            .0
            .client
            .lock()
            .map_err(|_| OidcError::StateUnavailable)?
            .clone();
        let (challenge, pkce) = PkceCodeChallenge::new_random_sha256();
        let mut request = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .set_pkce_challenge(challenge);
        for scope in &self.0.config.scopes {
            request = request.add_scope(openidconnect::Scope::new(scope.clone()));
        }
        let (url, state, nonce) = request.url();
        Ok(LoginRequest {
            url: url.to_string(),
            transaction: LoginTransaction {
                state: state.secret().clone(),
                nonce: nonce.secret().clone(),
                pkce_verifier: pkce.secret().clone(),
                issued_at: unix_time()?,
            },
        })
    }

    /// Exchange and fully verify a callback using transaction fields retrieved from the Laravel
    /// session. The handler must remove those fields before awaiting this function so retries
    /// cannot reuse them. State is browser-bound by Laravel's session; nonce and PKCE are checked.
    pub async fn complete_login(
        &self,
        code: &str,
        callback_state: &str,
        transaction: &LoginTransaction,
    ) -> Result<VerifiedClaims, OidcError> {
        if code.is_empty()
            || callback_state.is_empty()
            || unix_time()?
                .checked_sub(transaction.issued_at)
                .is_none_or(|age| age > 600)
            || !bool::from(
                callback_state
                    .as_bytes()
                    .ct_eq(transaction.state.as_bytes()),
            )
        {
            return Err(OidcError::InvalidCallback);
        }
        let nonce = Nonce::new(transaction.nonce.clone());
        let pkce = PkceCodeVerifier::new(transaction.pkce_verifier.clone());
        let client = self
            .0
            .client
            .lock()
            .map_err(|_| OidcError::StateUnavailable)?
            .clone();
        let response = client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .map_err(|_| OidcError::Configuration("provider has no token endpoint"))?
            .set_pkce_verifier(pkce)
            .request_async(&self.0.http)
            .await
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
        let token = response.id_token().ok_or(OidcError::InvalidCallback)?;
        macro_rules! verify_access_token_hash {
            ($verified:expr, $verifier:expr) => {
                if let Some(expected) = $verified.access_token_hash() {
                    let algorithm = token
                        .signing_alg()
                        .map_err(|error| OidcError::InvalidToken(Box::new(error)))?;
                    let key = if algorithm.uses_shared_secret() {
                        CoreJsonWebKey::new_symmetric(
                            self.0
                                .config
                                .client_secret
                                .as_ref()
                                .ok_or(OidcError::Configuration(
                                    "symmetric token requires a client secret",
                                ))?
                                .as_bytes()
                                .to_vec(),
                        )
                    } else {
                        token
                            .signing_key($verifier)
                            .map_err(|error| OidcError::InvalidToken(Box::new(error)))?
                            .clone()
                    };
                    let actual = openidconnect::AccessTokenHash::from_token(
                        response.access_token(),
                        algorithm,
                        &key,
                    )
                    .map_err(|error| OidcError::InvalidToken(Box::new(error)))?;
                    if !bool::from(
                        actual
                            .as_str()
                            .as_bytes()
                            .ct_eq(expected.as_str().as_bytes()),
                    ) {
                        return Err(OidcError::InvalidCallback);
                    }
                }
            };
        }
        let verifier = client.id_token_verifier();
        match token.claims(&verifier, &nonce) {
            Ok(verified) => verify_access_token_hash!(verified, &verifier),
            Err(ClaimsVerificationError::SignatureVerification(
                SignatureVerificationError::NoMatchingKey,
            )) => {
                self.refresh_provider().await?;
                let refreshed = self
                    .0
                    .client
                    .lock()
                    .map_err(|_| OidcError::StateUnavailable)?
                    .clone();
                let refreshed_verifier = refreshed.id_token_verifier();
                let verified = token
                    .claims(&refreshed_verifier, &nonce)
                    .map_err(|error| OidcError::InvalidToken(Box::new(error)))?;
                verify_access_token_hash!(verified, &refreshed_verifier);
            }
            Err(error) => return Err(OidcError::InvalidToken(Box::new(error))),
        }
        // The OIDC verifier has already checked issuer, audience, expiration, signature and
        // nonce against discovery's current JWKS. Keep the complete verified claim set.
        let compact_token = token.to_string();
        let parts = compact_token
            .split('.')
            .nth(1)
            .ok_or(OidcError::InvalidCallback)?
            .to_owned();
        let bytes = URL_SAFE_NO_PAD
            .decode(parts)
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
        let claims: Value =
            serde_json::from_slice(&bytes).map_err(|error| OidcError::Provider(Box::new(error)))?;
        let issuer = claims
            .get("iss")
            .and_then(Value::as_str)
            .ok_or(OidcError::InvalidCallback)?
            .to_owned();
        let subject = claims
            .get("sub")
            .and_then(Value::as_str)
            .filter(|sub| !sub.is_empty())
            .ok_or(OidcError::InvalidCallback)?
            .to_owned();
        Ok(VerifiedClaims {
            issuer,
            subject,
            claims,
        })
    }

    async fn refresh_provider(&self) -> Result<(), OidcError> {
        let issuer = openidconnect::IssuerUrl::new(self.0.config.issuer.clone())
            .map_err(|_| OidcError::Configuration("invalid issuer"))?;
        let metadata = CoreProviderMetadata::discover_async(issuer, &self.0.http)
            .await
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
        if metadata.authorization_endpoint().url().scheme() != "https"
            || metadata.jwks_uri().url().scheme() != "https"
            || metadata
                .token_endpoint()
                .is_none_or(|url| url.url().scheme() != "https")
        {
            return Err(OidcError::Configuration(
                "discovered provider endpoints must use HTTPS",
            ));
        }
        let redirect = openidconnect::RedirectUrl::new(self.0.config.redirect_uri.clone())
            .map_err(|_| OidcError::Configuration("invalid redirect URI"))?;
        let client = CoreClient::from_provider_metadata(
            metadata,
            openidconnect::ClientId::new(self.0.config.client_id.clone()),
            self.0
                .config
                .client_secret
                .as_ref()
                .map(|secret| openidconnect::ClientSecret::new(secret.clone())),
        )
        .set_redirect_uri(redirect)
        .set_auth_type(self.0.config.client_auth.oauth());
        *self
            .0
            .client
            .lock()
            .map_err(|_| OidcError::StateUnavailable)? = client;
        Ok(())
    }
}

fn unix_time() -> Result<u64, OidcError> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_secs())
        .map_err(|_| OidcError::StateUnavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_debug_redacts_credentials_and_ca() {
        let mut config = OidcConfig::new(
            "https://issuer.example",
            "client",
            "https://app.example/oidc/callback",
        );
        config.client_secret = Some("oidc-secret-value".into());
        config.ca_certificate = Some(b"private certificate".to_vec());
        let debug = format!("{config:?}");
        assert!(!debug.contains("oidc-secret-value"));
        assert!(!debug.contains("private certificate"));
    }

    #[test]
    fn config_can_be_built_without_an_environment_dependency() {
        let config = OidcConfig::new(
            "https://issuer.example",
            "client",
            "https://app.example/callback",
        );
        assert_eq!(config.issuer, "https://issuer.example");
        assert_eq!(config.scopes, ["openid", "profile", "email"]);
    }
}
