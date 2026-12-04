# File server

A Laravel Rust 0.1.6 file browser with an Inertia/Svelte interface. Users authenticate through OIDC; PostgreSQL stores users, verified provider-role names, sessions, and the framework cache. Local passwords and API tokens are not supported.

## Configuration

Copy `file-server.example.toml` to `file-server.toml` and edit it. The file defines the OIDC issuer and client, named mounts, application roles, and a mapping from a verified OIDC role claim to application roles. Mount and optional CA certificate paths are relative to the configuration file. A missing or malformed role claim grants no roles; role grants from multiple mapped roles are combined. Roles and mounts are deployment configuration, not editable through the UI.

Copy `.env.example` to `.env`. Set `APP_URL`, `APP_KEY`, `DATABASE_URL`, `FILE_SERVER_CONFIG`, and, if needed, `FILE_SERVER_OIDC_CLIENT_SECRET`. The environment secret overrides the file's optional `oidc.client_secret`; keep secrets out of Git. Set `oidc.client_auth_post = true` in the TOML if the identity provider uses `client_secret_post`. The identity provider must allow the configured redirect URI.

The provider discovers endpoints and keys from the issuer, verifies signed ID tokens, issuer, audience, expiry, nonce, state and PKCE, and stores the login transaction in Laravel's session. A successful login replaces the user's stored provider roles. Configuration mapping is applied during authorization; changes to the provider's role membership take effect at the user's next login. Changing the configured claim path invalidates roles obtained from the previous claim until the next login.

From `bin/file-server`:

```sh
npm ci
npm run build
cargo run --bin file-server -- migrate
cargo run --bin file-server -- serve
```

Use production settings (`APP_ENV=production`, `APP_DEBUG=false`) and a stable private `APP_KEY` for deployment. The application requires PostgreSQL and a writable directory for each configured mount. The container listens on port 8080 and must be supplied the TOML configuration and mount directories, for example as read-only config and writable volumes. The reusable provider is in `lib/laravel-custom-oidc-provider`; its `OidcConfig` is independent of environment variables and files.

## Features

The Svelte interface supports English and Hebrew, directory navigation, search, cursor-based listing, sorting, list/grid views, keyboard shortcuts, uploads, editing, previews, file operations, checksums, TAR downloads and TAR/ZIP extraction. The application uses Laravel storage and policies for named mounts. Sharing links, storage-usage reporting and file workflows are not present.

Large directory pages are bounded in response size but currently scan the directory on each page. Symlink components are rejected; mount roots and local filesystem writers must be trusted because path-based checks cannot prevent hostile concurrent filesystem changes.

The initial schema is defined in one migration. Because this is an initial implementation, databases created with earlier development migrations must be reset or migrated separately; this consolidated migration is intended for a fresh database.

## Tests

Run `cargo test --workspace --all-targets` and `npm run check` from this directory. Database integration tests require a disposable PostgreSQL database and use shared temporary mount paths; run them serially:

```sh
FILE_SERVER_TEST_DATABASE_URL=postgres://USER:PASSWORD@localhost:5432/file_server_test \
  cargo test -p file-server --test app -- --ignored --test-threads=1
```

Never point these tests at production. See `tasks/laravel-migration/` for current task status and outstanding verification.
