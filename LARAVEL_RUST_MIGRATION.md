# File server: Laravel Rust and Inertia plan

Research snapshot: 2026-12-04. Branch: `research/laravel-rust-fileserver`.
This is a fresh design, not a compatibility migration. The existing application is unused, so reuse is justified only where it makes the new implementation simpler or safer.

## Priorities

1. Easy to maintain and extend: prefer framework conventions and a small, coherent application over custom abstractions and micro-optimizations.
2. Low runtime resource use: measure idle and loaded memory and CPU for the entire deployed stack, including Postgres and any additional processes.
3. Fast responses: target at most 50 ms, with the measurement boundary and workload specified below.
4. Small pages: target at most 5 MB for the complete page load, including assets.
5. Small binary: target at most 20 MB for the release executable; report other deployable assets separately.

These are goals to validate, not claims that the framework already meets them. When they conflict, follow the stated priority order.

## Proposed architecture

- Start from the official Laravel Rust skeleton and its native Inertia integration: Rust route handlers return typed props to Svelte/TypeScript pages using Inertia 3 and Vite 8. This avoids a separately maintained application API. Adapt the official Rust skeleton's React frontend to Svelte and its Inertia adapter, retaining the standard tooling where practical. Use the generated root HTML view solely to bootstrap Inertia; Laravel's default root view uses MiniJinja, but application pages are Svelte components. Keep shared props small and avoid unneeded frontend packages.
- Use the framework's authentication guard and sessions with OIDC as the only sign-in. No local passwords, registration, machine principals or API tokens. Map validated issuer and subject to an application user, and express file permissions through Laravel policies. Keep identities and authorization grants in the database and express access through framework policies; access should default to denied. Do not configure roles or grants in environment settings.
- Verify whether the pinned version's social integration supports the actual OIDC provider with discovery, ID-token signature and claims, state, nonce and PKCE. The published social API describes OAuth providers and extensibility but does not establish generic OIDC support. Prefer Laravel's native social login with a small provider driver when it supports the provider; validate issuer and expiry in the driver and use the framework's state and PKCE flow. Document the framework's TLS-based token verification and other OIDC limitations.
- Use Laravel PostgreSQL connections, models and migrations, and native configuration. Existing data and migration history need not be preserved; create a clean schema. Consider database-backed sessions initially to avoid adding a Redis service; measure the impact. In-memory sessions may be simpler for a single instance but lose sessions on restart; decide based on measured resource use and desired operations.
- Use Laravel storage disks for configured local directories and framework download responses. Implement only the file operations the new product actually needs. Verify path containment, authorization, and destination overwrite behavior; add small targeted code when native storage cannot supply required semantics. Avoid rebuilding the existing layered infrastructure by default.
- Start without Inertia server-side rendering: the normal initial HTML boots the client, and subsequent Inertia requests exchange JSON. SSR adds an extra Node process and is optional; add it only if a concrete need outweighs its resource and maintenance cost. Production frontend assets still need to be built and served; measure them and include them in deployment accounting.
- Pin a tested beta framework version and lockfile. Keep the framework feature set minimal, but prioritize straightforward conventions; the official skeleton enables extra services, so remove unneeded features after confirming their dependencies. The upstream development guide currently specifies Rust 1.99+; verify against the pinned version.

## Validation and budgets

- Define a reproducible release-mode test on representative deployment hardware, with HTTPS/proxy and PostgreSQL stated. Measure authenticated home and directory requests with warm caches and a representative directory, recording p50/p95/p99 response time, concurrency, database query count, and server-side versus network time. Use p95 <= 50 ms as an initial engineering target for ordinary warm requests; separately report cold start, large directories, OIDC redirects/provider latency, and downloads. This is a proposed measurement definition, not a guaranteed end-user latency.
- Measure application and supporting-service idle and loaded RSS and CPU under the same workload. Report both app-only and total-stack figures; avoid caching or services whose complexity costs more than the measured improvement.
- Measure first-page HTML, JSON, JavaScript, CSS, fonts and images for a cold browser cache, both transferred compressed bytes and decoded bytes; measure subsequent Inertia visits separately. Target <= 5 MB total decoded resources for a representative page load, excluding the content of a file deliberately downloaded by the user. Record build asset sizes and use pagination or bounded listing for large directories.
- Measure the stripped release executable on the deployment target, record architecture and toolchain, and target <= 20 MB. Separately report frontend assets, container image, and external services; embedding assets can change executable size. Use the workspace's existing release profile as the baseline, then measure opt-in changes rather than assuming they help. Preserve a practical debugging strategy if stripping symbols.

## Implementation sequence

1. Scaffold the official Laravel Rust application inside the worktree, inspect its bundled version-matched skills/docs, enable Inertia and Postgres, and establish a minimal working page. Build production frontend assets and a release binary. Record initial executable, asset and runtime measurements immediately to expose budget problems early.
2. Prove OIDC-only login with the real provider using a framework session and focused tests for OIDC verification, session lifecycle and authorization. Decide the OIDC integration based on the actual release's capabilities.
3. Implement a small user/role/mount model using native migrations and policies, then implement browsing and downloads using native storage. Add only necessary mutation features and validation, using ordinary Laravel routes and Inertia forms.
4. Build a small set of Svelte pages with shared layouts, typed props and framework validation errors. Keep directories bounded and assets modest. Exercise authentication, authorization and file operations with focused tests.
5. Benchmark the complete application against the budgets, identify the largest measured costs, and optimize in priority order. Document the results and any misses; do not add abstraction or infrastructure solely for an unmeasured optimization.
6. Simplify build, container, deployment configuration and documentation around the resulting application. Remove unused file-server-specific code only after checking other workspace users. No data migration or legacy interface compatibility is required.

## Sources

- [Inertia integration, props, root view and SSR](https://github.com/laravel/rust-framework/blob/0.x/docs/inertia.md)
- [Laravel Rust installation and beta notice](https://github.com/laravel/rust-framework/blob/0.x/docs/installation.md)
- [Framework API and feature flags](https://docs.rs/laravel-rust/latest/laravel/)
- [Authentication, guards and policies](https://docs.rs/laravel-rust/latest/laravel/auth/)
- [Social login drivers](https://docs.rs/laravel-rust/latest/laravel/auth/social/)
- [Storage disks](https://docs.rs/laravel-rust/latest/laravel/storage/)
- [Application skeleton](https://github.com/laravel/rust)
