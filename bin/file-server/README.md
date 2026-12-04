# File Server

A file browser built with Laravel for Rust 0.1.6, Inertia, and Svelte. The server uses PostgreSQL for Laravel sessions/cache and user access grants, and one local directory for files.

## Authentication and setup

Authentication is OIDC only. Register this callback URL with the provider:

```text
https://files.example/auth/oidc/callback
```

Copy `.env.example` to `.env` and set a stable `APP_KEY`, `APP_URL`, PostgreSQL `DATABASE_URL`, and OIDC issuer, client, client secret, redirect URI, authorization URL, and token URL. Authorization/token endpoints must use HTTPS. Run migrations before startup:

```sh
cargo run --bin file-server -- migrate
cargo run --bin file-server -- serve
```

Run from this directory. For local frontend development use `npm ci`, then `npm run dev`; for production use `npm run build`. The container listens on `0.0.0.0:8080`. Set `FILE_SERVER_ROOT` to the persistent local file directory. Laravel sessions and cache use PostgreSQL.

On first successful sign-in the app creates a user keyed by OIDC issuer and subject; it stores no password. Access is default-deny. Promote the first administrator directly in PostgreSQL:

```sql
UPDATE users SET is_admin = true, updated_at = now()
WHERE issuer = 'https://issuer.example/' AND subject = 'provider-subject';
```

The administrator UI at `/admin/users` manages browse, download, create, rename/move, modify, delete, administrator, and optional folder-scope grants. The administrator flag is a separate application capability; it is not maintained in a roles config file.

## Local preview

The development Compose stack and the final app image are running locally. Open **https://localhost:8443**. The OIDC provider hostname is `hydra.localtest.me:8444`; it resolves to loopback without a hosts-file edit. Use the demo identity `foo@bar.com` with password `foobar`. This identity has administrator and full `Files` access in the local development database only.

Caddy's development root certificate is at `bin/file-server/.dev-caddy/caddy/pki/authorities/local/root.crt`. To avoid the browser certificate warning, import this certificate into the macOS login keychain using Keychain Access and set it to **Always Trust**. Remove that trust entry after the preview if you no longer need it. The app container uses the same certificate from a read-only mount for its Hydra token exchange.

## File browser features

- Directory navigation with breadcrumbs, search, cursor pagination, sort controls, list/grid views, multi-select, keyboard shortcuts, and drag/drop upload.
- File upload, file/folder creation, text editing, preview, rename, move, copy, delete, streamed TAR downloads, and safe TAR/ZIP extraction. Conflict handling asks before overwrite.
- Per-file SHA-256 checksums, browser previews, Laravel policy checks for file permissions, user grant management, path-prefix scoping, path traversal rejection, and escaping-symlink rejection.
- `/healthz` for container probes.

The current implementation has one local storage root. Named mounts and role mapping from OIDC claims are planned separately. See [the migration task list](../../tasks/laravel-migration/02-removals.md) for current work.

## OIDC verification limitation

Laravel's generic social driver handles the session-bound state and PKCE flow and exchanges the authorization code. The custom OIDC driver checks issuer, audience, subject, expiration, and authorized party when applicable. It currently does not verify the ID token's cryptographic signature or nonce. A successful callback test proves the local provider flow, not resistance to a malicious token issuer; production deployment requires completing verification with a maintained OIDC/JWT verifier and testing it against the chosen provider.

## Container and measured assets

The multi-stage [Containerfile](../../container/Containerfile) builds Vite assets and the release binary, then runs as uid/gid 65532 in a distroless runtime with port 8080. The image and release executable sizes, frontend bundle size, and OIDC/container smoke-test results are recorded in [the parity checklist](../../FILEBROWSER_PARITY.md).

## Tests

`cargo test -p file-server` runs unit and app tests. PostgreSQL integration cases are marked ignored and can be run with `FILE_SERVER_TEST_DATABASE_URL` pointing at a disposable test database, for example:

```sh
FILE_SERVER_TEST_DATABASE_URL=postgres://USER:PASSWORD@localhost:5432/file_server_test \
  cargo test -p file-server -- --ignored --test-threads=1
```

Never point ignored integration tests at production data; they create and remove test users, grants, and files.
