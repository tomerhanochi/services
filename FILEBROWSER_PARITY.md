# File browser parity and verification

This checklist compares the current Laravel for Rust + Inertia + Svelte app with the archived [File Browser](https://github.com/filebrowser/filebrowser) feature set. It records the current code state; a checked item means implemented, with verification called out separately.

Authentication is OIDC only. There are no local passwords, signup, password reset, or machine/API tokens. Users are keyed by issuer and subject. The UI is a newly built responsive file browser, not a port of the upstream interface.

## Feature checklist

### Identity and access

- [x] OIDC login/logout and Laravel session-backed state/PKCE flow.
- [~] OIDC callback provisions a user by issuer + subject and checks issuer, audience, subject, expiry, and authorized-party claims when present. The custom driver does **not** validate the ID token signature or nonce; do not treat the current check as a production OIDC verifier.
- [x] PostgreSQL-backed users, sessions, cache, and per-user access grants; missing grants deny access.
- [x] Admin UI can grant/revoke browse, download, create, rename/move, modify, delete, share, execute-workflow, and admin capability, with optional path-prefix scope.
- [~] First admin must be promoted directly in PostgreSQL after first OIDC sign-in.
- [—] Local passwords and self-registration, per the OIDC-only requirement.
- [~] Named file workflows can be enabled by deployment configuration; execution is off by default, requires execute plus download grants, accepts no user-supplied command, and discards process output. Full command hooks and an interactive shell are not implemented.

### Browsing and file actions

- [x] Breadcrumb navigation, filename search, cursor pagination, sort controls, list/grid views, multi-select, select all, keyboard shortcut help, and responsive layout.
- [x] Single and multiple uploads, including nested folder drag/drop; create folders and empty files; edit text files; preview supported image/audio/video/PDF/text files.
- [x] Rename, move, copy, delete, explicit overwrite confirmation, streamed archive download for selected paths, and safe TAR/ZIP extraction.
- [x] Per-file SHA-256 checksums with copyable UI, guarded by download permission and mount scope.
- [~] Theme and list/grid preferences persist in browser local storage; they are not synced between devices or accounts.
- [x] Expiring public file shares, including list and revoke UI.
- [x] Path traversal and escaping symlink checks; Laravel policies enforce user grants across browse, preview, download, mutation, archive, and share operations.
- [x] Cached storage usage summary scoped to the user's Files path prefix; the deployment does not configure quota limits.
- [ ] Quota enforcement, named mounts, object storage UI, localization, and full command-hook support.

## Verification completed

- `cargo check -p file-server --bin file-server`: passed on the final source.
- `npm run check`: passed with 0 errors and 0 warnings.
- `npm run build`: passed. Current bundle: 242.98 kB JavaScript and 25.66 kB CSS (76.79 kB and 6.26 kB gzipped).
- Backend agent reports `cargo test -p file-server` and all 8 PostgreSQL-backed integration tests passed, covering access grants, path-prefix handling, symlink escapes, operation conflicts, shares, pagination, ZIP deflate extraction, and archive traversal/symlink/encryption/duplicate/size rejection.
- `helm lint charts/file-server` and `helm template files charts/file-server`: passed. The chart now uses Laravel environment names, port 8080, `/healthz`, one files PVC, secret references, and a pre-install/pre-upgrade migration Job.
- Real local Hydra OIDC flow completed against the final image: authorize redirect included state and PKCE S256; demo login and consent reached `/auth/oidc/callback`; the callback exchanged the code, provisioned the user in PostgreSQL, and redirected to `/` with a 200 `Files/Index` response. The app denied browse access before a grant and returned the authenticated page after a temporary browse/download grant. Compiled JS (239,190 bytes) and CSS (25,534 bytes) returned 200. `GET /storage/usage` returned 200 with `{usedBytes: 0, fileCount: 0, refreshAfterSeconds: 60}` for the empty test root. Container TLS trusted the dev Caddy CA through a read-only mounted cert file; system trust was not changed.
- `/healthz` returned 200. Across 20 authenticated directory-page requests, each made with a fresh curl/TLS connection through local Caddy to the app container, p50 was 8.34 ms and p95 nearest-rank was 13.89 ms (min 6.46 ms, max 15.51 ms). The directory was empty and PostgreSQL was on the same OrbStack network. Host: Apple M3 Pro, arm64; container runtime: OrbStack 29.8.2. These local smoke measurements do not represent external network latency or production load.
- Final built image tag `file-server:parity`, image ID `sha256:85f8469a147dd06e523180948bcf27888a214129157ba93c4330bd3d6d503f75`: 55,887,495 bytes (~53.30 MiB). Stripped release executable: 17,384,112 bytes (~16.56 MiB). Container starts with `serve --host 0.0.0.0 --port 8080`; migrations ran successfully, the persistent local root mounted, and `/healthz` returned 200. A `docker stats` idle sample reported 8.395 MiB memory usage and 0.04% CPU; this is the reported container memory usage, not a separate RSS measurement.

## Remaining verification and production gaps

- Validate deployment persistence and permissions with the chart's non-root uid 65532 and the target storage class. Helm template validation is not a cluster rollout.
- Add a maintained OIDC ID-token signature and nonce verification path before production.
- Evaluate production-scale directory/search performance, resource use, graceful shutdown, request throttling, backup/restore, and security behavior. Only a small local latency smoke sample and an idle resource sample have been measured; production performance remains unmeasured.

## Deployment assets

The old Axum/TOML app-only crates and config files have been removed from the current workspace. The Helm chart is migrated to the Laravel app; the local Compose Hydra/Caddy stack is also configured for `/auth/oidc/callback` and HTTPS. These deployment assets remain in the tree as part of the current app workflow.
