# GitOps mounts and role mapping
Status: in progress

Typed mount/role configuration and initial role-mapping/policy work are in progress. Named local mounts are routed through Laravel disks by mount key. Files, search, previews, checksums, archive create/extract, CRUD mutations, links and breadcrumbs carry the mount identity; each operation authorizes the same mount and rejects symlink escapes within that root. The Svelte browser lets users switch among their accessible mounts. Integration coverage includes distinct mount roots and a test OIDC-role fixture. GitOps role loading and verified OIDC role sync are being integrated separately; run PostgreSQL integration tests against the fixture database before marking this task complete.
