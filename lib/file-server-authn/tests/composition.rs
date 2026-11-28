use authn::prelude::{AuthOutcome, Authenticate, ExtractCredentials, Extracted};
use authn_axum::prelude::{Authn, AuthnRejection};
use authn_identity::prelude::{Identity, User, UserId};
use authn_oidc::prelude::{OidcConfig, OidcIdentity, OidcUsers, SessionId};
use axum::{
    Router,
    body::Body,
    extract::FromRequestParts,
    http::{Request, StatusCode, header::COOKIE, request::Parts},
    routing::get,
};
use std::time::{Duration, SystemTime};
use tower::ServiceExt;

struct OidcAuthConfig {
    _client: OidcConfig,
    sessions: authn_oidc::prelude::Sessions,
    store: OidcUsers,
    cookies: authn_oidc_axum::prelude::CookieSettings,
}
impl OidcAuthConfig {
    fn new(client: OidcConfig, store: OidcUsers) -> Self {
        Self {
            _client: client,
            store,
            sessions: Default::default(),
            cookies: Default::default(),
        }
    }
}

type OidcAuth = authn::prelude::Authenticator<
    authn_oidc_axum::prelude::SessionCookieExtractor,
    authn_oidc::prelude::OidcVerifier,
>;

fn authenticator(config: &OidcAuthConfig) -> OidcAuth {
    authn::prelude::Authenticator::new(
        config.cookies.extractor(),
        authn_oidc::prelude::OidcVerifier::new(config.sessions.clone(), config.store.clone()),
    )
}

fn user(id: &str) -> Identity {
    User {
        id: UserId::new(id).unwrap(),
    }
    .into()
}

fn config() -> OidcAuthConfig {
    let client = OidcConfig::new(
        "https://issuer.example",
        "client",
        "https://files.example/auth/callback",
    )
    .unwrap();
    let mut users = OidcUsers::default();
    users.insert(&client.issuer, "user-123", UserId::new("admin").unwrap());
    OidcAuthConfig::new(client, users)
}

fn request(cookie: Option<&str>) -> Parts {
    let mut builder = Request::builder();
    if let Some(value) = cookie {
        builder = builder.header(COOKIE, value);
    }
    builder.body(()).unwrap().into_parts().0
}

fn issue(config: &OidcAuthConfig) -> SessionId {
    config
        .sessions
        .issue(
            OidcIdentity {
                issuer: "https://issuer.example".into(),
                subject: "user-123".into(),
                email: None,
                email_verified: false,
            },
            SystemTime::now() + Duration::from_secs(3600),
        )
        .unwrap()
}

#[tokio::test]
async fn oidc_authenticates_into_identity() {
    let config = config();
    let auth = authenticator(&config);
    let id = issue(&config);
    let cookie = format!("theme=dark; __Host-oidc-session={}", id.expose_secret());
    assert_eq!(
        auth.authenticate(&request(Some(&cookie))).await.unwrap(),
        AuthOutcome::Authenticated(user("admin"))
    );
}

#[tokio::test]
async fn absent_cookie_is_not_applicable_and_revoked_is_rejected() {
    let config = config();
    let auth = authenticator(&config);
    assert_eq!(
        auth.authenticate(&request(None)).await.unwrap(),
        AuthOutcome::NotApplicable
    );
    let id = issue(&config);
    let cookie = format!("__Host-oidc-session={}", id.expose_secret());
    config.sessions.revoke(&id).unwrap();
    assert_eq!(
        auth.authenticate(&request(Some(&cookie))).await.unwrap(),
        AuthOutcome::Rejected
    );
}

#[tokio::test]
async fn duplicate_cookies_are_rejected() {
    let config = config();
    let auth = authenticator(&config);
    let id = issue(&config);
    let cookie = format!(
        "__Host-oidc-session={0}; __Host-oidc-session={0}",
        id.expose_secret()
    );
    assert_eq!(
        auth.authenticate(&request(Some(&cookie))).await.unwrap(),
        AuthOutcome::Rejected
    );
}

#[tokio::test]
async fn axum_extractor_rejects_unauthenticated_requests() {
    async fn handler(Authn(identity): Authn<OidcAuth>) -> String {
        format!("{identity:?}")
    }
    let config = config();
    let auth = authenticator(&config);
    let result = Authn::<OidcAuth>::from_request_parts(&mut request(None), &auth).await;
    assert!(matches!(result, Err(AuthnRejection::Unauthorized)));

    let app = Router::new().route("/", get(handler)).with_state(auth);
    let response = app
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn custom_cookie_names_and_multiple_cookie_headers_work() {
    let mut config = config();
    config.cookies = authn_oidc_axum::prelude::CookieSettings::new("files_session").unwrap();
    let id = issue(&config);
    let mut parts = request(Some("theme=dark"));
    parts.headers.append(
        COOKIE,
        format!("files_session={}", id.expose_secret())
            .parse()
            .unwrap(),
    );
    let extractor = config.cookies.extractor();
    assert!(matches!(
        extractor.extract(&parts).unwrap(),
        Extracted::Present(_)
    ));
    assert!(matches!(
        authenticator(&config).authenticate(&parts).await.unwrap(),
        AuthOutcome::Authenticated(Identity::User(_))
    ));
}

#[tokio::test]
async fn unmapped_oidc_users_are_rejected() {
    let mut config = config();
    let session = issue(&config);
    config.store = OidcUsers::default();
    let cookie = format!("__Host-oidc-session={}", session.expose_secret());
    assert_eq!(
        authenticator(&config)
            .authenticate(&request(Some(&cookie)))
            .await
            .unwrap(),
        AuthOutcome::Rejected
    );
}
