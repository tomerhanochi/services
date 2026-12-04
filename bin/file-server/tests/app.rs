use file_server::configure;
use laravel::{Application, model::create, testing::prelude::*};
use laravel_custom_oidc_provider::{OidcConfig, OidcProvider};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static TEST_ROOT_ID: AtomicUsize = AtomicUsize::new(0);

fn test_app() -> Application {
    configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            // Keep these feature tests independent of a developer's OIDC credentials.
            ("OIDC_CLIENT_ID", ""),
            ("OIDC_CLIENT_SECRET", ""),
            ("OIDC_REDIRECT_URI", ""),
            ("SESSION_DRIVER", "memory"),
            (
                "FILE_SERVER_CONFIG",
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/fixtures/file-server.toml"
                ),
            ),
        ])
        .with_services(|services| {
            let config = OidcConfig::new(
                "https://identity.example/",
                "files-test",
                "https://files.example/auth/oidc/callback",
            );
            services.instance(
                OidcProvider::from_test_metadata(config, "https://identity.test/authorize")
                    .expect("static OIDC test metadata"),
            );
        })
        .create()
}

// These tests create a per-test database clone through Laravel's testing harness. Keep them
// opt-in so a developer never points a destructive migration at their normal database by
// accident. Set FILE_SERVER_TEST_DATABASE_URL to a disposable PostgreSQL database and run
// `cargo test -p file-server --test app -- --ignored` to enable them.
fn postgres_test_app() -> Application {
    let database_url = std::env::var("FILE_SERVER_TEST_DATABASE_URL")
        .expect("set FILE_SERVER_TEST_DATABASE_URL to a disposable PostgreSQL database");
    let root = test_file_root();
    fs::create_dir_all(&root).expect("create temporary file root");
    configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("DATABASE_URL", database_url.as_str()),
            ("SESSION_DRIVER", "memory"),
            ("FILE_SERVER_ROOT", root.to_str().expect("UTF-8 temp path")),
            (
                "FILE_SERVER_CONFIG",
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/fixtures/file-server.toml"
                ),
            ),
            ("OIDC_CLIENT_ID", ""),
            ("OIDC_CLIENT_SECRET", ""),
            ("OIDC_REDIRECT_URI", ""),
        ])
        .with_services(|services| {
            let config = OidcConfig::new(
                "https://identity.example/",
                "files-test",
                "https://files.example/auth/oidc/callback",
            );
            services.instance(
                OidcProvider::from_test_metadata(config, "https://identity.test/authorize")
                    .expect("static OIDC test metadata"),
            );
        })
        .refresh_database()
        .create()
}

fn test_file_root() -> PathBuf {
    PathBuf::from("/tmp/file-server-test-documents")
}

fn test_photo_root() -> PathBuf {
    PathBuf::from("/tmp/file-server-test-photos")
}

fn reset_test_mounts() {
    for root in [test_file_root(), test_photo_root()] {
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create clean test mount");
    }
}

async fn write_tar(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    use async_tar::{Builder, EntryType, Header};

    let file = tokio::fs::File::create(path)
        .await
        .expect("create tar fixture");
    let mut archive = Builder::new(file);
    for (name, contents) in entries {
        let mut header = Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_entry_type(EntryType::Regular);
        header.set_cksum();
        archive
            .append_data(&mut header, name, *contents)
            .await
            .expect("append tar fixture entry");
    }
    archive.finish().await.expect("finish tar fixture");
}

async fn write_tar_symlink(path: &std::path::Path, name: &str, target: &str) {
    use async_tar::{Builder, EntryType, Header};

    let file = tokio::fs::File::create(path)
        .await
        .expect("create symlink tar fixture");
    let mut archive = Builder::new(file);
    let mut header = Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o777);
    header.set_entry_type(EntryType::Symlink);
    header
        .set_link_name(target)
        .expect("set tar symlink target");
    header.set_cksum();
    archive
        .append_data(&mut header, name, &b""[..])
        .await
        .expect("append symlink tar entry");
    archive.finish().await.expect("finish symlink tar fixture");
}

async fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    use async_zip::{Compression, ZipEntryBuilder, base::write::ZipFileWriter};

    let file = tokio::fs::File::create(path)
        .await
        .expect("create ZIP fixture");
    let mut archive = ZipFileWriter::with_tokio(file);
    for (name, contents) in entries {
        let entry = ZipEntryBuilder::new((*name).to_owned().into(), Compression::Deflate);
        archive
            .write_entry_whole(entry, contents)
            .await
            .expect("append ZIP fixture entry");
    }
    archive.close().await.expect("finish ZIP fixture");
}

async fn write_zip_symlink(path: &std::path::Path, name: &str, target: &str) {
    use async_zip::{
        AttributeCompatibility, Compression, ZipEntryBuilder, base::write::ZipFileWriter,
    };

    let file = tokio::fs::File::create(path)
        .await
        .expect("create symlink ZIP fixture");
    let mut archive = ZipFileWriter::with_tokio(file);
    let entry = ZipEntryBuilder::new(name.to_owned().into(), Compression::Deflate)
        .attribute_compatibility(AttributeCompatibility::Unix)
        .unix_permissions(0o120777);
    archive
        .write_entry_whole(entry, target.as_bytes())
        .await
        .expect("append ZIP symlink entry");
    archive.close().await.expect("finish symlink ZIP fixture");
}

fn patch_zip_encryption_flag(path: &std::path::Path) {
    let mut bytes = fs::read(path).expect("read ZIP fixture");
    let mut offset = 0;
    while offset + 30 <= bytes.len() {
        if bytes[offset..offset + 4] == *b"PK\x03\x04" {
            bytes[offset + 6] |= 1;
            break;
        }
        let Some(next) = bytes[offset + 1..]
            .windows(4)
            .position(|window| window == b"PK\x03\x04")
        else {
            break;
        };
        offset += next + 1;
    }
    let mut offset = 0;
    while offset + 46 <= bytes.len() {
        if bytes[offset..offset + 4] == *b"PK\x01\x02" {
            bytes[offset + 8] |= 1;
            break;
        }
        let Some(next) = bytes[offset + 1..]
            .windows(4)
            .position(|window| window == b"PK\x01\x02")
        else {
            break;
        };
        offset += next + 1;
    }
    fs::write(path, bytes).expect("patch ZIP encryption flags");
}

fn patch_zip_entry_size(path: &std::path::Path, name: &str, uncompressed_size: u32) {
    let mut bytes = fs::read(path).expect("read ZIP fixture");
    let mut offset = 0;
    while offset + 46 <= bytes.len() {
        if bytes[offset..offset + 4] == *b"PK\x01\x02" {
            let name_length = u16::from_le_bytes([bytes[offset + 28], bytes[offset + 29]]) as usize;
            let name_start = offset + 46;
            let name_end = name_start + name_length;
            if name_end <= bytes.len() && &bytes[name_start..name_end] == name.as_bytes() {
                bytes[offset + 24..offset + 28].copy_from_slice(&uncompressed_size.to_le_bytes());
                fs::write(path, bytes).expect("patch ZIP uncompressed size");
                return;
            }
        }
        let Some(next) = bytes[offset + 1..]
            .windows(4)
            .position(|window| window == b"PK\x01\x02")
        else {
            break;
        };
        offset += next + 1;
    }
    panic!("ZIP central directory entry not found");
}

fn patch_tar_entry_path(path: &std::path::Path, original: &str, replacement: &str) {
    let mut bytes = fs::read(path).expect("read tar fixture");
    let offset = bytes
        .windows(original.len())
        .position(|window| window == original.as_bytes())
        .expect("find tar path field");
    assert!(offset + 512 <= bytes.len());
    bytes[offset..offset + 100].fill(0);
    bytes[offset..offset + replacement.len()].copy_from_slice(replacement.as_bytes());
    bytes[offset + 148..offset + 156].fill(b' ');
    let checksum: u64 = bytes[offset..offset + 512]
        .iter()
        .map(|byte| u64::from(*byte))
        .sum();
    let checksum = format!("{checksum:06o}");
    bytes[offset + 148..offset + 154].copy_from_slice(checksum.as_bytes());
    bytes[offset + 154] = 0;
    bytes[offset + 155] = b' ';
    fs::write(path, bytes).expect("write patched tar fixture");
}

