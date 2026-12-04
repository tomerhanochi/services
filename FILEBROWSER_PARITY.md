# File-server features and verification

The current Laravel Rust + Inertia + Svelte application is a GitOps-configured file browser. The earlier File Browser parity request was narrowed: sharing, storage usage and command workflows have been removed; Helm work is out of scope. The active work and task-specific evidence are recorded in `tasks/laravel-migration/`.

## Current features

- OIDC-only login/logout through the reusable `laravel-custom-oidc-provider` crate, with Laravel sessions, discovery, state, PKCE, nonce and signed ID-token verification. Browser requests redirect directly to the provider; API-style unauthenticated requests return 401.
- Named local mounts, application roles, per-mount permissions and OIDC provider-role mapping are defined in a TOML configuration file. Missing or malformed roles grant no access. Provider role membership refreshes at login.
- Directory browsing, search, pagination, sorting, list/grid views, multiple selection, keyboard shortcuts, uploads, create/edit/rename/move/copy/delete, previews and checksums.
- Streaming TAR downloads and bounded TAR/ZIP extraction with path and entry validation.
- English and Hebrew translations with browser detection, a persisted language picker and RTL layout support.

Sharing, storage-usage reporting, file workflows, local passwords and API tokens are intentionally absent. The old application-specific auth and HTML libraries have been removed.

## Verification

- Rust workspace tests and Svelte checks/build have passed; see the individual task files for exact commands and database test requirements.
- The reusable provider has been exercised against the local Hydra provider through real discovery, login, code exchange and signed ID-token verification. App-level login redirects and unauthenticated JSON behavior are covered by tests.
- Six PostgreSQL integration tests cover named mounts, permissions, symlink rejection, and TAR/ZIP extraction. They must run serially with a disposable database because they share temporary mount paths.
- Directory responses are bounded but each page currently scans the directory. Large-directory latency, production resource use, and persistence on target storage remain unmeasured.

The previous image and benchmark numbers described a different implementation and are not final results for the current GitOps/OIDC integration. The current `file-server:gitops` container built at 56,828,948 bytes with an 18,301,888-byte executable; its migrations and health endpoint passed against disposable PostgreSQL before the initial schema was consolidated. The consolidated migration was subsequently verified on a fresh disposable database. Helm has deliberately not been updated or verified for this revision.
