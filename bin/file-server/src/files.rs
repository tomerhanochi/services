use laravel::stream::StreamExt;
use laravel::{
    auth::Authenticated,
    http::IntoResponse,
    inertia::{Inertia, Page, props},
    prelude::*,
    storage,
};
use serde::Serialize;
use std::{
    cmp::Ordering,
    collections::BinaryHeap,
    path::PathBuf,
    sync::{OnceLock, RwLock},
};

use crate::{models::User, policies};

mod archive;
mod operations;
mod paths;
pub(crate) use paths::checked_path;
use paths::parent_path;

const MOUNT: &str = "Files";

static FILE_ROOT: OnceLock<RwLock<PathBuf>> = OnceLock::new();

pub(crate) fn configure_root(root: String) {
    let root = PathBuf::from(root);
    let root = if root.is_absolute() {
        root
    } else {
        std::env::current_dir().unwrap_or_default().join(root)
    };
    let lock = FILE_ROOT.get_or_init(|| RwLock::new(root.clone()));
    if let Ok(mut configured) = lock.write() {
        *configured = root;
    }
}

pub(crate) async fn reject_symlink_path(path: &str) -> laravel::Result<()> {
    if path_has_symlink(path).await? {
        return Err(laravel::abort(404));
    }
    Ok(())
}

pub(crate) async fn path_has_symlink(path: &str) -> laravel::Result<bool> {
    let path = checked_path(path)?;
    let root = FILE_ROOT
        .get()
        .and_then(|root| root.read().ok().map(|root| root.clone()))
        .ok_or_else(|| laravel::abort(500))?;
    laravel::task::spawn_blocking(move || -> laravel::Result<bool> {
        std::fs::create_dir_all(&root).map_err(|_| laravel::abort(500))?;
        contains_symlink(&root, &path).map_err(|_| laravel::abort(500))
    })
    .await?
}

