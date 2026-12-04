//! Optional end-to-end check for the local Hydra Compose stack.
//!
//! Run with `HYDRA_E2E=1 cargo test -p laravel-custom-oidc-provider --test hydra_e2e -- --ignored`.

use laravel_custom_oidc_provider::{OidcConfig, OidcProvider};
use reqwest::redirect::Policy;
use std::time::Duration;
use url::Url;

fn hidden_input(html: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\"");
    let field = html.split_once(&marker)?.1;
    let value = field.split_once("value=\"")?.1.split_once('"')?.0;
    Some(value.to_owned())
}

#[tokio::test]
#[ignore = "requires the local Hydra development stack and its demo user"]
async fn local_hydra_code_flow_exchanges_and_verifies_a_real_id_token() {
    assert_eq!(std::env::var("HYDRA_E2E").as_deref(), Ok("1"));
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ca_path = std::env::var_os("HYDRA_E2E_CA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            manifest.join("../../bin/file-server/.dev-caddy/caddy/pki/authorities/local/root.crt")
        });
    let ca = std::fs::read(ca_path).expect("read local Caddy CA");
    let issuer = std::env::var("HYDRA_E2E_ISSUER")
        .unwrap_or_else(|_| "https://hydra.localtest.me:8444/".into());
    let client_id =
        std::env::var("HYDRA_E2E_CLIENT_ID").unwrap_or_else(|_| "file-server-local".into());
    let client_secret = std::env::var("HYDRA_E2E_CLIENT_SECRET")
        .unwrap_or_else(|_| "local-development-client-secret".into());
    let redirect_uri = std::env::var("HYDRA_E2E_REDIRECT_URI")
        .unwrap_or_else(|_| "https://localhost:8443/auth/oidc/callback".into());
    let mut config = OidcConfig::new(issuer, client_id, redirect_uri);
    config.client_secret = Some(client_secret);
    config.ca_certificate = Some(ca.clone());
    config.client_auth = laravel_custom_oidc_provider::ClientAuth::RequestBody;
    let provider = OidcProvider::discover(config)
        .await
        .expect("discover the local Hydra provider");
    let login = provider.begin_login().expect("begin login");

    let root = reqwest::Certificate::from_pem(&ca).expect("parse local Caddy CA");
    // Stop before sending the browser to the existing preview callback. The returned URL
    // carries the real authorization code/state, which this test redeems directly.
    let browser = reqwest::Client::builder()
        .add_root_certificate(root)
        .cookie_store(true)
        .redirect(Policy::custom(|attempt| {
            if attempt.url().host_str() == Some("localhost") && attempt.url().port() == Some(8443) {
                attempt.stop()
            } else if attempt.previous().len() > 10 {
                attempt.error("too many OIDC redirects")
            } else {
                attempt.follow()
            }
        }))
        .timeout(Duration::from_secs(15))
        .build()
        .expect("build local browser client");

    // Hydra sends the browser to the local login form. Its sample login/consent app documents
    // the demo credentials in the form itself; no application preview is contacted.
    let response = browser
        .get(&login.url)
        .send()
        .await
        .expect("request Hydra login page");
    assert!(
        response.status().is_success(),
        "login page status: {}",
        response.status()
    );
    let login_html = response.text().await.expect("read Hydra login page");
    let login_challenge = hidden_input(&login_html, "challenge").expect("login challenge field");
    let login_csrf = hidden_input(&login_html, "_csrf").expect("login CSRF field");
    let response = browser
        .post("https://localhost:8445/login")
        .form(&[
            ("_csrf", login_csrf.as_str()),
            ("challenge", login_challenge.as_str()),
            ("email", "foo@bar.com"),
            ("password", "foobar"),
            ("submit", "Log in"),
        ])
        .send()
        .await
        .expect("submit Hydra demo login");
    assert!(
        response.status().is_success(),
        "consent page status: {}",
        response.status()
    );
    let consent_html = response.text().await.expect("read Hydra consent page");
    let consent_challenge =
        hidden_input(&consent_html, "challenge").expect("consent challenge field");
    let consent_csrf = hidden_input(&consent_html, "_csrf").expect("consent CSRF field");
    let scopes = ["openid", "email", "profile"]
        .into_iter()
        .filter(|scope| consent_html.contains(&format!("id=\"{scope}\"")))
        .map(|scope| ("grant_scope", scope))
        .collect::<Vec<_>>();
    assert!(
        scopes.iter().any(|(_, scope)| *scope == "openid"),
        "Hydra consent form did not expose the OpenID scope: {consent_html}"
    );
    let mut form = vec![
        ("_csrf", consent_csrf.as_str()),
        ("challenge", consent_challenge.as_str()),
        ("submit", "Allow access"),
    ];
    form.extend(scopes);
    let response = browser
        .post("https://localhost:8445/consent")
        .form(&form)
        .send()
        .await
        .expect("submit Hydra consent");
    let callback = response
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .expect("Hydra callback redirect");
    let callback = Url::parse(callback).expect("parse callback URL");
    assert_eq!(callback.host_str(), Some("localhost"));
    assert_eq!(callback.port(), Some(8443));
    let code = callback
        .query_pairs()
        .find(|(key, _)| key == "code")
        .map(|(_, value)| value.into_owned())
        .expect("authorization code");
    let state = callback
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
        .expect("callback state");
    let identity = provider
        .complete_login(&code, &state, &login.transaction)
        .await
        .expect("exchange code and verify signed ID token");
    assert_eq!(identity.subject, "foo@bar.com");
    assert_eq!(identity.issuer, "https://hydra.localtest.me:8444/");
}