async fn seed_user(app: &Application, allow: bool) -> file_server::models::User {
    seed_user_with_provider_role(app, allow.then_some("test-editors")).await
}

async fn seed_user_with_provider_role(
    app: &Application,
    role: Option<&str>,
) -> file_server::models::User {
    app.scope(async || {
        let user = create!(file_server::models::User {
            issuer: "https://identity.example/",
            subject: format!("test-{}", TEST_ROOT_ID.fetch_add(1, Ordering::Relaxed)),
            name: "Files test user",
            email: None,
            is_admin: false,
        })
        .await
        .expect("insert test user");
        if let Some(role) = role {
            let user_id = user.id;
            let role_claim = "groups";
            laravel::db::query!("INSERT INTO file_server_user_roles (user_id, role, role_claim) VALUES ({user_id}, {role}, {role_claim})")
                .insert()
                .await
                .expect("assign configured test role");
        }
        user
    })
    .await
}

#[laravel::test(app = test_app)]
async fn anonymous_file_routes_require_authentication(app: Application) {
    for path in [
        "/",
        "/m/documents/folder",
        "/download/documents/folder/file.txt",
        "/checksum/documents/folder/file.txt",
    ] {
        app.get(path)
            .header("accept", "application/json")
            .await
            .assert_unauthorized();
    }
}

#[laravel::test(app = test_app)]
async fn login_redirects_directly_to_the_configured_oidc_authorization_endpoint(app: Application) {
    app.get("/login")
        .await
        .assert_redirect_contains("https://identity.test/authorize");
}

