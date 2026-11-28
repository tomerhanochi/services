use authn::prelude::Authenticator;
use authn_oidc::prelude::OidcVerifier;
use authn_oidc_axum::prelude::SessionCookieExtractor;

pub type OidcAuthenticator = Authenticator<SessionCookieExtractor, OidcVerifier>;
pub type AppAuthenticator = OidcAuthenticator;
