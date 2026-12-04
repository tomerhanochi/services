# GitOps mounts and role mapping
Status: complete

Named local mounts and application roles are defined in `file-server.toml`. Each role has explicit per-mount grants; configured OIDC claim values map to app roles, and missing/malformed claims grant nothing. The verified provider roles are replaced atomically on login, and current config is applied on authorization. The Svelte interface exposes only accessible mounts. All file routes, storage operations, archive handling, checksums and symlink checks carry the mount identity.

Verification: Rust workspace checks and library tests pass; six PostgreSQL integration tests pass serially on disposable PostgreSQL, including named-mount isolation, permission boundaries and symlink escape rejection. Real OIDC callback verification is tracked separately in task 01. Role membership from the provider refreshes on the next login.
