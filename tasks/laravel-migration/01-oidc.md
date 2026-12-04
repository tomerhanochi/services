# Reusable Laravel OIDC provider
Status: in progress

The standalone `laravel-custom-oidc-provider` crate has a configuration-source-independent struct, discovery, session-bound state/nonce/PKCE, signed token verification and signing-key refresh. Its basic configuration/redaction unit tests pass. Integration into the fileserver, provider-level negative/security tests and real OIDC end-to-end verification are still required; the task is not complete.
