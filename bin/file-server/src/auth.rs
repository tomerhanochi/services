use laravel::{
    auth::Auth,
    http::{Query, Redirect},
    model::create,
    session::Session,
};
use laravel_custom_oidc_provider::{LoginTransaction, OidcProvider};
use serde_json::Value;

use crate::models::User;

#[laravel::query]
pub struct OidcCallbackQuery {
    code: String,
    state: String,
}

/// Start OIDC directly. Laravel's login middleware sends unauthenticated page requests here.
#[laravel::auth::page(login)]
pub async fn login(session: Session) -> laravel::Result<Redirect> {
    let provider = laravel::resolve::<OidcProvider>().await?;
    let transaction = provider.begin_login()?;
    transaction.store_in_session(&session);
    Ok(Redirect::to(transaction.url))
}

pub async fn callback(
    auth: Auth<User>,
    Query(query): Query<OidcCallbackQuery>,
    session: Session,
) -> laravel::Result<Redirect> {
    // Consume the browser-bound OIDC transaction before any network awaits, making the callback
    // single-use even when token exchange or account setup fails.
    let transaction =
        LoginTransaction::take_from_session(&session).ok_or_else(|| laravel::abort(401))?;
    let provider = laravel::resolve::<OidcProvider>().await?;
    let identity = provider
        .complete_login(&query.code, &query.state, &transaction)
        .await
        .map_err(|error| {
            tracing::warn!(error = %error, "OIDC callback rejected");
            laravel::abort(401)
        })?;
    let email = identity
        .claims
        .get("email")
        .and_then(Value::as_str)
        .filter(|_| {
            identity
                .claims
                .get("email_verified")
                .and_then(Value::as_bool)
                == Some(true)
        })
        .map(str::to_owned);
    let name = identity
        .claims
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| identity.subject.clone());
    let user = User::first_or_create(
        User::issuer.eq(identity.issuer.clone()) & User::subject.eq(identity.subject.clone()),
        create!(User {
            issuer: identity.issuer,
            subject: identity.subject,
            name,
            email,
            is_admin: false,
            ..
        }),
    )
    .await?;
    crate::gitops::sync_user_roles(user.id, &identity.claims).await?;
    auth.login(&user).await?;
    Ok(Redirect::intended(crate::files::index, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(Redirect::to("/login"))
}
