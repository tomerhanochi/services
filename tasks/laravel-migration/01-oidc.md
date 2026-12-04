# Reusable Laravel OIDC provider
Status: complete

Implemented `lib/laravel-custom-oidc-provider` as a reusable OIDC code-flow crate. Its plain `OidcConfig` can be populated from any config source; provider discovery, HTTPS enforcement, JWKS signature validation, issuer/audience/expiry/nonce checks, PKCE, callback state, `at_hash`, key refresh, and complete verified claims are handled in the crate. Login state, nonce, and PKCE verifier are stored as a single-use Laravel session transaction. The generic Laravel social driver is intentionally not used because its token abstraction hides the signed ID token and nonce required for full validation.

Integrated the provider as a lazy Laravel singleton. Unauthenticated browser requests now redirect to the login handler and directly to the discovered identity-provider authorization endpoint; JSON requests remain 401. The callback consumes the Laravel session transaction, redeems and verifies the code, maps identity by issuer/subject, synchronizes app roles from verified claims, and logs in through Laravel Auth.

Verification:

- `cargo test -p laravel-custom-oidc-provider` — 6 passed; tests include valid claims, invalid signature/nonce/issuer/audience/expiry, callback state binding/expiry, and RSA JWKS key rotation.
- `HYDRA_E2E=1 cargo test -p laravel-custom-oidc-provider --test hydra_e2e -- --ignored --nocapture` — passed against the running local Hydra using its documented demo login; redeemed and verified a real signed ID token without contacting the existing preview callback.
- `cargo test -p file-server --test app` — 3 passed, 6 database-backed tests ignored.
- `cargo check -p file-server` — passed.