fn contains_symlink(root: &std::path::Path, path: &str) -> std::io::Result<bool> {
    let root = std::fs::canonicalize(root)?;
    let mut current = root.clone();
    for segment in path.split('/').filter(|segment| !segment.is_empty()) {
        current.push(segment);
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => return Ok(true),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(!current.starts_with(&root))
}

/// Resolve an existing regular file below the configured disk without following symlinks.
pub(crate) async fn absolute_existing_file(path: &str) -> laravel::Result<PathBuf> {
    let path = checked_path(path)?;
    let root = FILE_ROOT
        .get()
        .and_then(|root| root.read().ok().map(|root| root.clone()))
        .ok_or_else(|| laravel::abort(500))?;
    laravel::task::spawn_blocking(move || -> laravel::Result<PathBuf> {
        let canonical_root = std::fs::canonicalize(&root).map_err(|_| laravel::abort(500))?;
        if contains_symlink(&canonical_root, &path).map_err(|_| laravel::abort(404))? {
            return Err(laravel::abort(404));
        }
        let candidate = canonical_root.join(&path);
        let metadata = std::fs::metadata(&candidate).map_err(|_| laravel::abort(404))?;
        if !metadata.is_file() {
            return Err(laravel::abort(422));
        }
        let canonical = std::fs::canonicalize(candidate).map_err(|_| laravel::abort(404))?;
        if !canonical.starts_with(&canonical_root) {
            return Err(laravel::abort(404));
        }
        Ok(canonical)
    })
    .await?
}

#[cfg(all(test, unix))]
#[test]
fn path_scope_rejects_internal_symlink_escapes() {
    let root = std::env::temp_dir().join(format!("fileserver-scope-test-{}", std::process::id()));
    let outside = root.with_extension("outside");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(root.join("restricted")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("restricted/escape")).unwrap();
    assert!(contains_symlink(&root, "restricted/escape/secret.txt").unwrap());
    assert!(!contains_symlink(&root, "restricted/ordinary.txt").unwrap());
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::remove_dir_all(&outside).unwrap();
}

#[derive(Serialize)]
struct Mount {
    name: &'static str,
}

#[derive(Serialize)]
struct PageUser {
    name: String,
    #[serde(rename = "isAdmin")]
    is_admin: bool,
}

#[derive(Clone, Serialize)]
struct Entry {
    name: String,
    path: String,
    kind: &'static str,
    size: Option<u64>,
    #[serde(rename = "modifiedAt")]
    modified_at: Option<String>,
}

#[derive(Serialize)]
struct Breadcrumb {
    label: String,
    path: String,
}

#[derive(Serialize)]
struct Permissions {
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

struct DirectoryPage {
    path: String,
    entries: Vec<Entry>,
    breadcrumbs: Vec<Breadcrumb>,
    next_cursor: Option<String>,
    has_more: bool,
}

#[laravel::query]
struct SearchQuery {
    q: Option<String>,
    cursor: Option<String>,
    limit: Option<usize>,
}

#[laravel::query]
pub(crate) struct ListQuery {
    cursor: Option<String>,
    limit: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct SortKey {
    kind: u8,
    name: String,
    path: String,
}

struct RankedEntry {
    key: SortKey,
    entry: Entry,
}

impl Eq for RankedEntry {}
impl PartialEq for RankedEntry {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
impl Ord for RankedEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key.cmp(&other.key)
    }
}
impl PartialOrd for RankedEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn routes(route: &mut laravel::routing::Router) {
    route.get("/", index);
    route.get("/files/{*path}", browse);
    route.get("/download/{*path}", download);
    route.get("/preview/{*path}", preview);
    route.get("/search", search);
    route.post("/archive", archive::download_archive);
    route.post("/extract", archive::extract_archive);
    route.post("/files/folders", operations::create_folder);
    route.post("/files/upload", operations::upload);
    route.post("/files/upload/multiple", operations::upload_multiple);
    route.post("/files/create-file", operations::create_file);
    route.post("/files/rename", operations::rename);
    route.post("/files/move", operations::move_path);
    route.post("/files/copy", operations::copy_path);
    route.post("/files/edit", operations::edit_text);
    route.delete("/files/{*path}", operations::delete_path);
}

async fn permissions(user: &Authenticated<User>) -> laravel::Result<Permissions> {
    Ok(Permissions {
        can_browse: true,
        can_download: policies::can_download(user).await?,
        can_write: policies::can_write(user).await?,
        can_create: policies::can_create(user).await?,
        can_rename: policies::can_rename(user).await?,
        can_modify: policies::can_modify(user).await?,
        can_delete: policies::can_delete(user).await?,
        can_share: policies::can_share(user).await?,
        can_execute: policies::can_execute(user).await?,
    })
}

fn page_size(requested: Option<usize>) -> usize {
    requested.unwrap_or(100).clamp(1, 200)
}

fn parse_cursor(value: Option<&str>) -> laravel::Result<Option<SortKey>> {
    let Some(value) = value else { return Ok(None) };
    let mut parts = value.splitn(3, '\0');
    let kind = parts.next().and_then(|part| part.parse::<u8>().ok());
    let name = parts.next();
    let path = parts.next();
    match (kind, name, path) {
        (Some(kind @ 0..=1), Some(name), Some(path)) if !name.is_empty() && !path.is_empty() => {
            let path = checked_path(path)?;
            Ok(Some(SortKey {
                kind,
                name: name.to_owned(),
                path,
            }))
        }
        _ => Err(laravel::abort(422)),
    }
}

fn ranked(entry: Entry) -> RankedEntry {
    let kind = u8::from(entry.kind == "file");
    let key = SortKey {
        kind,
        name: entry.name.to_lowercase(),
        path: entry.path.clone(),
    };
    RankedEntry { key, entry }
}

fn matches_search(path: &str, name: &str, prefix: &str, term: &str) -> bool {
    let in_scope = prefix.is_empty()
        || path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|suffix| suffix.starts_with('/'));
    in_scope && name.to_lowercase().contains(term)
}

fn keep_page_candidate(
    heap: &mut BinaryHeap<RankedEntry>,
    candidate: RankedEntry,
    cursor: Option<&SortKey>,
    size: usize,
) {
    if cursor.is_some_and(|cursor| candidate.key <= *cursor) {
        return;
    }
    heap.push(candidate);
    if heap.len() > size + 1 {
        heap.pop();
    }
}

fn take_page(heap: BinaryHeap<RankedEntry>, size: usize) -> (Vec<Entry>, Option<String>, bool) {
    let mut sorted = heap.into_sorted_vec();
    let has_more = sorted.len() > size;
    sorted.truncate(size);
    let next_cursor = if has_more {
        sorted.last().map(|ranked| {
            format!(
                "{}\0{}\0{}",
                ranked.key.kind, ranked.key.name, ranked.key.path
            )
        })
    } else {
        None
    };
    (
        sorted.into_iter().map(|ranked| ranked.entry).collect(),
        next_cursor,
        has_more,
    )
}

#[cfg(test)]
mod pagination_tests {
    use super::{
        Entry, RankedEntry, SortKey, keep_page_candidate, matches_search, page_size, parse_cursor,
        ranked, take_page,
    };
    use std::collections::BinaryHeap;

    fn entry(name: &str, kind: &'static str) -> Entry {
        Entry {
            name: name.to_owned(),
            path: format!("{name}.path"),
            kind,
            size: None,
            modified_at: None,
        }
    }

    #[test]
    fn keyset_pages_are_stable_and_do_not_repeat_entries() {
        let mut first = BinaryHeap::<RankedEntry>::new();
        for candidate in [
            entry("zeta.txt", "file"),
            entry("alpha", "directory"),
            entry("Beta", "file"),
        ] {
            keep_page_candidate(&mut first, ranked(candidate), None, 2);
        }
        let (first_rows, cursor, has_more) = take_page(first, 2);
        assert!(has_more);
        assert_eq!(
            first_rows
                .iter()
                .map(|row| row.name.as_str())
                .collect::<Vec<_>>(),
            ["alpha", "Beta"]
        );
        let cursor = cursor.expect("second page cursor");
        let cursor = parse_cursor(Some(&cursor)).unwrap();

        let mut second = BinaryHeap::<RankedEntry>::new();
        for candidate in [
            entry("zeta.txt", "file"),
            entry("alpha", "directory"),
            entry("Beta", "file"),
        ] {
            keep_page_candidate(&mut second, ranked(candidate), cursor.as_ref(), 2);
        }
        let (second_rows, next_cursor, has_more) = take_page(second, 2);
        assert!(!has_more);
        assert!(next_cursor.is_none());
        assert_eq!(
            second_rows
                .iter()
                .map(|row| row.name.as_str())
                .collect::<Vec<_>>(),
            ["zeta.txt"]
        );
    }

    #[test]
    fn page_size_and_cursors_are_bounded_and_validated() {
        assert_eq!(page_size(None), 100);
        assert_eq!(page_size(Some(0)), 1);
        assert_eq!(page_size(Some(5000)), 200);
        assert!(parse_cursor(Some("bad-cursor")).is_err());
        assert!(parse_cursor(Some("0\0alpha\0../outside")).is_err());
        assert_eq!(
            parse_cursor(Some("1\0beta\0folder/beta.txt")).unwrap(),
            Some(SortKey {
                kind: 1,
                name: "beta".to_owned(),
                path: "folder/beta.txt".to_owned(),
            })
        );
    }

    #[test]
    fn filtered_search_matches_case_insensitively_within_path_scope() {
        assert!(matches_search(
            "team/reports/Annual.PDF",
            "Annual.PDF",
            "team/reports",
            "annual"
        ));
        assert!(!matches_search(
            "team/reports-old/Annual.PDF",
            "Annual.PDF",
            "team/reports",
            "annual"
        ));
        assert!(!matches_search(
            "other/reports/Annual.PDF",
            "Annual.PDF",
            "team/reports",
            "annual"
        ));
    }
}

#[laravel::auth::page(home)]
pub(crate) async fn index(
    Query(query): Query<ListQuery>,
    user: Authenticated<User>,
    inertia: Inertia,
) -> laravel::Result<Page> {
    policies::authorize_browse(&user).await?;
    let path = policies::mount_path_prefix(&user).await?;
    let access = permissions(&user).await?;
    render_directory(
        inertia,
        &path,
        user.0,
        access,
        query.cursor.as_deref(),
        query.limit,
    )
    .await
}

async fn browse(
    laravel::routing::Params(path): laravel::routing::Params<String>,
    Query(query): Query<ListQuery>,
    user: Authenticated<User>,
    inertia: Inertia,
) -> laravel::Result<Page> {
    let path = checked_path(&path)?;
    policies::authorize_browse_path(&user, &path).await?;
    let access = permissions(&user).await?;
    render_directory(
        inertia,
        &path,
        user.0,
        access,
        query.cursor.as_deref(),
        query.limit,
    )
    .await
}

async fn download(
    laravel::routing::Params(path): laravel::routing::Params<String>,
    user: Authenticated<User>,
) -> laravel::Result<impl IntoResponse> {
    let path = checked_path(&path)?;
    policies::authorize_download_path(&user, &path).await?;
    storage::disk("files")?.download(&path)
}

async fn preview(
    laravel::routing::Params(path): laravel::routing::Params<String>,
    user: Authenticated<User>,
) -> laravel::Result<impl IntoResponse> {
    let path = checked_path(&path)?;
    policies::authorize_download_path(&user, &path).await?;
    storage::disk("files")?.response(&path)
}

async fn search(
    Query(query): Query<SearchQuery>,
    user: Authenticated<User>,
    inertia: Inertia,
) -> laravel::Result<Page> {
    policies::authorize_browse(&user).await?;
    let term = query.q.unwrap_or_default().trim().to_lowercase();
    if term.is_empty() {
        return Err(laravel::abort(422));
    }
    let disk = storage::disk("files")?;
    let prefix = policies::mount_path_prefix(&user).await?;
    let cursor = parse_cursor(query.cursor.as_deref())?;
    let size = page_size(query.limit);
    let mut files = disk.all_files(&prefix);
    let mut heap = BinaryHeap::with_capacity(size + 1);
    while let Some(item) = files.next().await {
        let path = item?;
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        if !matches_search(&path, &name, &prefix, &term) {
            continue;
        }
        keep_page_candidate(
            &mut heap,
            ranked(Entry {
                name,
                path,
                kind: "file",
                size: None,
                modified_at: None,
            }),
            cursor.as_ref(),
            size,
        );
    }
    let (mut rows, next_cursor, has_more) = take_page(heap, size);
    hydrate_file_metadata(&disk, &mut rows).await?;
    let permissions = permissions(&user).await?;
    Ok(inertia.render(
        "Files/Index",
        props! {
            "mount" => Mount { name: MOUNT },
            "path" => "",
            "entries" => rows,
            "breadcrumbs" => vec![Breadcrumb { label: "Search".into(), path: "/".into() }],
            "user" => Some(PageUser { name: user.name.clone(), is_admin: user.is_admin }),
            "permissions" => permissions,
            "searchQuery" => term,
            "nextCursor" => next_cursor,
            "hasMore" => has_more,
        },
    ))
}

async fn render_directory(
    inertia: Inertia,
    requested: &str,
    user: User,
    permissions: Permissions,
    cursor: Option<&str>,
    limit: Option<usize>,
) -> laravel::Result<Page> {
    let page = list_directory(requested, cursor, page_size(limit)).await?;
    Ok(inertia.render(
        "Files/Index",
        props! {
            "mount" => Mount { name: MOUNT },
            "path" => page.path,
            "entries" => page.entries,
            "breadcrumbs" => page.breadcrumbs,
            "nextCursor" => page.next_cursor,
            "hasMore" => page.has_more,
            "user" => Some(PageUser { name: user.name, is_admin: user.is_admin }),
            "permissions" => permissions,
        },
    ))
}

async fn list_directory(
    requested: &str,
    cursor: Option<&str>,
    size: usize,
) -> laravel::Result<DirectoryPage> {
    let disk = storage::disk("files")?;
    let cursor = parse_cursor(cursor)?;
    let mut heap = BinaryHeap::with_capacity(size + 1);
    let mut directories = disk.directories(requested);
    while let Some(item) = directories.next().await {
        let path = item?;
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        keep_page_candidate(
            &mut heap,
            ranked(Entry {
                name,
                path,
                kind: "directory",
                size: None,
                modified_at: None,
            }),
            cursor.as_ref(),
            size,
        );
    }
    let mut files = disk.files(requested);
    while let Some(item) = files.next().await {
        let path = item?;
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        keep_page_candidate(
            &mut heap,
            ranked(Entry {
                name,
                path,
                kind: "file",
                size: None,
                modified_at: None,
            }),
            cursor.as_ref(),
            size,
        );
    }
    let (mut rows, next_cursor, has_more) = take_page(heap, size);
    hydrate_file_metadata(&disk, &mut rows).await?;

    let mut breadcrumbs = vec![Breadcrumb {
        label: MOUNT.into(),
        path: "/".into(),
    }];
    let mut current = String::new();
    for component in requested.split('/').filter(|part| !part.is_empty()) {
        current = if current.is_empty() {
            component.to_owned()
        } else {
            format!("{current}/{component}")
        };
        breadcrumbs.push(Breadcrumb {
            label: component.to_owned(),
            path: format!("/files/{current}"),
        });
    }
    Ok(DirectoryPage {
        path: requested.to_owned(),
        entries: rows,
        breadcrumbs,
        next_cursor,
        has_more,
    })
}

async fn hydrate_file_metadata(
    disk: &laravel::storage::Disk,
    entries: &mut [Entry],
) -> laravel::Result<()> {
    for entry in entries.iter_mut().filter(|entry| entry.kind == "file") {
        reject_symlink_path(&entry.path).await?;
        let metadata = disk.metadata(&entry.path).await?;
        entry.size = Some(metadata.size);
        entry.modified_at = metadata
            .last_modified
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_secs().to_string());
    }
    Ok(())
}

pub(crate) async fn is_directory(
    disk: &laravel::storage::Disk,
    path: &str,
) -> laravel::Result<bool> {
    let parent = parent_path(path);
    let mut dirs = disk.directories(parent);
    while let Some(item) = dirs.next().await {
        if item? == path {
            return Ok(true);
        }
    }
    Ok(false)
}
