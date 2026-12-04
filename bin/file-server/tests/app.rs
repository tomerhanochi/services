use file_server::configure;
use laravel::{
    Application,
    auth::social::{self, Provider},
    model::create,
    testing::prelude::*,
};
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
        ])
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
            ("OIDC_CLIENT_ID", ""),
            ("OIDC_CLIENT_SECRET", ""),
            ("OIDC_REDIRECT_URI", ""),
        ])
        .refresh_database()
        .create()
}

fn postgres_workflow_test_app() -> Application {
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
            ("OIDC_CLIENT_ID", ""),
            ("OIDC_CLIENT_SECRET", ""),
            ("OIDC_REDIRECT_URI", ""),
            ("FILE_SERVER_COMMANDS_ENABLED", "true"),
            (
                "FILE_SERVER_WORKFLOWS",
                r#"[{"id":"noop","label":"No-op","program":"/usr/bin/true","args":["{path}"]}]"#,
            ),
        ])
        .refresh_database()
        .create()
}

fn test_file_root() -> PathBuf {
    std::env::temp_dir().join(format!(
        "laravel-rust-fileserver-test-{}",
        std::process::id()
    ))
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
        let user_id = user.id;
        let grant = allow;
        laravel::db::query!("INSERT INTO user_mount_access (user_id, mount_name, can_browse, can_download, can_write, can_create, can_rename, can_modify, can_delete, can_share, created_at, updated_at) VALUES ({user_id}, 'Files', {grant}, {grant}, {grant}, {grant}, {grant}, {grant}, {grant}, {grant}, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)")
            .insert()
            .await
            .expect("insert test mount grant");
        user
    })
    .await
}

#[laravel::test(app = test_app)]
async fn anonymous_file_routes_require_authentication(app: Application) {
    for path in [
        "/",
        "/files/folder",
        "/download/folder/file.txt",
        "/checksum/folder/file.txt",
    ] {
        app.get(path)
            .header("accept", "application/json")
            .await
            .assert_unauthorized();
    }
}

#[laravel::test(app = test_app)]
async fn login_starts_the_registered_oidc_provider_flow(app: Application) {
    let provider = Provider::new("oidc");
    let fake = social::fake();

    app.get("/login")
        .await
        .assert_redirect_to("https://social.fake/oidc/authorize");
    fake.assert_redirected(provider);
}

