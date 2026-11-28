use authn::prelude::Authenticate;
use authn_identity::prelude::Identity;
use authn_oidc_axum::prelude::OidcHttp;
use axum::extract::FromRef;
use axum::http::request::Parts;
use file_server_core::prelude::{AccessStore, FileService, FileStore};
use std::{error::Error, sync::Arc};

pub trait Ports: Send + Sync + 'static {
    type Files: FileStore + 'static;
    type Access: AccessStore + 'static;
    type Auth: Authenticate<Context = Parts, Identity = Identity, Error: Error + Send + 'static>
        + Send
        + Sync
        + 'static;
    fn files(&self) -> &FileService<Self::Files, Self::Access>;
    fn authenticator(&self) -> &Self::Auth;
}
pub struct AppState<P> {
    pub ports: Arc<P>,
    pub oidc: OidcHttp,
    pub css: Arc<String>,
    pub public_origin: String,
}
impl<P> Clone for AppState<P> {
    fn clone(&self) -> Self {
        Self {
            ports: self.ports.clone(),
            oidc: self.oidc.clone(),
            css: self.css.clone(),
            public_origin: self.public_origin.clone(),
        }
    }
}
impl<P> FromRef<AppState<P>> for OidcHttp {
    fn from_ref(state: &AppState<P>) -> Self {
        state.oidc.clone()
    }
}
impl<P> AppState<P> {
    /// The user's name, for pages' sign-out button, when they can sign out.
    pub(crate) fn sign_out<'a>(&self, user: &'a Identity) -> Option<&'a str> {
        Some(match user {
            Identity::User(user) => user.id.as_str(),
            Identity::Machine(machine) => machine.id.as_str(),
        })
    }
}
