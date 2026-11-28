# File-server authentication

`configure(&AuthConfig).await` constructs OIDC runtime resources from serializable deployment inputs. OIDC is required; the application registers the login, callback, and logout handlers at its own paths.

```toml
[oidc]
issuer = "https://issuer.example"
client_id = "file-server"
redirect_uri = "https://files.example/auth/callback"
session_ttl_secs = 3600
login_ttl_secs = 600

[oidc.users]
provider-subject = "alice"
```

Verified `(issuer, subject)` pairs map to local users. Email is not an account identifier. Sessions and pending logins are bounded and process-local; a restart invalidates them. Use a single replica until a shared backend is added. Provider, issuer, and callback endpoints require HTTPS. Cookies are Secure, HttpOnly, and SameSite=Lax.

Custom bearer tokens are no longer supported. OIDC bearer access-token support has not yet been added.
