use laravel::{
    auth::{
        Auth,
        social::{self, Driver, Profile, Tokens},
    },
    http::Redirect,
    model::create,
};

use crate::models::User;

#[laravel::auth::page(login)]
pub async fn login() -> laravel::Result<Redirect> {
    social::provider("oidc")
        .scopes(["openid", "profile", "email"])
        .redirect()
}

pub async fn callback(auth: Auth<User>) -> laravel::Result<Redirect> {
    let provider_user = social::user("oidc").await?;
    let issuer = provider_user
        .raw
        .get("iss")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| laravel::abort(401))?
        .to_owned();
    let subject = provider_user.id.clone();
    let email = provider_user.verified_email().map(str::to_owned);
    let name = provider_user
        .name
        .clone()
        .unwrap_or_else(|| subject.clone());
    let identity = User::issuer.eq(issuer.clone()) & User::subject.eq(subject.clone());
    let user = User::first_or_create(
        identity,
        create!(User {
            issuer,
            subject,
            name,
            email,
            is_admin: false,
            ..
        }),
    )
    .await?;
    auth.login(&user).await?;
    Ok(Redirect::intended(crate::files::index, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(Redirect::to("/login"))
}

pub struct OidcDriver {
    issuer: String,
    client_id: String,
    authorization_url: String,
    token_url: String,
}

impl OidcDriver {
    pub fn from_environment() -> Self {
        Self {
            issuer: std::env::var("OIDC_ISSUER").unwrap_or_default(),
            client_id: std::env::var("OIDC_CLIENT_ID").unwrap_or_default(),
            authorization_url: https_endpoint("OIDC_AUTHORIZATION_URL"),
            token_url: https_endpoint("OIDC_TOKEN_URL"),
        }
    }
}

fn https_endpoint(name: &str) -> String {
    let Ok(value) = std::env::var(name) else {
        return String::new();
    };
    match url::Url::parse(&value) {
        Ok(url) if url.scheme() == "https" => value,
        _ => String::new(),
    }
}

impl Driver for OidcDriver {
    fn authorize_url(&self) -> String {
        self.authorization_url.clone()
    }
    fn token_url(&self) -> String {
        self.token_url.clone()
    }
    fn scopes(&self) -> &[&str] {
        &["openid", "profile", "email"]
    }

    async fn user(&self, tokens: &Tokens<'_>) -> Result<Profile, social::Error> {
        // Laravel exchanges the code over TLS, checks the audience, and binds state + PKCE to
        // the Laravel session. Validate the OIDC claims not checked by the generic OAuth flow.
        let claims = tokens.id_token()?;
        let invalid = || social::Error::Provider("OIDC ID token claims were invalid".into());
        if claims.get("iss").and_then(serde_json::Value::as_str) != Some(self.issuer.as_str()) {
            return Err(invalid());
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| invalid())?
            .as_secs();
        if claims
            .get("exp")
            .and_then(serde_json::Value::as_u64)
            .is_none_or(|expires| expires <= now)
        {
            return Err(invalid());
        }
        if claims
            .get("sub")
            .and_then(serde_json::Value::as_str)
            .is_none_or(str::is_empty)
        {
            return Err(invalid());
        }
        if let Some(azp) = claims.get("azp").and_then(serde_json::Value::as_str) {
            if azp != self.client_id {
                return Err(invalid());
            }
        }
        if claims
            .get("aud")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|aud| aud.len() > 1)
            && claims.get("azp").and_then(serde_json::Value::as_str)
                != Some(self.client_id.as_str())
        {
            return Err(invalid());
        }

        let id = claims["sub"].as_str().unwrap_or_default().to_owned();
        let name = claims
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let email = claims
            .get("email")
            .and_then(serde_json::Value::as_str)
            .map(|address| social::Email {
                address: address.to_owned(),
                verified: claims
                    .get("email_verified")
                    .and_then(serde_json::Value::as_bool)
                    == Some(true),
            });
        Ok(Profile {
            id,
            name,
            email,
            raw: claims,
            ..Profile::default()
        })
    }
}
