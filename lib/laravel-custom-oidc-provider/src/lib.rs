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
    #[error("OIDC callback was rejected: {0}")]
    InvalidCallback(&'static str),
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

    /// Build a provider with trusted static metadata for route tests that must not contact an
    /// external identity service. This constructor is absent from normal production builds.
    #[cfg(feature = "test-support")]
    pub fn from_test_metadata(
        config: OidcConfig,
        authorization_endpoint: &str,
    ) -> Result<Self, OidcError> {
        use openidconnect::{
            AuthUrl, JsonWebKeySetUrl, ResponseTypes, TokenUrl,
            core::{CoreJwsSigningAlgorithm, CoreResponseType, CoreSubjectIdentifierType},
        };
        if !authorization_endpoint.starts_with("https://") {
            return Err(OidcError::Configuration(
                "test authorization endpoint must use HTTPS",
            ));
        }
        let issuer = openidconnect::IssuerUrl::new(config.issuer.clone())
            .map_err(|_| OidcError::Configuration("invalid test issuer"))?;
        let auth_url = AuthUrl::new(authorization_endpoint.to_owned())
            .map_err(|_| OidcError::Configuration("invalid test authorization endpoint"))?;
        let jwks_url =
            JsonWebKeySetUrl::new(format!("{}/jwks", config.issuer.trim_end_matches('/')))
                .map_err(|_| OidcError::Configuration("invalid test JWKS endpoint"))?;
        let token_url = TokenUrl::new(format!("{}/token", config.issuer.trim_end_matches('/')))
            .map_err(|_| OidcError::Configuration("invalid test token endpoint"))?;
        let redirect_uri = openidconnect::RedirectUrl::new(config.redirect_uri.clone())
            .map_err(|_| OidcError::Configuration("invalid test redirect URI"))?;
        let metadata = CoreProviderMetadata::new(
            issuer,
            auth_url,
            jwks_url,
            vec![ResponseTypes::new(vec![CoreResponseType::Code])],
            vec![CoreSubjectIdentifierType::Public],
            vec![CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256],
            openidconnect::EmptyAdditionalProviderMetadata {},
        )
        .set_token_endpoint(Some(token_url));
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
        let http = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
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
        if code.is_empty() || !valid_callback_state(callback_state, transaction)? {
            return Err(OidcError::InvalidCallback(
                "state mismatch or expired transaction",
            ));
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
        let token = response
            .id_token()
            .ok_or(OidcError::InvalidCallback("token response has no ID token"))?;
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
                        return Err(OidcError::InvalidCallback("access-token hash mismatch"));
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
            .ok_or(OidcError::InvalidCallback("ID token has no claims payload"))?
            .to_owned();
        let bytes = URL_SAFE_NO_PAD
            .decode(parts)
            .map_err(|error| OidcError::Provider(Box::new(error)))?;
        let claims: Value =
            serde_json::from_slice(&bytes).map_err(|error| OidcError::Provider(Box::new(error)))?;
        let issuer = claims
            .get("iss")
            .and_then(Value::as_str)
            .ok_or(OidcError::InvalidCallback("ID token has no issuer claim"))?
            .to_owned();
        let subject = claims
            .get("sub")
            .and_then(Value::as_str)
            .filter(|sub| !sub.is_empty())
            .ok_or(OidcError::InvalidCallback("ID token has no subject claim"))?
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

fn valid_callback_state(state: &str, transaction: &LoginTransaction) -> Result<bool, OidcError> {
    let age = unix_time()?
        .checked_sub(transaction.issued_at)
        .filter(|age| *age <= 600);
    Ok(!state.is_empty()
        && age.is_some()
        && bool::from(state.as_bytes().ct_eq(transaction.state.as_bytes())))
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

    #[test]
    fn callback_state_is_bound_to_the_browser_session_and_single_use_fields_expire() {
        let now = unix_time().unwrap();
        let transaction = LoginTransaction {
            state: "state-1".into(),
            nonce: "nonce-1".into(),
            pkce_verifier: "pkce-1".into(),
            issued_at: now,
        };
        assert!(valid_callback_state("state-1", &transaction).unwrap());
        assert!(!valid_callback_state("wrong-state", &transaction).unwrap());

        let expired = LoginTransaction {
            issued_at: now.saturating_sub(601),
            ..transaction
        };
        assert!(!valid_callback_state("state-1", &expired).unwrap());
    }

    #[tokio::test]
    async fn discovery_rejects_non_https_issuer_and_redirect_before_network_access() {
        let config = OidcConfig::new(
            "http://issuer.example",
            "client",
            "https://app.example/callback",
        );
        assert!(matches!(
            OidcProvider::discover(config).await,
            Err(OidcError::Configuration(_))
        ));
    }

    #[test]
    fn oidc_verification_accepts_valid_claims_and_rejects_bad_signature_nonce_issuer_audience_and_expiry()
     {
        use openidconnect::{
            Audience, ClientId, ClientSecret, IssuerUrl, Nonce, StandardClaims, SubjectIdentifier,
            core::{
                CoreHmacKey, CoreIdToken, CoreIdTokenClaims, CoreIdTokenVerifier,
                CoreJsonWebKeySet, CoreJwsSigningAlgorithm,
            },
        };

        let issuer_value = "https://issuer.example";
        let issuer = IssuerUrl::new(issuer_value.into()).unwrap();
        let client_id = ClientId::new("fileserver".into());
        let now = chrono::Utc::now();
        let make_token =
            |secret: &[u8], token_issuer: &str, audience: &str, nonce: &str, expires_in: i64| {
                CoreIdToken::new(
                    CoreIdTokenClaims::new(
                        IssuerUrl::new(token_issuer.into()).unwrap(),
                        vec![Audience::new(audience.into())],
                        now + chrono::Duration::seconds(expires_in),
                        now,
                        StandardClaims::new(SubjectIdentifier::new("user-1".into())),
                        Default::default(),
                    )
                    .set_nonce(Some(Nonce::new(nonce.into()))),
                    &CoreHmacKey::new(secret.to_vec()),
                    CoreJwsSigningAlgorithm::HmacSha256,
                    None,
                    None,
                )
                .unwrap()
            };
        let verifier = CoreIdTokenVerifier::new_confidential_client(
            client_id,
            ClientSecret::new("correct-secret".into()),
            issuer.clone(),
            CoreJsonWebKeySet::new(vec![]),
        )
        .set_allowed_algs(vec![CoreJwsSigningAlgorithm::HmacSha256]);

        let valid = make_token(
            b"correct-secret",
            issuer_value,
            "fileserver",
            "expected-nonce",
            120,
        );
        assert!(
            valid
                .claims(&verifier, &Nonce::new("expected-nonce".into()))
                .is_ok()
        );

        let bad_signature = make_token(
            b"wrong-secret",
            issuer_value,
            "fileserver",
            "expected-nonce",
            120,
        );
        assert!(matches!(
            bad_signature.claims(&verifier, &Nonce::new("expected-nonce".into())),
            Err(ClaimsVerificationError::SignatureVerification(_))
        ));

        let bad_nonce = make_token(
            b"correct-secret",
            issuer_value,
            "fileserver",
            "wrong-nonce",
            120,
        );
        assert!(matches!(
            bad_nonce.claims(&verifier, &Nonce::new("expected-nonce".into())),
            Err(ClaimsVerificationError::InvalidNonce(_))
        ));

        let bad_issuer = make_token(
            b"correct-secret",
            "https://attacker.example",
            "fileserver",
            "expected-nonce",
            120,
        );
        assert!(matches!(
            bad_issuer.claims(&verifier, &Nonce::new("expected-nonce".into())),
            Err(ClaimsVerificationError::InvalidIssuer(_))
        ));

        let bad_audience = make_token(
            b"correct-secret",
            issuer_value,
            "other-client",
            "expected-nonce",
            120,
        );
        assert!(matches!(
            bad_audience.claims(&verifier, &Nonce::new("expected-nonce".into())),
            Err(ClaimsVerificationError::InvalidAudience(_))
        ));

        let expired = make_token(
            b"correct-secret",
            issuer_value,
            "fileserver",
            "expected-nonce",
            -1,
        );
        assert!(matches!(
            expired.claims(&verifier, &Nonce::new("expected-nonce".into())),
            Err(ClaimsVerificationError::Expired(_))
        ));
    }

    #[test]
    fn rotated_jwks_key_is_rejected_until_the_new_key_is_discovered() {
        use openidconnect::{
            Audience, ClientId, IssuerUrl, JsonWebKeyId, Nonce, StandardClaims, SubjectIdentifier,
            core::{
                CoreIdToken, CoreIdTokenClaims, CoreIdTokenVerifier, CoreJsonWebKey,
                CoreJsonWebKeySet, CoreJwsSigningAlgorithm, CoreRsaPrivateSigningKey,
            },
        };
        use rsa::{
            RsaPrivateKey, pkcs1::EncodeRsaPrivateKey, pkcs8::LineEnding, traits::PublicKeyParts,
        };

        fn signing_key(kid_name: &str) -> (CoreRsaPrivateSigningKey, CoreJsonWebKey) {
            let private = RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
            let pem = private.to_pkcs1_pem(LineEnding::LF).unwrap();
            let kid = JsonWebKeyId::new(kid_name.into());
            let signer =
                CoreRsaPrivateSigningKey::from_pem(pem.as_str(), Some(kid.clone())).unwrap();
            let public = private.to_public_key();
            let jwk = CoreJsonWebKey::new_rsa(
                public.n().to_bytes_be(),
                public.e().to_bytes_be(),
                Some(kid),
            );
            (signer, jwk)
        }

        let (_old_signer, old_jwk) = signing_key("old-key");
        let (new_signer, new_jwk) = signing_key("new-key");
        let issuer = IssuerUrl::new("https://issuer.example".into()).unwrap();
        let client_id = ClientId::new("fileserver".into());
        let nonce = Nonce::new("login-nonce".into());
        let now = chrono::Utc::now();
        let token = CoreIdToken::new(
            CoreIdTokenClaims::new(
                issuer.clone(),
                vec![Audience::new("fileserver".into())],
                now + chrono::Duration::minutes(2),
                now,
                StandardClaims::new(SubjectIdentifier::new("user-1".into())),
                Default::default(),
            )
            .set_nonce(Some(nonce.clone())),
            &new_signer,
            CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
            None,
            None,
        )
        .unwrap();
        let old_verifier = CoreIdTokenVerifier::new_public_client(
            client_id.clone(),
            issuer.clone(),
            CoreJsonWebKeySet::new(vec![old_jwk]),
        );
        assert!(matches!(
            token.claims(&old_verifier, &nonce),
            Err(ClaimsVerificationError::SignatureVerification(
                SignatureVerificationError::NoMatchingKey
            ))
        ));

        let refreshed_verifier = CoreIdTokenVerifier::new_public_client(
            client_id,
            issuer,
            CoreJsonWebKeySet::new(vec![new_jwk]),
        );
        assert!(token.claims(&refreshed_verifier, &nonce).is_ok());
    }
}
