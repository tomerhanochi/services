use crate::{files, models::User, policies};
use laravel::{auth::Authenticated, http::Json, storage, stream::StreamExt};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Serialize)]
pub struct FileChecksum {
    path: String,
    sha256: String,
    bytes: u64,
}

pub async fn show(
    laravel::routing::Params((mount, path)): laravel::routing::Params<(String, String)>,
    user: Authenticated<User>,
) -> laravel::Result<Json<FileChecksum>> {
    let path = files::checked_path(&path)?;
    if path.is_empty() {
        return Err(laravel::abort(404));
    }

    // This checks the download grant, the user’s mount prefix, and every path
    // component for symlinks before opening any bytes.
    policies::authorize_download_path(&user, &mount, &path).await?;

    let mut read = storage::disk(&mount)?.read_stream(&path).await?;
    let mut hasher = Sha256::new();
    let mut bytes = 0u64;
    while let Some(chunk) = read.stream.next().await {
        let chunk = chunk?;
        bytes = bytes
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| laravel::abort(500))?;
        hasher.update(&chunk);
    }

    Ok(Json(FileChecksum {
        path,
        sha256: format!("{:x}", hasher.finalize()),
        bytes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_format_matches_standard_digest() {
        let digest = format!("{:x}", Sha256::digest(b"abc"));
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