#[laravel::test(app = test_app)]
async fn login_fails_closed_without_provider_credentials(app: Application) {
    app.get("/login").await.assert_not_found();
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn mount_policy_denies_by_default_and_allows_granted_listing_and_download(app: Application) {
    let denied = seed_user(&app, false).await;
    app.get("/").acting_as(&denied).await.assert_forbidden();
    app.get("/download/policy.txt")
        .acting_as(&denied)
        .await
        .assert_forbidden();
    app.get("/checksum/policy.txt")
        .acting_as(&denied)
        .await
        .assert_forbidden();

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
    app.get("/download/policy.txt")
        .acting_as(&allowed)
        .await
        .assert_ok()
        .assert_see("policy test");
    let checksum = app.get("/checksum/policy.txt").acting_as(&allowed).await;
    checksum.assert_ok();
    assert_eq!(checksum.json()["path"], "policy.txt");
    assert_eq!(checksum.json()["bytes"], 11);
    assert_eq!(checksum.json()["sha256"].as_str().unwrap().len(), 64);
    let archive = app
        .post("/archive")
        .acting_as(&allowed)
        .json(serde_json::json!({ "paths": ["policy.txt", "empty-dir"] }))
        .await;
    archive
        .assert_ok()
        .assert_see("policy.txt")
        .assert_see("empty-dir")
        .assert_see("policy test");
    assert_eq!(archive.header("content-type"), Some("application/x-tar"));

    app.post("/files/copy")
        .acting_as(&allowed)
        .json(serde_json::json!({ "path": "source.txt", "destination": "destination" }))
        .await
        .assert_conflict();
    app.post("/files/copy")
        .acting_as(&allowed)
        .json(serde_json::json!({ "path": "source.txt", "destination": "destination", "overwrite": true }))
        .await
        .assert_redirect();
    assert_eq!(
        fs::read_to_string(root.join("destination/source.txt")).expect("read replaced copy"),
        "new contents"
    );
}

#[laravel::test(app = postgres_workflow_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn configured_workflows_require_an_explicit_execute_grant_and_download_scope(
    app: Application,
) {
    let denied = seed_user(&app, true).await;
    app.get("/workflows")
        .acting_as(&denied)
        .await
        .assert_forbidden();

    let allowed = seed_user(&app, true).await;
    let user_id = allowed.id;
    app.scope(async || {
        let can_execute = true;
        laravel::db::query!("UPDATE user_mount_access SET can_execute = {can_execute} WHERE user_id = {user_id} AND mount_name = 'Files'")
            .update()
            .await
            .expect("grant workflow execution");
    })
    .await;
    let listing = app.get("/workflows").acting_as(&allowed).await;
    listing.assert_ok();
    assert_eq!(
        listing.json(),
        serde_json::json!({"workflows":[{"id":"noop","label":"No-op"}]})
    );

    let root = test_file_root();
    fs::create_dir_all(&root).expect("create test file root");
    fs::write(root.join("workflow.txt"), "input").expect("write workflow fixture");
    app.post("/workflows/noop/run")
        .acting_as(&allowed)
        .json(serde_json::json!({"path":"workflow.txt"}))
        .await
        .assert_ok()
        .assert_json(serde_json::json!({"success":true,"exitCode":0}));

    let scoped_id = allowed.id;
    app.scope(async || {
        let path_prefix = "restricted";
        laravel::db::query!("UPDATE user_mount_access SET path_prefix = {path_prefix} WHERE user_id = {scoped_id} AND mount_name = 'Files'")
            .update()
            .await
            .expect("restrict workflow file scope");
    })
    .await;
    app.post("/workflows/noop/run")
        .acting_as(&allowed)
        .json(serde_json::json!({"path":"workflow.txt"}))
        .await
        .assert_not_found();
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn share_links_can_be_created_listed_and_revoked(app: Application) {
    let user = seed_user(&app, true).await;
    let root = test_file_root();
    fs::create_dir_all(&root).expect("create temporary file root");
    fs::write(root.join("shared.txt"), "share test").expect("write fixture file");

    let created = app
        .post("/shares")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "shared.txt", "expires_in_seconds": 3600 }))
        .await;
    created.assert_ok();
    let url = created.json()["url"]
        .as_str()
        .expect("share URL")
        .to_owned();
    let token = url.rsplit('/').next().expect("share token");
    let shared = app.get(&url).await;
    shared.assert_ok().assert_see("share test");

    let shares = app.get("/shares").acting_as(&user).await;
    shares.assert_ok().assert_json_count(1);
    let share_id = shares.json()[0]["id"].as_i64().expect("share id");
    app.delete(format!("/shares/{share_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();
    app.get(format!("/share/{token}")).await.assert_not_found();
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn admin_can_manage_grants_but_cannot_demote_themselves(app: Application) {
    let mut admin = seed_user(&app, false).await;
    let admin_id = admin.id;
    app.scope(async || {
        let is_admin = true;
        laravel::db::query!("UPDATE users SET is_admin = {is_admin} WHERE id = {admin_id}")
            .update()
            .await
            .expect("promote test admin");
    })
    .await;
    admin.is_admin = true;
    let target = seed_user(&app, false).await;

    app.get("/admin/users")
        .acting_as(&target)
        .await
        .assert_forbidden();

    let page = app.get("/admin/users").acting_as(&admin).await;
    page.assert_ok().assert_see(&target.name);
    let inertia_page = page.assert_inertia();
    inertia_page.component("Admin/Users").has_count("users", 2);
    let target_props = inertia_page
        .prop("users")
        .and_then(serde_json::Value::as_array)
        .and_then(|rows| rows.iter().find(|row| row["id"] == target.id))
        .expect("target user in Inertia props");
    assert_eq!(target_props["access"]["canWrite"], false);
    assert_eq!(target_props["access"]["pathPrefix"], "");

    app.post(format!("/admin/users/{}/access", target.id))
        .acting_as(&admin)
        .json(serde_json::json!({
            "canBrowse": true,
            "canDownload": true,
            "canWrite": true,
            "canShare": false,
            "isAdmin": false,
            "pathPrefix": "team"
        }))
        .await
        .assert_redirect_to("/admin/users");
    app.assert_database_has(
        "user_mount_access",
        serde_json::json!({
            "user_id": target.id,
            "mount_name": "Files",
            "can_browse": true,
            "can_download": true,
            "can_write": true,
            "can_create": true,
            "can_rename": true,
            "can_modify": true,
            "can_delete": true,
            "can_share": false,
            "path_prefix": "team"
        }),
    )
    .await;

    app.post(format!("/admin/users/{}/access", target.id))
        .acting_as(&admin)
        .json(serde_json::json!({
            "canBrowse": true,
            "canDownload": true,
            "canWrite": false,
            "canCreate": true,
            "canRename": false,
            "canModify": true,
            "canDelete": false,
            "canShare": false,
            "isAdmin": false,
            "pathPrefix": "team"
        }))
        .await
        .assert_redirect_to("/admin/users");
    app.assert_database_has(
        "user_mount_access",
        serde_json::json!({
            "user_id": target.id,
            "mount_name": "Files",
            "can_write": true,
            "can_create": true,
            "can_rename": false,
            "can_modify": true,
            "can_delete": false
        }),
    )
    .await;

    app.post(format!("/admin/users/{}/access", admin.id))
        .acting_as(&admin)
        .json(serde_json::json!({
            "canBrowse": false,
            "canDownload": false,
            "canWrite": false,
            "canShare": false,
            "isAdmin": false,
            "pathPrefix": ""
        }))
        .await
        .assert_unprocessable();
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn create_permission_does_not_grant_rename_modify_or_delete(app: Application) {
    let user = seed_user(&app, false).await;
    let user_id = user.id;
    fs::create_dir_all(test_file_root().join("base")).expect("create base folder");
    app.scope(async || {
        let can_browse = true;
        let can_download = true;
        let can_create = true;
        let path_prefix = "base";
        laravel::db::query!("UPDATE user_mount_access SET path_prefix = {path_prefix}, can_browse = {can_browse}, can_download = {can_download}, can_create = {can_create}, can_rename = false, can_modify = false, can_delete = false WHERE user_id = {user_id} AND mount_name = 'Files'")
            .update()
            .await
            .expect("grant create permission only");
    })
    .await;

    app.post("/files/folders")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "base", "name": "created" }))
        .await
        .assert_redirect_to("/files/base");
    app.post("/files/create-file")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "base", "name": "created.txt", "contents": "content" }))
        .await
        .assert_redirect_to("/files/base");

    app.post("/files/rename")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "base/created.txt", "name": "renamed.txt" }))
        .await
        .assert_forbidden();
    app.post("/files/edit")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "base/created.txt", "contents": "changed" }))
        .await
        .assert_forbidden();
    app.delete("/files/base/created.txt")
        .acting_as(&user)
        .await
        .assert_forbidden();
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn tar_extraction_is_scoped_and_rejects_traversal_before_writing(app: Application) {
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
        .json(serde_json::json!({ "path": "bundle.tar", "destination": "unpacked" }))
        .await
        .assert_redirect_to("/files/unpacked");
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
        .json(serde_json::json!({ "path": "malicious.tar", "destination": "malicious-out" }))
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
        .json(serde_json::json!({ "path": "symlink.tar", "destination": "symlink-out" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("symlink-out/linked.txt").exists());

    let read_only = seed_user(&app, false).await;
    let read_only_id = read_only.id;
    app.scope(async || {
        let can_download = true;
        laravel::db::query!("UPDATE user_mount_access SET can_download = {can_download} WHERE user_id = {read_only_id} AND mount_name = 'Files'")
            .update()
            .await
            .expect("grant archive download without create");
    })
    .await;
    app.post("/extract")
        .acting_as(&read_only)
        .json(serde_json::json!({ "path": "bundle.tar", "destination": "denied" }))
        .await
        .assert_forbidden();
    assert!(!root.join("denied/folder/hello.txt").exists());
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn zip_extraction_streams_files_and_rejects_unsafe_entries(app: Application) {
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
        .json(serde_json::json!({ "path": "bundle.zip", "destination": "zip-unpacked" }))
        .await
        .assert_redirect_to("/files/zip-unpacked");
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
        .json(serde_json::json!({ "path": "traversal.zip", "destination": "zip-traversal" }))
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
        .json(serde_json::json!({ "path": "symlink.zip", "destination": "zip-symlink" }))
        .await
        .assert_unprocessable();
    assert!(!root.join("zip-symlink/linked.txt").exists());

    write_zip(&root.join("encrypted.zip"), &[("secret.txt", b"secret")]).await;
    patch_zip_encryption_flag(&root.join("encrypted.zip"));
    app.post("/extract")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "encrypted.zip", "destination": "zip-encrypted" }))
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
        .json(serde_json::json!({ "path": "duplicates.zip", "destination": "zip-duplicates" }))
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
        .json(serde_json::json!({ "path": "oversized.zip", "destination": "zip-oversized" }))
        .await
        .assert_status(413);
    assert!(!root.join("zip-oversized/large.txt").exists());
}