#[laravel::test(app = test_app)]
async fn anonymous_browser_request_redirects_to_oidc_without_a_login_page(app: Application) {
    app.get("/")
        .follow_redirects()
        .await
        .assert_redirect_contains("https://identity.test/authorize");
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn mount_policy_denies_by_default_and_allows_granted_listing_and_download(app: Application) {
    reset_test_mounts();
    let denied = seed_user(&app, false).await;
    app.get("/").acting_as(&denied).await.assert_not_found();
    app.get("/download/documents/policy.txt")
        .acting_as(&denied)
        .await
        .assert_not_found();
    app.get("/checksum/documents/policy.txt")
        .acting_as(&denied)
        .await
        .assert_not_found();

    let allowed = seed_user(&app, true).await;
    let root = test_file_root();
    fs::create_dir_all(&root).expect("create temporary file root");
    fs::write(root.join("policy.txt"), "policy test").expect("write fixture file");
    fs::create_dir_all(root.join("empty-dir")).expect("create empty archive directory");
    fs::write(root.join("source.txt"), "new contents").expect("write copy source");
    fs::create_dir_all(root.join("destination")).expect("create destination folder");
    fs::write(root.join("destination/source.txt"), "old contents")
        .expect("write existing copy target");
    app.get("/")
        .acting_as(&allowed)
        .await
        .assert_ok()
        .assert_see("policy.txt");
    app.get("/download/documents/policy.txt")
        .acting_as(&allowed)
        .await
        .assert_ok()
        .assert_see("policy test");
    let checksum = app
        .get("/checksum/documents/policy.txt")
        .acting_as(&allowed)
        .await;
    checksum.assert_ok();
    assert_eq!(checksum.json()["path"], "policy.txt");
    assert_eq!(checksum.json()["bytes"], 11);
    assert_eq!(checksum.json()["sha256"].as_str().unwrap().len(), 64);
    let archive = app
        .post("/archive")
        .acting_as(&allowed)
        .json(serde_json::json!({ "mount": "documents", "paths": ["policy.txt", "empty-dir"] }))
        .await;
    archive
        .assert_ok()
        .assert_see("policy.txt")
        .assert_see("empty-dir")
        .assert_see("policy test");
    assert_eq!(archive.header("content-type"), Some("application/x-tar"));

    app.post("/files/copy")
        .acting_as(&allowed)
        .json(serde_json::json!({ "mount": "documents", "path": "source.txt", "destination": "destination" }))
        .await
        .assert_conflict();
    app.post("/files/copy")
        .acting_as(&allowed)
        .json(serde_json::json!({ "mount": "documents", "path": "source.txt", "destination": "destination", "overwrite": true }))
        .await
        .assert_redirect();
    assert_eq!(
        fs::read_to_string(root.join("destination/source.txt")).expect("read replaced copy"),
        "new contents"
    );
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn named_mounts_list_and_mutate_only_the_selected_storage_root(app: Application) {
    reset_test_mounts();
    let user = seed_user(&app, true).await;
    let documents = test_file_root();
    let photos = test_photo_root();
    let _ = fs::remove_dir_all(&documents);
    let _ = fs::remove_dir_all(&photos);
    fs::create_dir_all(&documents).expect("create documents mount");
    fs::create_dir_all(&photos).expect("create photos mount");
    fs::write(documents.join("same-name.txt"), "document contents")
        .expect("write documents fixture");
    fs::write(photos.join("same-name.txt"), "photo contents").expect("write photos fixture");

    let documents_page = app.get("/m/documents").acting_as(&user).await;
    documents_page.assert_ok().assert_see("same-name.txt");
    let photos_page = app.get("/m/photos").acting_as(&user).await;
    photos_page.assert_ok().assert_see("same-name.txt");

    app.get("/download/documents/same-name.txt")
        .acting_as(&user)
        .await
        .assert_see("document contents");
    app.get("/download/photos/same-name.txt")
        .acting_as(&user)
        .await
        .assert_see("photo contents");
    app.get("/m/unknown")
        .acting_as(&user)
        .await
        .assert_not_found();

    app.post("/files/create-file")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "photos", "path": "", "name": "new.txt", "contents": "photo only" }))
        .await
        .assert_redirect_to("/m/photos");
    assert_eq!(
        fs::read_to_string(photos.join("new.txt")).expect("read photos file"),
        "photo only"
    );
    assert!(!documents.join("new.txt").exists());
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn create_permission_does_not_grant_rename_modify_or_delete(app: Application) {
    reset_test_mounts();
    let user = seed_user_with_provider_role(&app, Some("test-creators")).await;
    fs::create_dir_all(test_file_root().join("base")).expect("create base folder");

    app.post("/files/folders")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "base", "name": "created" }))
        .await
        .assert_redirect_to("/m/documents/base");
    app.post("/files/create-file")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "base", "name": "created.txt", "contents": "content" }))
        .await
        .assert_redirect_to("/m/documents/base");

    app.post("/files/rename")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "base/created.txt", "name": "renamed.txt" }))
        .await
        .assert_not_found();
    app.post("/files/edit")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "base/created.txt", "contents": "changed" }))
        .await
        .assert_not_found();
    app.delete("/m/documents/base/created.txt")
        .acting_as(&user)
        .await
        .assert_not_found();
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn tar_extraction_is_scoped_and_rejects_traversal_before_writing(app: Application) {
    reset_test_mounts();
    let user = seed_user(&app, true).await;
    let root = test_file_root();
    fs::create_dir_all(&root).expect("create archive test root");
    write_tar(
        &root.join("bundle.tar"),
        &[("folder/hello.txt", b"hello from tar")],
    )
    .await;

    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "bundle.tar", "destination": "unpacked" }))
        .await
        .assert_redirect_to("/m/documents/unpacked");
    assert_eq!(
        fs::read_to_string(root.join("unpacked/folder/hello.txt")).expect("extracted content"),
        "hello from tar"
    );

    write_tar(
        &root.join("malicious.tar"),
        &[
            ("safe.txt", b"must not be written"),
            ("victim.txt", b"escape"),
        ],
    )
    .await;
    patch_tar_entry_path(&root.join("malicious.tar"), "victim.txt", "../escaped.txt");
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "malicious.tar", "destination": "malicious-out" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("malicious-out/safe.txt").exists());
    assert!(!root.with_file_name("escaped.txt").exists());

    write_tar_symlink(
        &root.join("symlink.tar"),
        "linked.txt",
        "../../outside-secret.txt",
    )
    .await;
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "symlink.tar", "destination": "symlink-out" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("symlink-out/linked.txt").exists());

    let read_only = seed_user_with_provider_role(&app, Some("test-readers")).await;
    app.post("/extract")
        .acting_as(&read_only)
        .json(serde_json::json!({ "mount": "documents", "path": "bundle.tar", "destination": "denied" }))
        .await
        .assert_not_found();
    assert!(!root.join("denied/folder/hello.txt").exists());
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn zip_extraction_streams_files_and_rejects_unsafe_entries(app: Application) {
    reset_test_mounts();
    let user = seed_user(&app, true).await;
    let root = test_file_root();
    fs::create_dir_all(&root).expect("create ZIP test root");
    write_zip(
        &root.join("bundle.zip"),
        &[("folder/hello.txt", b"hello from ZIP")],
    )
    .await;
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "bundle.zip", "destination": "zip-unpacked" }))
        .await
        .assert_redirect_to("/m/documents/zip-unpacked");
    assert_eq!(
        fs::read_to_string(root.join("zip-unpacked/folder/hello.txt"))
            .expect("extracted ZIP content"),
        "hello from ZIP"
    );

    write_zip(
        &root.join("traversal.zip"),
        &[
            ("safe.txt", b"must not write"),
            ("../escape.txt", b"escape"),
        ],
    )
    .await;
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "traversal.zip", "destination": "zip-traversal" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("zip-traversal/safe.txt").exists());

    write_zip_symlink(
        &root.join("symlink.zip"),
        "linked.txt",
        "../../outside-secret.txt",
    )
    .await;
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "symlink.zip", "destination": "zip-symlink" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("zip-symlink/linked.txt").exists());

    write_zip(&root.join("encrypted.zip"), &[("secret.txt", b"secret")]).await;
    patch_zip_encryption_flag(&root.join("encrypted.zip"));
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "encrypted.zip", "destination": "zip-encrypted" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("zip-encrypted/secret.txt").exists());

    write_zip(
        &root.join("duplicates.zip"),
        &[("same.txt", b"first"), ("same.txt", b"second")],
    )
    .await;
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "duplicates.zip", "destination": "zip-duplicates" }))
        .await
        .assert_conflict();
    assert!(!root.join("zip-duplicates/same.txt").exists());

    write_zip(&root.join("oversized.zip"), &[("large.txt", b"small body")]).await;
    patch_zip_entry_size(
        &root.join("oversized.zip"),
        "large.txt",
        128 * 1024 * 1024 + 1,
    );
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "oversized.zip", "destination": "zip-oversized" }))
        .await
        .assert_status(413);
    assert!(!root.join("zip-oversized/large.txt").exists());
}

