//! Declarative file-server mounts and authorization roles.
//!
//! The application owns loading configuration; this module only parses and validates values.
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FileServerConfig {
    pub oidc: OidcSettings,
    pub mounts: BTreeMap<String, Mount>,
    pub roles: BTreeMap<String, Role>,
    pub oidc_roles: OidcRoleMapping,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OidcSettings {
    pub issuer: String,
    pub client_id: String,
    pub redirect_uri: String,
    #[serde(default)]
    pub client_secret: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub ca_certificate: Option<PathBuf>,
    #[serde(default)]
    pub client_auth_post: bool,
}

// Avoid leaking client credentials in diagnostics.
impl std::fmt::Debug for OidcSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OidcSettings")
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field("redirect_uri", &self.redirect_uri)
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| "[redacted]"),
            )
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Mount {
    pub path: PathBuf,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Role {
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub mounts: BTreeMap<String, Grant>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Grant {
    pub browse: bool,
    pub download: bool,
    pub create: bool,
    pub rename: bool,
    pub modify: bool,
    pub delete: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OidcRoleMapping {
    /// Dot-separated claim path; the claim must be a string or array of strings.
    pub claim: String,
    /// Provider role name to application role names.
    pub map: BTreeMap<String, Vec<String>>,
}

impl FileServerConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.mounts.is_empty() {
            return Err("at least one mount is required".into());
        }
        for (name, mount) in &self.mounts {
            if !valid_name(name) || mount.path.as_os_str().is_empty() {
                return Err(format!("invalid mount {name:?}"));
            }
        }
        for (name, role) in &self.roles {
            if !valid_name(name) {
                return Err(format!("invalid role {name:?}"));
            }
            for mount in role.mounts.keys() {
                if !self.mounts.contains_key(mount) {
                    return Err(format!("role {name:?} references unknown mount {mount:?}"));
                }
            }
        }
        if self.oidc_roles.claim.is_empty() || self.oidc_roles.claim.split('.').any(str::is_empty) {
            return Err("OIDC role claim path must not be empty".into());
        }
        for (provider_role, roles) in &self.oidc_roles.map {
            if provider_role.is_empty() {
                return Err("OIDC role name must not be empty".into());
            }
            for role in roles {
                if !self.roles.contains_key(role) {
                    return Err(format!(
                        "OIDC role {provider_role:?} references unknown app role {role:?}"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Extract provider role names only from a verified claim; malformed claims grant nothing.
    pub fn provider_roles(&self, verified_claims: &serde_json::Value) -> BTreeSet<String> {
        let mut value = verified_claims;
        for part in self.oidc_roles.claim.split('.') {
            let Some(next) = value.get(part) else {
                return BTreeSet::new();
            };
            value = next;
        }
        let roles: BTreeSet<String> = match value {
            serde_json::Value::String(role) => BTreeSet::from([role.clone()]),
            serde_json::Value::Array(roles)
                if roles.len() <= 256 && roles.iter().all(serde_json::Value::is_string) =>
            {
                roles
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect()
            }
            _ => return BTreeSet::new(),
        };
        if roles.iter().any(|role| role.is_empty() || role.len() > 255) {
            return BTreeSet::new();
        }
        roles
    }

    /// Resolve provider roles using the current configuration on every authorization check.
    pub fn map_provider_roles(&self, roles: &BTreeSet<String>) -> BTreeSet<String> {
        roles
            .iter()
            .filter_map(|role| self.oidc_roles.map.get(role))
            .flatten()
            .cloned()
            .collect()
    }

    pub fn mapped_roles(&self, verified_claims: &serde_json::Value) -> BTreeSet<String> {
        self.map_provider_roles(&self.provider_roles(verified_claims))
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config() -> FileServerConfig {
        FileServerConfig {
            oidc: OidcSettings {
                issuer: "https://id.example".into(),
                client_id: "app".into(),
                redirect_uri: "https://app.example/auth/oidc/callback".into(),
                client_secret: None,
                scopes: vec![],
                ca_certificate: None,
                client_auth_post: false,
            },
            mounts: BTreeMap::from([(
                "docs".into(),
                Mount {
                    path: "/srv/docs".into(),
                },
            )]),
            roles: BTreeMap::from([(
                "readers".into(),
                Role {
                    admin: false,
                    mounts: BTreeMap::from([(
                        "docs".into(),
                        Grant {
                            browse: true,
                            download: true,
                            ..Default::default()
                        },
                    )]),
                },
            )]),
            oidc_roles: OidcRoleMapping {
                claim: "realm.roles".into(),
                map: BTreeMap::from([("staff".into(), vec!["readers".into()])]),
            },
        }
    }

    #[test]
    fn maps_only_configured_verified_roles_and_defaults_to_none() {
        let config = config();
        assert!(config.validate().is_ok());
        assert_eq!(
            config.mapped_roles(&json!({"realm":{"roles":["staff", "unknown"]}})),
            BTreeSet::from(["readers".into()])
        );
        assert!(
            config
                .mapped_roles(&json!({"realm":{"roles":["staff", 2]}}))
                .is_empty()
        );
        assert!(config.mapped_roles(&json!({})).is_empty());
    }

    #[test]
    fn rejects_dangling_grants_and_role_mappings() {
        let mut invalid_mount = config();
        invalid_mount
            .roles
            .get_mut("readers")
            .unwrap()
            .mounts
            .insert("unknown".into(), Grant::default());
        assert!(invalid_mount.validate().is_err());
        let mut config = config();
        config
            .oidc_roles
            .map
            .insert("staff".into(), vec!["missing".into()]);
        assert!(config.validate().is_err());
    }
}

static CONFIG: std::sync::OnceLock<FileServerConfig> = std::sync::OnceLock::new();

/// The validated configuration installed when the application starts.
pub fn config() -> &'static FileServerConfig {
    CONFIG
        .get()
        .expect("file-server configuration must be initialized before use")
}

/// Install a configuration built by the application. Tests may use a separate process per config.
pub fn install(config: FileServerConfig) -> Result<(), String> {
    config.validate()?;
    if let Some(existing) = CONFIG.get() {
        return if existing == &config {
            Ok(())
        } else {
            Err(
                "file-server configuration has already been initialized with different values"
                    .to_owned(),
            )
        };
    }
    match CONFIG.set(config) {
        Ok(()) => Ok(()),
        Err(config) if CONFIG.get() == Some(&config) => Ok(()),
        Err(_) => Err(
            "file-server configuration was initialized concurrently with different values"
                .to_owned(),
        ),
    }
}

/// Load a TOML file and resolve mount and CA paths relative to that file.
pub fn load(path: &std::path::Path) -> Result<FileServerConfig, String> {
    let source =
        std::fs::read_to_string(path).map_err(|e| format!("cannot read configuration: {e}"))?;
    let mut config: FileServerConfig =
        toml::from_str(&source).map_err(|e| format!("invalid configuration: {e}"))?;
    let base = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    for mount in config.mounts.values_mut() {
        if mount.path.is_relative() {
            mount.path = base.join(&mount.path);
        }
    }
    if let Some(ca) = &mut config.oidc.ca_certificate {
        if ca.is_relative() {
            *ca = base.join(&*ca);
        }
    }
    config.validate()?;
    Ok(config)
}

/// Replace the user's verified provider roles atomically after a successful verified login.
pub async fn sync_user_roles(user_id: i64, claims: &serde_json::Value) -> laravel::Result<()> {
    let role_names = config().provider_roles(claims);
    let role_claim = config().oidc_roles.claim.clone();
    laravel::db::transaction(async |tx| {
        laravel::db::query!(tx, "DELETE FROM file_server_user_roles WHERE user_id = {user_id}").delete().await?;
        for role in role_names {
            laravel::db::query!(tx, "INSERT INTO file_server_user_roles (user_id, role_claim, role) VALUES ({user_id}, {role_claim}, {role})").insert().await?;
        }
        Ok(())
    }).await
}
