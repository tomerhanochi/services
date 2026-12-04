use laravel::{
    auth::Authenticated,
    http::{Redirect, UploadedFile},
    prelude::*,
    storage,
    stream::StreamExt,
};
use std::future::Future;

use super::{
    checked_path, is_directory,
    paths::{browse_url, join_child, parent_path, validate_name},
};
use crate::{models::User, policies};

pub(super) async fn with_mutation_lock<T, F>(operation: F) -> laravel::Result<T>
where
    F: Future<Output = laravel::Result<T>>,
{
    use laravel::time::ToSpan;

    let lock = laravel::cache::lock("file-server:filesystem-mutations", 2.minutes())?;
    lock.block(30.seconds()).await?;
    let mut operation = Box::pin(operation);
    loop {
        laravel::task::select! {
            result = &mut operation => {
                lock.release().await?;
                return result;
            }
            _ = laravel::task::sleep(30.seconds()) => {
                if !lock.refresh().await? {
                    return Err(laravel::abort(423));
                }
            }
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct CreateFolder {
    #[validate(required)]
    path: String,
    #[validate(required)]
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct UploadForm {
    path: String,
    file: UploadedFile,
    overwrite: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct UploadManyForm {
    path: String,
    files: Vec<UploadedFile>,
    overwrite: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct CreateFileForm {
    path: String,
    name: String,
    contents: Option<String>,
    overwrite: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct RenameForm {
    #[validate(required)]
    path: String,
    #[validate(required)]
    name: String,
    overwrite: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct TransferForm {
    #[validate(required)]
    path: String,
    destination: String,
    overwrite: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub(super) struct EditForm {
    #[validate(required)]
    path: String,
    contents: String,
}

pub(super) async fn create_folder(
    user: Authenticated<User>,
    Valid(form): Valid<CreateFolder>,
) -> laravel::Result<Redirect> {
    policies::authorize_create(&user).await?;
    with_mutation_lock(async {
        let parent = checked_path(&form.path)?;
        policies::authorize_create_path(&user, &parent).await?;
        let directory = join_child(&form.path, &form.name)?;
        let disk = storage::disk("files")?;
        if disk.exists(&directory).await? {
            return Err(laravel::abort(409));
        }
        disk.make_directory(&directory).await?;
        Ok(Redirect::to(&browse_url(&form.path)))
    })
    .await
}

pub(super) async fn upload(
    user: Authenticated<User>,
    Valid(form): Valid<UploadForm>,
) -> laravel::Result<Redirect> {
    policies::authorize_create(&user).await?;
    with_mutation_lock(async {
        let directory = checked_path(&form.path)?;
        policies::authorize_create_path(&user, &directory).await?;
        let name = form.file.client_name().to_owned();
        validate_name(&name)?;
        let path = join_child(&directory, &name)?;
        let disk = storage::disk("files")?;
        if !directory.is_empty() && !disk.directory_exists(&directory).await? {
            return Err(laravel::abort(404));
        }
        if disk.exists(&path).await? && form.overwrite != Some(true) {
            return Err(laravel::abort(409));
        }
        if disk.exists(&path).await? {
            policies::authorize_modify_path(&user, &path).await?;
        }
        form.file.store_as(&directory, name).disk("files").await?;
        Ok(Redirect::to(&browse_url(&directory)))
    })
    .await
}

pub(super) async fn upload_multiple(
    user: Authenticated<User>,
    Valid(form): Valid<UploadManyForm>,
) -> laravel::Result<Redirect> {
    with_mutation_lock(async {
        let directory = checked_path(&form.path)?;
        policies::authorize_create_path(&user, &directory).await?;
        if form.files.is_empty() {
            return Err(laravel::abort(422));
        }
        let disk = storage::disk("files")?;
        if !directory.is_empty() && !disk.directory_exists(&directory).await? {
            return Err(laravel::abort(404));
        }
        let mut names = Vec::with_capacity(form.files.len());
        for file in &form.files {
            let name = file.client_name().to_owned();
            validate_name(&name)?;
            if names.contains(&name) {
                return Err(laravel::abort(422));
            }
            let target = join_child(&directory, &name)?;
            if disk.exists(&target).await? && form.overwrite != Some(true) {
                return Err(laravel::abort(409));
            }
            if disk.exists(&target).await? {
                policies::authorize_modify_path(&user, &target).await?;
            }
            names.push(name);
        }
        for (file, name) in form.files.into_iter().zip(names) {
            file.store_as(&directory, name).disk("files").await?;
        }
        Ok(Redirect::to(&browse_url(&directory)))
    })
    .await
}

pub(super) async fn create_file(
    user: Authenticated<User>,
    Valid(form): Valid<CreateFileForm>,
) -> laravel::Result<Redirect> {
    with_mutation_lock(async {
        let directory = checked_path(&form.path)?;
        policies::authorize_create_path(&user, &directory).await?;
        let name = validate_name(&form.name)?;
        let target = join_child(&directory, name)?;
        policies::authorize_create_path(&user, &target).await?;
        let disk = storage::disk("files")?;
        if !directory.is_empty() && !disk.directory_exists(&directory).await? {
            return Err(laravel::abort(404));
        }
        if disk.exists(&target).await? && form.overwrite != Some(true) {
            return Err(laravel::abort(409));
        }
        if disk.exists(&target).await? {
            policies::authorize_modify_path(&user, &target).await?;
        }
        let contents = form.contents.unwrap_or_default();
        if contents.len() > 2_000_000 {
            return Err(laravel::abort(413));
        }
        disk.put(&target, contents).await?;
        Ok(Redirect::to(&browse_url(&directory)))
    })
    .await
}

pub(super) async fn rename(
    user: Authenticated<User>,
    Valid(form): Valid<RenameForm>,
) -> laravel::Result<Redirect> {
    policies::authorize_rename(&user).await?;
    with_mutation_lock(async {
        let source = checked_path(&form.path)?;
        policies::authorize_rename_path(&user, &source).await?;
        let name = validate_name(&form.name)?;
        let parent = parent_path(&source);
        let destination = join_child(parent, name)?;
        let disk = storage::disk("files")?;
        ensure_exists(&disk, &source).await?;
        ensure_absent_or_confirm(&disk, &destination, form.overwrite == Some(true)).await?;
        if disk.exists(&destination).await? {
            policies::authorize_delete_path(&user, &destination).await?;
        }
        if is_directory(&disk, &source).await? {
            if form.overwrite == Some(true) && disk.exists(&destination).await? {
                disk.delete_directory(&destination).await?;
            }
            move_directory(&disk, &source, &destination).await?;
        } else {
            disk.move_to(&source, &destination).await?;
        }
        Ok(Redirect::to(&browse_url(parent)))
    })
    .await
}

pub(super) async fn move_path(
    user: Authenticated<User>,
    Valid(form): Valid<TransferForm>,
) -> laravel::Result<Redirect> {
    transfer(
        user,
        form.path,
        form.destination,
        form.overwrite == Some(true),
        true,
    )
    .await
}

pub(super) async fn copy_path(
    user: Authenticated<User>,
    Valid(form): Valid<TransferForm>,
) -> laravel::Result<Redirect> {
    transfer(
        user,
        form.path,
        form.destination,
        form.overwrite == Some(true),
        false,
    )
    .await
}

async fn transfer(
    user: Authenticated<User>,
    source: String,
    destination_directory: String,
    overwrite: bool,
    delete_source: bool,
) -> laravel::Result<Redirect> {
    with_mutation_lock(async {
        let source = checked_path(&source)?;
        let destination_directory = checked_path(&destination_directory)?;
        if delete_source {
            policies::authorize_rename_path(&user, &source).await?;
        } else {
            policies::authorize_browse_path(&user, &source).await?;
        }
        policies::authorize_create_path(&user, &destination_directory).await?;
        let name = source
            .rsplit('/')
            .next()
            .ok_or_else(|| laravel::abort(422))?;
        validate_name(name)?;
        let destination = join_child(&destination_directory, name)?;
        let disk = storage::disk("files")?;
        ensure_exists(&disk, &source).await?;
        ensure_absent_or_confirm(&disk, &destination, overwrite).await?;
        if disk.exists(&destination).await? {
            policies::authorize_delete_path(&user, &destination).await?;
        }
        if is_directory(&disk, &source).await? {
            if destination.starts_with(&format!("{source}/")) {
                return Err(laravel::abort(422));
            }
            if overwrite && disk.exists(&destination).await? {
                disk.delete_directory(&destination).await?;
            }
            if delete_source {
                move_directory(&disk, &source, &destination).await?;
            } else {
                copy_directory(&disk, &source, &destination).await?;
            }
        } else if delete_source {
            disk.move_to(&source, &destination).await?;
        } else {
            disk.copy(&source, &destination).await?;
        }
        Ok(Redirect::to(&browse_url(&destination_directory)))
    })
    .await
}

pub(super) async fn delete_path(
    laravel::routing::Params(path): laravel::routing::Params<String>,
    user: Authenticated<User>,
) -> laravel::Result<Redirect> {
    with_mutation_lock(async {
        let path = checked_path(&path)?;
        policies::authorize_delete_path(&user, &path).await?;
        let disk = storage::disk("files")?;
        ensure_exists(&disk, &path).await?;
        if is_directory(&disk, &path).await? {
            disk.delete_directory(&path).await?;
        } else {
            disk.delete(&path).await?;
        }
        Ok(Redirect::to(&browse_url(parent_path(&path))))
    })
    .await
}

pub(super) async fn edit_text(
    user: Authenticated<User>,
    Valid(form): Valid<EditForm>,
) -> laravel::Result<Redirect> {
    with_mutation_lock(async {
        let path = checked_path(&form.path)?;
        policies::authorize_modify_path(&user, &path).await?;
        let disk = storage::disk("files")?;
        ensure_exists(&disk, &path).await?;
        if is_directory(&disk, &path).await? {
            return Err(laravel::abort(422));
        }
        if form.contents.len() > 2_000_000 {
            return Err(laravel::abort(413));
        }
        disk.put(&path, form.contents).await?;
        Ok(Redirect::to(&browse_url(parent_path(&path))))
    })
    .await
}

async fn ensure_exists(disk: &laravel::storage::Disk, path: &str) -> laravel::Result<()> {
    if disk.exists(path).await? {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

async fn ensure_absent_or_confirm(
    disk: &laravel::storage::Disk,
    path: &str,
    overwrite: bool,
) -> laravel::Result<()> {
    if disk.exists(path).await? && !overwrite {
        Err(laravel::abort(409))
    } else {
        Ok(())
    }
}

async fn copy_directory(
    disk: &laravel::storage::Disk,
    source: &str,
    destination: &str,
) -> laravel::Result<()> {
    disk.make_directory(destination).await?;
    let mut dirs = disk.all_directories(source);
    while let Some(item) = dirs.next().await {
        let path = item?;
        let suffix = path
            .strip_prefix(source)
            .unwrap_or("")
            .trim_start_matches('/');
        if !suffix.is_empty() {
            disk.make_directory(&format!("{destination}/{suffix}"))
                .await?;
        }
    }
    let mut files = disk.all_files(source);
    while let Some(item) = files.next().await {
        let path = item?;
        let suffix = path
            .strip_prefix(source)
            .unwrap_or("")
            .trim_start_matches('/');
        let target = format!("{destination}/{suffix}");
        disk.copy(&path, &target).await?;
    }
    Ok(())
}

async fn move_directory(
    disk: &laravel::storage::Disk,
    source: &str,
    destination: &str,
) -> laravel::Result<()> {
    copy_directory(disk, source, destination).await?;
    disk.delete_directory(source).await?;
    Ok(())
}