#[cfg(unix)]
#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn named_mount_rejects_symlink_escapes_for_files_search_and_mutations(app: Application) {
    use std::os::unix::fs::symlink;

    reset_test_mounts();
    let user = seed_user(&app, true).await;

    let root = test_file_root();
    let allowed = root.join("allowed");
    let external = root.with_file_name(format!("fileserver-outside-{}", std::process::id()));
    let _ = fs::remove_dir_all(&allowed);
    let _ = fs::remove_dir_all(&external);
    fs::create_dir_all(&allowed).expect("create allowed folder");
    fs::create_dir_all(&external).expect("create outside folder");
    fs::write(external.join("outside-secret.txt"), "outside secret")
        .expect("write outside fixture");
    symlink(&external, allowed.join("escape")).expect("create directory symlink escape");

    app.get("/m/documents/allowed/escape")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get("/download/documents/allowed/escape/outside-secret.txt")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get("/checksum/documents/allowed/escape/outside-secret.txt")
        .acting_as(&user)
        .await
        .assert_not_found();

    let search = app
        .get("/search?mount=documents&q=outside-secret")
        .acting_as(&user)
        .await;
    search
        .assert_ok()
        .assert_dont_see("outside-secret.txt")
        .assert_dont_see("outside secret");

    app.post("/files/rename")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "allowed/escape/outside-secret.txt", "name": "stolen.txt" }))
        .await
        .assert_not_found();
    app.post("/files/move")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "allowed/escape/outside-secret.txt", "destination": "allowed" }))
        .await
        .assert_not_found();
    app.post("/files/copy")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "path": "allowed/escape/outside-secret.txt", "destination": "allowed" }))
        .await
        .assert_not_found();
    app.delete("/m/documents/allowed/escape/outside-secret.txt")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post("/archive")
        .acting_as(&user)
        .json(serde_json::json!({ "mount": "documents", "paths": ["allowed/escape"] }))
        .await
        .assert_not_found();

    let _ = fs::remove_dir_all(external);
}