#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn storage_usage_reports_only_the_browsable_mount_prefix(app: Application) {
    let user = seed_user(&app, true).await;
    let user_id = user.id;
    let root = test_file_root();
    fs::create_dir_all(root.join("usage-scope")).expect("create usage scope");
    fs::write(root.join("usage-scope/file.txt"), "hello").expect("write scoped usage file");
    fs::write(root.join("outside.txt"), "outside content").expect("write unscoped usage file");
    app.scope(async || {
        let path_prefix = "usage-scope";
        laravel::db::query!("UPDATE user_mount_access SET path_prefix = {path_prefix} WHERE user_id = {user_id} AND mount_name = 'Files'")
            .update()
            .await
            .expect("scope storage usage grant");
    })
    .await;

    app.get("/storage/usage")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("usedBytes", 5)
        .assert_json_path("fileCount", 1)
        .assert_json_path("refreshAfterSeconds", 60);

    let denied = seed_user(&app, false).await;
    app.get("/storage/usage")
        .acting_as(&denied)
        .await
        .assert_forbidden();
}

#[cfg(unix)]
#[laravel::test(app = postgres_test_app)]
#[ignore = "requires FILE_SERVER_TEST_DATABASE_URL pointing to disposable PostgreSQL"]
async fn scoped_mount_rejects_symlink_escapes_for_files_search_mutations_and_shares(
    app: Application,
) {
    use std::os::unix::fs::symlink;

    let user = seed_user(&app, true).await;
    let user_id = user.id;
    app.scope(async || {
        let path_prefix = "allowed";
        laravel::db::query!("UPDATE user_mount_access SET path_prefix = {path_prefix} WHERE user_id = {user_id} AND mount_name = 'Files'")
            .update()
            .await
            .expect("scope test grant to allowed folder");
    })
    .await;

    let root = test_file_root();
    let allowed = root.join("allowed");
    let external = root.with_file_name(format!("fileserver-outside-{}", std::process::id()));
    fs::create_dir_all(&allowed).expect("create allowed folder");
    fs::create_dir_all(&external).expect("create outside folder");
    fs::write(external.join("outside-secret.txt"), "outside secret")
        .expect("write outside fixture");
    symlink(&external, allowed.join("escape")).expect("create directory symlink escape");
    fs::write(allowed.join("shared.txt"), "in-scope before replacement")
        .expect("write in-scope share fixture");

    app.get("/files/allowed/escape")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get("/download/allowed/escape/outside-secret.txt")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get("/checksum/allowed/escape/outside-secret.txt")
        .acting_as(&user)
        .await
        .assert_not_found();

    let search = app.get("/search?q=outside-secret").acting_as(&user).await;
    search
        .assert_ok()
        .assert_dont_see("outside-secret.txt")
        .assert_dont_see("outside secret");

    app.post("/files/rename")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "allowed/escape/outside-secret.txt", "name": "stolen.txt" }))
        .await
        .assert_not_found();
    app.post("/files/move")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "allowed/escape/outside-secret.txt", "destination": "allowed" }))
        .await
        .assert_not_found();
    app.post("/files/copy")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "allowed/escape/outside-secret.txt", "destination": "allowed" }))
        .await
        .assert_not_found();
    app.delete("/files/allowed/escape/outside-secret.txt")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post("/shares")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "allowed/escape/outside-secret.txt" }))
        .await
        .assert_not_found();
    app.post("/archive")
        .acting_as(&user)
        .json(serde_json::json!({ "paths": ["allowed/escape"] }))
        .await
        .assert_not_found();

    let created = app
        .post("/shares")
        .acting_as(&user)
        .json(serde_json::json!({ "path": "allowed/shared.txt", "expires_in_seconds": 3600 }))
        .await;
    created.assert_ok();
    let public_url = created.json()["url"]
        .as_str()
        .expect("share URL")
        .to_owned();
    fs::remove_file(allowed.join("shared.txt")).expect("remove in-scope share target");
    symlink(
        external.join("outside-secret.txt"),
        allowed.join("shared.txt"),
    )
    .expect("replace shared target with outside symlink");
    app.get(&public_url).await.assert_not_found();

    let _ = fs::remove_dir_all(external);
}
