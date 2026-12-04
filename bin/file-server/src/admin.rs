use crate::{files, models::User, policies};
use laravel::{
    auth::Authenticated,
    http::Redirect,
    inertia::{Inertia, Page, props},
    model::model,
    prelude::*,
    time::Timestamp,
};
use serde::Serialize;

#[model(table = "user_mount_access")]
struct UserMountAccess {
    id: i64,
    user_id: i64,
    mount_name: String,
    path_prefix: String,
    can_browse: bool,
    can_download: bool,
    can_write: bool,
    can_create: bool,
    can_rename: bool,
    can_modify: bool,
    can_delete: bool,
    can_share: bool,
    can_execute: bool,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Serialize)]
struct AccessProps {
    #[serde(rename = "pathPrefix")]
    path_prefix: String,
    #[serde(rename = "canBrowse")]
    can_browse: bool,
    #[serde(rename = "canDownload")]
    can_download: bool,
    #[serde(rename = "canWrite")]
    can_write: bool,
    #[serde(rename = "canCreate")]
    can_create: bool,
    #[serde(rename = "canRename")]
    can_rename: bool,
    #[serde(rename = "canModify")]
    can_modify: bool,
    #[serde(rename = "canDelete")]
    can_delete: bool,
    #[serde(rename = "canShare")]
    can_share: bool,
    #[serde(rename = "canExecute")]
    can_execute: bool,
}

#[derive(Serialize)]
struct UserProps {
    id: i64,
    issuer: String,
    subject: String,
    name: String,
    email: Option<String>,
    #[serde(rename = "isAdmin")]
    is_admin: bool,
    access: AccessProps,
}

#[laravel::input]
#[validate(authenticated)]
struct AccessForm {
    #[serde(rename = "pathPrefix")]
    path_prefix: String,
    #[serde(rename = "canBrowse")]
    can_browse: bool,
    #[serde(rename = "canDownload")]
    can_download: bool,
    #[serde(rename = "canWrite")]
    #[serde(default)]
    can_write: Option<bool>,
    #[serde(rename = "canCreate", default)]
    can_create: Option<bool>,
    #[serde(rename = "canRename", default)]
    can_rename: Option<bool>,
    #[serde(rename = "canModify", default)]
    can_modify: Option<bool>,
    #[serde(rename = "canDelete", default)]
    can_delete: Option<bool>,
    #[serde(rename = "canShare")]
    can_share: bool,
    #[serde(rename = "canExecute", default)]
    can_execute: bool,
    #[serde(rename = "isAdmin")]
    is_admin: bool,
}

pub fn routes(route: &mut laravel::routing::Router) {
    route.get("/admin/users", index);
    route.post("/admin/users/{id}/access", update_access);
}

async fn index(user: Authenticated<User>, inertia: Inertia) -> laravel::Result<Page> {
    policies::authorize_admin(&user).await?;
    let users = User::query().get().await?;
    let grants = UserMountAccess::query()
        .filter(UserMountAccess::mount_name.eq("Files"))
        .get()
        .await?;
    let rows = users
        .into_iter()
        .map(|user| {
            let access = grants.iter().find(|grant| grant.user_id == user.id);
            UserProps {
                id: user.id,
                issuer: user.issuer,
                subject: user.subject,
                name: user.name,
                email: user.email,
                is_admin: user.is_admin,
                access: AccessProps {
                    path_prefix: access
                        .map(|grant| grant.path_prefix.clone())
                        .unwrap_or_default(),
                    can_browse: access.is_some_and(|grant| grant.can_browse),
                    can_download: access.is_some_and(|grant| grant.can_download),
                    can_write: access.is_some_and(|grant| grant.can_write),
                    can_create: access.is_some_and(|grant| grant.can_create),
                    can_rename: access.is_some_and(|grant| grant.can_rename),
                    can_modify: access.is_some_and(|grant| grant.can_modify),
                    can_delete: access.is_some_and(|grant| grant.can_delete),
                    can_share: access.is_some_and(|grant| grant.can_share),
                    can_execute: access.is_some_and(|grant| grant.can_execute),
                },
            }
        })
        .collect::<Vec<_>>();
    Ok(inertia.render(
        "Admin/Users",
        props! {
            "users" => rows,
            "user" => Some(serde_json::json!({ "name": user.name, "isAdmin": user.is_admin })),
        },
    ))
}

async fn update_access(
    user: Authenticated<User>,
    Params(id): Params<i64>,
    Valid(form): Valid<AccessForm>,
) -> laravel::Result<Redirect> {
    policies::authorize_admin(&user).await?;
    if id == user.id && !form.is_admin {
        return Err(laravel::abort(422));
    }
    User::query()
        .filter(User::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let can_browse = form.can_browse;
    let can_download = form.can_download;
    let legacy_write = form.can_write.unwrap_or(false);
    let can_create = form.can_create.unwrap_or(legacy_write);
    let can_rename = form.can_rename.unwrap_or(legacy_write);
    let can_modify = form.can_modify.unwrap_or(legacy_write);
    let can_delete = form.can_delete.unwrap_or(legacy_write);
    let can_write = can_create || can_rename || can_modify || can_delete;
    let can_share = form.can_share;
    let can_execute = form.can_execute;
    let path_prefix = files::checked_path(&form.path_prefix)?;
    laravel::db::query!("INSERT INTO user_mount_access (user_id, mount_name, path_prefix, can_browse, can_download, can_write, can_create, can_rename, can_modify, can_delete, can_share, can_execute, created_at, updated_at) VALUES ({id}, 'Files', {path_prefix}, {can_browse}, {can_download}, {can_write}, {can_create}, {can_rename}, {can_modify}, {can_delete}, {can_share}, {can_execute}, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP) ON CONFLICT (user_id, mount_name) DO UPDATE SET path_prefix = EXCLUDED.path_prefix, can_browse = EXCLUDED.can_browse, can_download = EXCLUDED.can_download, can_write = EXCLUDED.can_write, can_create = EXCLUDED.can_create, can_rename = EXCLUDED.can_rename, can_modify = EXCLUDED.can_modify, can_delete = EXCLUDED.can_delete, can_share = EXCLUDED.can_share, can_execute = EXCLUDED.can_execute, updated_at = CURRENT_TIMESTAMP")
        .insert()
        .await?;

    let is_admin = form.is_admin;
    laravel::db::query!(
        "UPDATE users SET is_admin = {is_admin}, updated_at = CURRENT_TIMESTAMP WHERE id = {id}"
    )
    .update()
    .await?;
    Ok(Redirect::to("/admin/users"))
}
