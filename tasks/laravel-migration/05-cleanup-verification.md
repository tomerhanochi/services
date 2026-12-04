# Cleanup and verification
Status: complete

Removed the legacy file-server, authn, token, OIDC adapter, and HTML component package families after checking repository consumers. Sharing, usage reporting and workflow code were removed. At the user’s request, initial-development migrations were consolidated into one, without the obsolete `users.is_admin` column or `user_mount_access` table.

Verification: `cargo test --workspace --all-targets` passed; the six PostgreSQL app integration tests passed serially on a disposable database; `npm run check` and `npm run build` passed. The reusable provider's real local Hydra code flow and token verification passed, as recorded in task 01. The current `file-server:gitops` container built successfully (56,828,948 bytes); its executable is 18,301,888 bytes. The image's `/healthz` returned 200 in an earlier build. The consolidated initial migration was applied successfully to a fresh disposable PostgreSQL database; the container image predates this migration change. Large-directory and production load measurements remain future operational validation. Helm was intentionally skipped.
