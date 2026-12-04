use laravel::{
    Application,
    auth::RedirectIfAuthenticated,
    config::{
        cache::Cache,
        filesystems::{Filesystems, LocalDisk},
        session::Driver as SessionDriver,
    },
    foundation::ApplicationBuilder,
    inertia::{self, Props, props},
    prelude::{Request, Router},
};

use crate::auth::OidcDriver;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, _request: &Request) -> laravel::Result<Props> {
        Ok(props! { "appName" => "Files" })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// Builds the Laravel application using PostgreSQL sessions and the configured local file disk.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_config(|config, env| {
            let mut filesystems = Filesystems::from_env(env);
            let root = env
                .get::<String>("FILE_SERVER_ROOT")
                .unwrap_or_else(|| "./storage/files".into());
            crate::files::configure_root(root.clone());
            crate::workflows::configure(
                env.get::<bool>("FILE_SERVER_COMMANDS_ENABLED")
                    .unwrap_or(false),
                env.get::<String>("FILE_SERVER_WORKFLOWS"),
            );
            filesystems.add_disk("files", LocalDisk::new(root));
            config.filesystems = filesystems;
            let mut cache = Cache::from_env(env);
            if env.get::<String>("APP_ENV").as_deref() == Some("testing") {
                if env.get::<String>("CACHE_STORE").is_none() {
                    cache.default = "memory".into();
                }
            } else {
                // Mutation check/write locks must coordinate across processes and replicas.
                cache.default = "database".into();
            }
            config.cache = cache;
            config.session.driver = env
                .get::<SessionDriver>("SESSION_DRIVER")
                .unwrap_or(SessionDriver::Database);
        })
        .with_services(|services| {
            services.instance(crate::models::Users);
            services
                .social()
                .extend("oidc", |_| OidcDriver::from_environment());
        })
        .with_auth(|auth, _| {
            auth.session::<crate::models::Users>();
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
        .with_routing(|routing, _| {
            routing.health("/healthz");
            routing.web(|route: &mut Router| {
                crate::files::routes(route);
                crate::admin::routes(route);
                route.get("/checksum/{*path}", crate::checksum::show);
                crate::usage::routes(route);
                crate::workflows::routes(route);
                route
                    .get("/login", crate::auth::login)
                    .middleware(RedirectIfAuthenticated);
                route.get("/auth/oidc/callback", crate::auth::callback);
                route.post("/logout", crate::auth::logout);
                route.post("/shares", crate::shares::create_share);
                route.get("/shares", crate::shares::list_shares);
                route.delete("/shares/{id}", crate::shares::revoke_share);
                route.get("/share/{token}", crate::shares::download_share);
            });
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
}
