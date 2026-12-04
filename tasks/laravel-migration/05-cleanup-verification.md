# Cleanup and verification
Status: complete

Removed the legacy file-server, authn, token, OIDC adapter, and HTML component package families after checking repository consumers. Sharing, usage reporting and workflow code were removed with a forward database cleanup. The previously stored `users.is_admin` and `user_mount_access` database records remain intact; automatic review rejected a proposed destructive migration removing them. They are no longer used by the GitOps authorization path.

Verification: `cargo test --workspace --all-targets` passed; the six PostgreSQL app integration tests passed serially on a disposable database; `npm run check` and `npm run build` passed. The reusable provider's real local Hydra code flow and token verification passed, as recorded in task 01. The current `file-server:gitops` container built successfully (56,828,948 bytes); its executable is 18,301,888 bytes. Fresh migrations ran successfully in a disposable PostgreSQL database and the image's `/healthz` returned 200. Large-directory and production load measurements remain future operational validation. Helm was intentionally skipped.
