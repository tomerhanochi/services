use crate::models::User;
use laravel::auth::Authorizable;

struct FilesPolicy;

struct AdminPolicy;

#[laravel::auth::policy]
impl AdminPolicy {
    pub fn manage_users(user: &User) -> bool {
        user.is_admin
    }
}

pub async fn authorize_admin(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(AdminPolicy::manage_users, ()).await
}

#[laravel::auth::policy]
impl FilesPolicy {
    pub async fn browse(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_browse) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn download(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_download) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn write(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_write) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn create(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_create) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn rename(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_rename) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn modify(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_modify) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn delete(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_delete) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn share(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_share) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }

    pub async fn execute(user: &User) -> laravel::Result<bool> {
        let user_id = user.id;
        Ok(laravel::db::query!("SELECT EXISTS (SELECT 1 FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_execute) AS allowed")
            .select_one_as::<bool>().await?.unwrap_or(false))
    }
}

pub async fn authorize_browse(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::browse, ()).await
}

pub async fn mount_path_prefix(
    user: &laravel::auth::Authenticated<User>,
) -> laravel::Result<String> {
    let user_id = user.id;
    Ok(laravel::db::query!("SELECT path_prefix FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files'")
        .select_one_as::<String>().await?.unwrap_or_default())
}

pub async fn authorize_browse_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_browse(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_download(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::download, ()).await
}

pub async fn authorize_download_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_download(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_write(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::write, ()).await
}

pub async fn authorize_create(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::create, ()).await
}

pub async fn authorize_rename(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::rename, ()).await
}

pub async fn authorize_modify(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::modify, ()).await
}

pub async fn authorize_delete(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::delete, ()).await
}

pub async fn authorize_write_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_write(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_create_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_create(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_rename_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_rename(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_modify_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_modify(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_delete_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_delete(user).await?;
    authorize_path(user, path).await
}

pub async fn authorize_share(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::share, ()).await
}

pub async fn authorize_execute(user: &laravel::auth::Authenticated<User>) -> laravel::Result<()> {
    user.authorize(FilesPolicy::execute, ()).await
}

pub async fn can_execute(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::execute, ()).await
}

pub async fn authorize_share_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    authorize_share(user).await?;
    authorize_path(user, path).await
}

async fn authorize_path(
    user: &laravel::auth::Authenticated<User>,
    path: &str,
) -> laravel::Result<()> {
    crate::files::reject_symlink_path(path).await?;
    let prefix = mount_path_prefix(user).await?;
    if prefix.is_empty() || path == prefix || path.starts_with(&format!("{prefix}/")) {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

pub async fn can_write(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    Ok(can_create(user).await?
        || can_rename(user).await?
        || can_modify(user).await?
        || can_delete(user).await?)
}

pub async fn can_create(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::create, ()).await
}
pub async fn can_rename(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::rename, ()).await
}
pub async fn can_modify(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::modify, ()).await
}
pub async fn can_delete(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::delete, ()).await
}

pub async fn can_download(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::download, ()).await
}

pub async fn can_share(user: &laravel::auth::Authenticated<User>) -> laravel::Result<bool> {
    user.can(FilesPolicy::share, ()).await
}
