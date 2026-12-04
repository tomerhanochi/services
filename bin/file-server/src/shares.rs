//! Public file links. The raw link token is shown only at creation time.
use crate::{files, models::User, policies};
use laravel::{
    auth::Authenticated,
    http::{Json, Request},
    model::{create, model},
    prelude::*,
    storage,
    time::Timestamp,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[model]
struct Share {
    id: i64,
    user_id: i64,
    token_hash: String,
    path: String,
    expires_at_unix: Option<i64>,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[laravel::input]
struct NewShare {
    path: String,
    expires_in_seconds: Option<i64>,
}

#[derive(Serialize)]
pub struct CreatedShare {
    url: String,
}

pub async fn create_share(
    user: Authenticated<User>,
    request: Request,
) -> laravel::Result<Json<CreatedShare>> {
    let input = request.parse::<NewShare>()?;
    let path = files::checked_path(&input.path)?;
    if path.is_empty() {
        return Err(laravel::abort(422));
    }
    policies::authorize_share_path(&user, &path).await?;
    policies::authorize_download_path(&user, &path).await?;
    // Validate the path and require an existing file before issuing a capability.
    let disk = storage::disk("files")?;
    disk.metadata(&path).await?;
    if files::is_directory(&disk, &path).await? {
        return Err(laravel::abort(422));
    }
    let expiry = match input.expires_in_seconds {
        Some(seconds) if seconds > 0 && seconds <= 31_536_000 => Some(
            now()?
                .checked_add(seconds)
                .ok_or_else(|| laravel::abort(422))?,
        ),
        Some(_) => return Err(laravel::abort(422)),
        None => None,
    };
    let token = laravel::str::random(64);
    let token_hash = digest(&token);
    let user_id = user.id;
    create!(Share {
        user_id,
        token_hash,
        path,
        expires_at_unix: expiry,
        ..
    })
    .await?;
    Ok(Json(CreatedShare {
        url: format!("/share/{token}"),
    }))
}

#[derive(Serialize)]
pub struct ShareSummary {
    id: i64,
    path: String,
    expires_at_unix: Option<i64>,
}

pub async fn list_shares(user: Authenticated<User>) -> laravel::Result<Json<Vec<ShareSummary>>> {
    policies::authorize_share(&user).await?;
    let rows = Share::query()
        .filter(Share::user_id.eq(user.id))
        .get()
        .await?;
    Ok(Json(
        rows.into_iter()
            .map(|row| ShareSummary {
                id: row.id,
                path: row.path,
                expires_at_unix: row.expires_at_unix,
            })
            .collect(),
    ))
}

pub async fn revoke_share(
    user: Authenticated<User>,
    Params(id): Params<i64>,
) -> laravel::Result<laravel::axum::http::StatusCode> {
    policies::authorize_share(&user).await?;
    let share = Share::query()
        .filter(Share::id.eq(id) & Share::user_id.eq(user.id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    share.delete().await?;
    Ok(laravel::axum::http::StatusCode::NO_CONTENT)
}

pub async fn download_share(
    Params(token): Params<String>,
) -> laravel::Result<storage::FileResponse> {
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(laravel::abort(404));
    }
    let share = Share::query()
        .filter(Share::token_hash.eq(digest(&token)))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    if let Some(expiry) = share.expires_at_unix
        && expiry <= now()?
    {
        return Err(laravel::abort(404));
    }
    // A revoked owner grant also revokes any capability created from that grant.
    let user_id = share.user_id;
    let path_prefix = laravel::db::query!("SELECT path_prefix FROM user_mount_access WHERE user_id = {user_id} AND mount_name = 'Files' AND can_share AND can_download")
        .select_one_as::<String>().await?;
    let Some(path_prefix) = path_prefix else {
        return Err(laravel::abort(404));
    };
    if !path_prefix.is_empty()
        && share.path != path_prefix
        && !share.path.starts_with(&format!("{path_prefix}/"))
    {
        return Err(laravel::abort(404));
    }
    files::reject_symlink_path(&share.path).await?;
    storage::disk("files")?.download(&share.path)
}

fn digest(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
fn now() -> laravel::Result<i64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| laravel::abort(500))?
        .as_secs() as i64)
}
