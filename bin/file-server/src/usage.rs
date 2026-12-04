use crate::{models::User, policies};
use laravel::{auth::Authenticated, http::Json, storage, stream::StreamExt, time::ToSpan};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_FILES_PER_SCAN: usize = 1_000_000;
const CACHE_SECONDS: u64 = 60;

#[derive(Clone, Deserialize, Serialize)]
pub struct StorageUsage {
    #[serde(rename = "usedBytes")]
    used_bytes: u64,
    #[serde(rename = "fileCount")]
    file_count: usize,
    #[serde(rename = "refreshAfterSeconds")]
    refresh_after_seconds: u64,
}

pub fn routes(route: &mut laravel::routing::Router) {
    route.get("/storage/usage", show);
}

async fn show(user: Authenticated<User>) -> laravel::Result<Json<StorageUsage>> {
    policies::authorize_browse(&user).await?;
    let prefix = policies::mount_path_prefix(&user).await?;
    let key = format!(
        "file-server:storage-usage:{:x}",
        Sha256::digest(prefix.as_bytes())
    );
    let usage = laravel::cache::remember(
        &key,
        60.seconds(),
        || async move { scan_usage(prefix).await },
    )
    .await?;
    Ok(Json(usage))
}

async fn scan_usage(prefix: String) -> laravel::Result<StorageUsage> {
    let disk = storage::disk("files")?;
    let mut paths = disk.all_files(&prefix);
    let mut used_bytes = 0u64;
    let mut file_count = 0usize;
    while let Some(item) = paths.next().await {
        let path = item?;
        if !prefix.is_empty() && path != prefix && !path.starts_with(&format!("{prefix}/")) {
            continue;
        }
        file_count += 1;
        if file_count > MAX_FILES_PER_SCAN {
            return Err(laravel::abort(413));
        }
        if crate::files::path_has_symlink(&path).await? {
            continue;
        }
        let metadata = disk.metadata(&path).await?;
        used_bytes = used_bytes
            .checked_add(metadata.size)
            .ok_or_else(|| laravel::abort(413))?;
    }
    Ok(StorageUsage {
        used_bytes,
        file_count,
        refresh_after_seconds: CACHE_SECONDS,
    })
}

#[cfg(test)]
mod tests {
    use super::StorageUsage;

    #[test]
    fn usage_contract_uses_frontend_field_names() {
        let usage = serde_json::to_value(StorageUsage {
            used_bytes: 42,
            file_count: 2,
            refresh_after_seconds: 60,
        })
        .unwrap();
        assert_eq!(usage["usedBytes"], 42);
        assert_eq!(usage["fileCount"], 2);
        assert_eq!(usage["refreshAfterSeconds"], 60);
    }
}
