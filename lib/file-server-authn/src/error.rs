#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Oidc(#[from] authn_oidc::prelude::OidcError),
}
