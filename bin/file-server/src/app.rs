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
            let config_path = env
                .get::<String>("FILE_SERVER_CONFIG")
                .unwrap_or_else(|| "file-server.toml".into());
            let file_config = crate::gitops::load(std::path::Path::new(&config_path))
                .unwrap_or_else(|error| panic!("invalid file-server configuration: {error}"));
            let mut filesystems = Filesystems::from_env(env);
            for (name, mount) in &file_config.mounts {
                filesystems.add_disk(
                    name,
                    LocalDisk::new(mount.path.to_string_lossy().into_owned()),
                );
            }
            crate::gitops::install(file_config).unwrap_or_else(|error| panic!("{error}"));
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
            services.singleton(|_| async move {
                let settings = crate::gitops::config().oidc.clone();
                let mut config = laravel_custom_oidc_provider::OidcConfig::new(
                    settings.issuer,
                    settings.client_id,
                    settings.redirect_uri,
                );
                config.client_secret = std::env::var("FILE_SERVER_OIDC_CLIENT_SECRET")
                    .ok()
                    .or(settings.client_secret);
                if !settings.scopes.is_empty() {
                    config.scopes = settings.scopes;
                }
                if settings.client_auth_post {
                    config.client_auth = laravel_custom_oidc_provider::ClientAuth::RequestBody;
                }
                if let Some(path) = settings.ca_certificate {
                    config.ca_certificate = Some(std::fs::read(path)?);
                }
                Ok(laravel_custom_oidc_provider::OidcProvider::discover(config).await?)
            });
        })
        .with_auth(|auth, _| {
            auth.session::<crate::models::Users>();
            auth.discover(env!("CARGO_CRATE_NAME"));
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
                route.get("/checksum/{mount}/{*path}", crate::checksum::show);
                route
                    .get("/login", crate::auth::login)
                    .middleware(RedirectIfAuthenticated);
                route.get("/auth/oidc/callback", crate::auth::callback);
                route.post("/logout", crate::auth::logout);
            });
        })
        .with_migrations(laravel::db::migrations!("database/migrations"))
}
