//! Laravel authorization policies backed by GitOps-defined roles and verified SSO roles.
use crate::{
    gitops::{self, Grant},
    models::User,
};
use laravel::auth::{Authenticated, Authorizable};
use std::collections::BTreeSet;

struct AdminPolicy;
#[laravel::auth::policy]
impl AdminPolicy {
    pub async fn manage_users(user: &User) -> laravel::Result<bool> {
        let roles = app_roles(user.id).await?;
        Ok(roles
            .iter()
            .any(|name| gitops::config().roles.get(name).is_some_and(|r| r.admin)))
    }
}

pub async fn authorize_admin(user: &Authenticated<User>) -> laravel::Result<()> {
    user.authorize(AdminPolicy::manage_users, ()).await
}

async fn app_roles(user_id: i64) -> laravel::Result<BTreeSet<String>> {
    let role_claim = &gitops::config().oidc_roles.claim;
    let roles = laravel::db::query!("SELECT role FROM file_server_user_roles WHERE user_id = {user_id} AND role_claim = {role_claim}")
        .select_as::<String>().await?.into_iter().collect();
    Ok(gitops::config().map_provider_roles(&roles))
}

pub async fn grants(user: &Authenticated<User>, mount: &str) -> laravel::Result<Grant> {
    grants_from_roles(&app_roles(user.id).await?, mount)
}

fn grants_from_roles(roles: &BTreeSet<String>, mount: &str) -> laravel::Result<Grant> {
    if !gitops::config().mounts.contains_key(mount) {
        return Err(laravel::abort(404));
    }
    let mut result = Grant::default();
    for role in roles {
        if let Some(grant) = gitops::config()
            .roles
            .get(role)
            .and_then(|role| role.mounts.get(mount))
        {
            result.browse |= grant.browse;
            result.download |= grant.download;
            result.create |= grant.create;
            result.rename |= grant.rename;
            result.modify |= grant.modify;
            result.delete |= grant.delete;
        }
    }
    Ok(result)
}

pub async fn accessible_mounts(user: &Authenticated<User>) -> laravel::Result<Vec<String>> {
    let mut result = Vec::new();
    let roles = app_roles(user.id).await?;
    for name in gitops::config().mounts.keys() {
        if grants_from_roles(&roles, name)?.browse {
            result.push(name.clone());
        }
    }
    Ok(result)
}

pub async fn mount_path_prefix(user: &Authenticated<User>, mount: &str) -> laravel::Result<String> {
    if !grants(user, mount).await?.browse {
        return Err(laravel::abort(404));
    }
    Ok(String::new())
}

async fn require(
    user: &Authenticated<User>,
    mount: &str,
    path: &str,
    allowed: impl FnOnce(Grant) -> bool,
) -> laravel::Result<()> {
    if !allowed(grants(user, mount).await?) {
        return Err(laravel::abort(404));
    }
    crate::files::reject_symlink_path(mount, path).await
}

macro_rules! path_permission {
    ($name:ident, $field:ident) => {
        pub async fn $name(
            user: &Authenticated<User>,
            mount: &str,
            path: &str,
        ) -> laravel::Result<()> {
            require(user, mount, path, |g| g.$field).await
        }
    };
}
path_permission!(authorize_browse_path, browse);
path_permission!(authorize_download_path, download);
path_permission!(authorize_create_path, create);
path_permission!(authorize_rename_path, rename);
path_permission!(authorize_modify_path, modify);
path_permission!(authorize_delete_path, delete);

macro_rules! can_permission {
    ($name:ident, $field:ident) => {
        pub async fn $name(user: &Authenticated<User>, mount: &str) -> laravel::Result<bool> {
            Ok(grants(user, mount).await?.$field)
        }
    };
}
can_permission!(can_download, download);
can_permission!(can_create, create);
can_permission!(can_rename, rename);
can_permission!(can_modify, modify);
can_permission!(can_delete, delete);

pub async fn can_write(user: &Authenticated<User>, mount: &str) -> laravel::Result<bool> {
    let grant = grants(user, mount).await?;
    Ok(grant.create || grant.rename || grant.modify || grant.delete)
}
