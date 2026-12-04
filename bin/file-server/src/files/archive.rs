use async_tar::{Builder, EntryType, Header};
use laravel::{
    auth::Authenticated,
    http::{Redirect, Streamed},
    prelude::*,
    storage,
    stream::{StreamExt, TryStreamExt},
};
use tokio::io::{AsyncReadExt, BufReader};
use tokio_util::io::{ReaderStream, StreamReader};

use super::paths::{browse_url, parent_path};
use super::{checked_path, operations, reject_symlink_path};
use crate::{models::User, policies};

#[laravel::input]
#[validate(authenticated)]
pub(super) struct ArchiveForm {
    #[validate(required)]
    mount: String,
    paths: Vec<String>,
}

struct Source {
    path: String,
    archive_name: String,
    directory: bool,
}

const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

#[laravel::input]
#[validate(authenticated)]
pub(super) struct ExtractForm {
    #[validate(required)]
    mount: String,
    path: String,
    destination: Option<String>,
}

struct ExtractEntry {
    path: String,
    directory: bool,
    size: u64,
}

#[derive(Clone, Copy)]
enum ArchiveFormat {
    Tar,
    Zip,
}

pub(super) async fn extract_archive(
    user: Authenticated<User>,
    Valid(form): Valid<ExtractForm>,
) -> laravel::Result<Redirect> {
    let source = checked_path(&form.path)?;
    let format = if source.to_ascii_lowercase().ends_with(".tar") {
        ArchiveFormat::Tar
    } else if source.to_ascii_lowercase().ends_with(".zip") {
        ArchiveFormat::Zip
    } else {
        return Err(laravel::abort(422));
    };
    policies::authorize_download_path(&user, &form.mount, &source).await?;
    reject_symlink_path(&form.mount, &source).await?;
    let disk = storage::disk(&form.mount)?;
    let archive_size = disk.metadata(&source).await?.size;
    if archive_size > MAX_ARCHIVE_BYTES {
        return Err(laravel::abort(413));
    }

    let destination = match form.destination.as_deref() {
        Some(value) if !value.is_empty() => checked_path(value)?,
        _ => parent_path(&source).to_owned(),
    };
    policies::authorize_create_path(&user, &form.mount, &destination).await?;
    reject_symlink_path(&form.mount, &destination).await?;

    operations::with_mutation_lock(async {
        let entries = inspect_archive(&disk, &source, format).await?;
        if entries.is_empty() {
            return Err(laravel::abort(422));
        }
        let mut targets = std::collections::HashMap::<String, bool>::with_capacity(entries.len());
        for entry in &entries {
            let target = archive_target(&destination, &entry.path)?;
            let mut parent = target
                .rsplit_once('/')
                .map(|(parent, _)| parent)
                .unwrap_or("");
            while !parent.is_empty() {
                if disk.exists(parent).await? && !disk.directory_exists(parent).await? {
                    return Err(laravel::abort(409));
                }
                parent = parent
                    .rsplit_once('/')
                    .map(|(parent, _)| parent)
                    .unwrap_or("");
            }
            let parent_is_file = target
                .rsplit_once('/')
                .map(|(parent, _)| parent)
                .filter(|parent| !parent.is_empty())
                .is_some_and(|parent| targets.get(parent) == Some(&false));
            let file_has_children = !entry.directory
                && targets
                    .keys()
                    .any(|path| path.starts_with(&format!("{target}/")));
            if targets.contains_key(&target)
                || parent_is_file
                || file_has_children
                || disk.exists(&target).await?
            {
                return Err(laravel::abort(409));
            }
            targets.insert(target.clone(), entry.directory);
            policies::authorize_create_path(&user, &form.mount, &target).await?;
            reject_symlink_path(&form.mount, &target).await?;
        }
        extract_entries(&disk, &source, &destination, &entries, format).await?;
        Ok(Redirect::to(&browse_url(&form.mount, &destination)))
    })
    .await
}

async fn inspect_archive(
    disk: &laravel::storage::Disk,
    source: &str,
    format: ArchiveFormat,
) -> laravel::Result<Vec<ExtractEntry>> {
    match format {
        ArchiveFormat::Tar => inspect_tar(disk, source).await,
        ArchiveFormat::Zip => inspect_zip(disk, source).await,
    }
}

async fn inspect_tar(
    disk: &laravel::storage::Disk,
    source: &str,
) -> laravel::Result<Vec<ExtractEntry>> {
    let read = disk.read_stream(source).await?;
    let input = read
        .stream
        .map_err(|error| std::io::Error::other(error.to_string()));
    let mut entries = async_tar::Archive::new(StreamReader::new(input))
        .entries()
        .map_err(|_| laravel::abort(422))?;
    let mut output = Vec::new();
    let mut expanded = 0u64;
    while let Some(item) = entries.next().await {
        if output.len() >= MAX_ENTRIES {
            return Err(laravel::abort(413));
        }
        let entry = item.map_err(|_| laravel::abort(422))?;
        let kind = entry.header().entry_type();
        let directory = kind.is_dir();
        if !directory && !kind.is_file() && !kind.is_contiguous() {
            // Never materialize links, devices, FIFOs, or sparse special entries.
            return Err(laravel::abort(422));
        }
        let size = entry.header().size().map_err(|_| laravel::abort(422))?;
        if size > MAX_ENTRY_BYTES {
            return Err(laravel::abort(413));
        }
        expanded = expanded
            .checked_add(size)
            .ok_or_else(|| laravel::abort(413))?;
        if expanded > MAX_EXTRACTED_BYTES {
            return Err(laravel::abort(413));
        }
        let path = entry
            .path()
            .map_err(|_| laravel::abort(422))?
            .to_str()
            .ok_or_else(|| laravel::abort(422))?
            .to_owned();
        let path = safe_archive_path(&path)?;
        output.push(ExtractEntry {
            path,
            directory,
            size,
        });
    }
    Ok(output)
}

async fn inspect_zip(
    disk: &laravel::storage::Disk,
    source: &str,
) -> laravel::Result<Vec<ExtractEntry>> {
    use async_zip::base::read1::seek::ZipArchiveReader;
    use futures_lite::io::AsyncReadExt;
    use tokio_util::compat::TokioAsyncReadCompatExt;

    let file = spool_archive(disk, source).await?;
    let mut flags_file = file.try_clone().await?;
    let mut zip = ZipArchiveReader::open_with_options(BufReader::new(file).compat(), zip_options())
        .await
        .map_err(|_| laravel::abort(422))?;
    if zip.cdrs().len() > MAX_ENTRIES {
        return Err(laravel::abort(413));
    }
    let mut output = Vec::with_capacity(zip.cdrs().len());
    let mut expanded = 0u64;
    for index in 0..zip.cdrs().len() {
        let cdr = &zip.cdrs()[index];
        reject_zip_encrypted(&mut flags_file, cdr).await?;
        let (path, directory, expected_size) = zip_cdr_path(cdr)?;
        if expected_size > MAX_ENTRY_BYTES {
            return Err(laravel::abort(413));
        }
        let mut entry = zip.file(index).await.map_err(|_| laravel::abort(422))?;
        let mut actual_size = 0u64;
        let mut buffer = [0u8; 32 * 1024];
        loop {
            let count = entry
                .read(&mut buffer)
                .await
                .map_err(|_| laravel::abort(422))?;
            if count == 0 {
                break;
            }
            actual_size = actual_size
                .checked_add(count as u64)
                .ok_or_else(|| laravel::abort(413))?;
            expanded = expanded
                .checked_add(count as u64)
                .ok_or_else(|| laravel::abort(413))?;
            if actual_size > MAX_ENTRY_BYTES || expanded > MAX_EXTRACTED_BYTES {
                return Err(laravel::abort(413));
            }
        }
        if directory && actual_size != 0 || actual_size != expected_size {
            return Err(laravel::abort(422));
        }
        output.push(ExtractEntry {
            path,
            directory,
            size: actual_size,
        });
    }
    Ok(output)
}

async fn reject_zip_encrypted(
    file: &mut tokio::fs::File,
    cdr: &async_zip::spec::constructs::CDR,
) -> laravel::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let offset = cdr.lfh_offset().map_err(|_| laravel::abort(422))?;
    file.seek(std::io::SeekFrom::Start(offset)).await?;
    let mut header = [0u8; 8];
    file.read_exact(&mut header).await?;
    if &header[..4] != b"PK\x03\x04" {
        return Err(laravel::abort(422));
    }
    let flags = u16::from_le_bytes([header[6], header[7]]);
    if flags & 1 != 0 {
        return Err(laravel::abort(422));
    }
    Ok(())
}

fn zip_options() -> async_zip::base::read1::ZipOptions {
    async_zip::base::read1::ZipOptions {
        max_cd_num_files: MAX_ENTRIES as u64,
        max_cd_num_files_load: MAX_ENTRIES as u64,
        max_cd_size_in_bytes: 16 * 1024 * 1024,
        max_uncompressed_size_per_file: MAX_ENTRY_BYTES,
        max_compressed_size_per_file: MAX_ARCHIVE_BYTES,
        ..async_zip::base::read1::ZipOptions::untrusted()
    }
}

fn zip_cdr_path(cdr: &async_zip::spec::constructs::CDR) -> laravel::Result<(String, bool, u64)> {
    let name = cdr
        .insecure_file_name
        .as_str()
        .ok_or_else(|| laravel::abort(422))?;
    let path = safe_archive_path(name)?;
    let directory = name.ends_with('/');
    if cdr.cdrh.v_made_by >> 8 == 3 {
        let kind = (cdr.cdrh.exter_attr >> 16) & 0o170000;
        if kind == 0o120000
            || (kind != 0 && kind != 0o100000 && kind != 0o040000)
            || (directory && kind == 0o100000)
            || (!directory && kind == 0o040000)
        {
            return Err(laravel::abort(422));
        }
    }
    let size = cdr.uncompressed_size().map_err(|_| laravel::abort(422))?;
    Ok((path, directory, size))
}

async fn spool_archive(
    disk: &laravel::storage::Disk,
    source: &str,
) -> laravel::Result<tokio::fs::File> {
    use tokio::io::{AsyncSeekExt, AsyncWriteExt};

    let temporary = tempfile::tempfile()?;
    let mut output = tokio::fs::File::from_std(temporary);
    let read = disk.read_stream(source).await?;
    let mut size = 0u64;
    let mut chunks = read.stream;
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk?;
        size = size
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| laravel::abort(413))?;
        if size > MAX_ARCHIVE_BYTES {
            return Err(laravel::abort(413));
        }
        output.write_all(&chunk).await?;
    }
    output.flush().await?;
    output.rewind().await?;
    Ok(output)
}

fn safe_archive_path(path: &str) -> laravel::Result<String> {
    let path = path.trim_end_matches('/');
    let checked = checked_path(path)?;
    if checked.is_empty()
        || checked
            .split('/')
            .any(|part| part.is_empty() || part.starts_with(".laravel-storage-"))
    {
        return Err(laravel::abort(422));
    }
    Ok(checked)
}

fn archive_target(destination: &str, relative: &str) -> laravel::Result<String> {
    let path = if destination.is_empty() {
        relative.to_owned()
    } else {
        format!("{destination}/{relative}")
    };
    checked_path(&path)
}

async fn extract_entries(
    disk: &laravel::storage::Disk,
    source: &str,
    destination: &str,
    expected: &[ExtractEntry],
    format: ArchiveFormat,
) -> laravel::Result<()> {
    match format {
        ArchiveFormat::Tar => extract_tar_entries(disk, source, destination, expected).await,
        ArchiveFormat::Zip => extract_zip_entries(disk, source, destination, expected).await,
    }
}

async fn extract_tar_entries(
    disk: &laravel::storage::Disk,
    source: &str,
    destination: &str,
    expected: &[ExtractEntry],
) -> laravel::Result<()> {
    let read = disk.read_stream(source).await?;
    let input = read
        .stream
        .map_err(|error| std::io::Error::other(error.to_string()));
    let mut entries = async_tar::Archive::new(StreamReader::new(input))
        .entries()
        .map_err(|_| laravel::abort(422))?;
    for expected_entry in expected {
        let entry = entries
            .next()
            .await
            .ok_or_else(|| laravel::abort(422))?
            .map_err(|_| laravel::abort(422))?;
        let path = entry
            .path()
            .map_err(|_| laravel::abort(422))?
            .to_str()
            .ok_or_else(|| laravel::abort(422))?
            .to_owned();
        if safe_archive_path(&path)? != expected_entry.path
            || entry.header().size().map_err(|_| laravel::abort(422))? != expected_entry.size
            || entry.header().entry_type().is_dir() != expected_entry.directory
        {
            return Err(laravel::abort(422));
        }
        let target = archive_target(destination, &expected_entry.path)?;
        if expected_entry.directory {
            disk.make_directory(&target).await?;
        } else {
            disk.write_stream(&target, ReaderStream::new(entry)).await?;
        }
    }
    Ok(())
}

async fn extract_zip_entries(
    disk: &laravel::storage::Disk,
    source: &str,
    destination: &str,
    expected: &[ExtractEntry],
) -> laravel::Result<()> {
    use async_zip::base::read1::seek::ZipArchiveReader;
    use futures_lite::io::copy;
    use tokio_util::compat::TokioAsyncReadCompatExt;

    let file = spool_archive(disk, source).await?;
    let mut flags_file = file.try_clone().await?;
    let mut zip = ZipArchiveReader::open_with_options(BufReader::new(file).compat(), zip_options())
        .await
        .map_err(|_| laravel::abort(422))?;
    if zip.cdrs().len() != expected.len() {
        return Err(laravel::abort(422));
    }
    for (index, expected_entry) in expected.iter().enumerate() {
        let cdr = &zip.cdrs()[index];
        reject_zip_encrypted(&mut flags_file, cdr).await?;
        let (path, directory, size) = zip_cdr_path(cdr)?;
        if path != expected_entry.path
            || directory != expected_entry.directory
            || size != expected_entry.size
        {
            return Err(laravel::abort(422));
        }
        let target = archive_target(destination, &expected_entry.path)?;
        if directory {
            disk.make_directory(&target).await?;
        } else {
            let mut entry = zip.file(index).await.map_err(|_| laravel::abort(422))?;
            let (pipe_writer, pipe_reader) = tokio::io::duplex(64 * 1024);
            let disk_for_write = disk.clone();
            let target_for_write = target.clone();
            let write_task = laravel::task::spawn(async move {
                disk_for_write
                    .write_stream(&target_for_write, ReaderStream::new(pipe_reader))
                    .await
            });
            let mut pipe_writer = pipe_writer.compat();
            let copied = copy(&mut entry, &mut pipe_writer).await;
            drop(pipe_writer);
            let write_result = write_task.await?;
            let copied = match copied {
                Ok(copied) => copied,
                Err(_) => {
                    if disk.exists(&target).await? {
                        disk.delete(&target).await?;
                    }
                    return Err(laravel::abort(422));
                }
            };
            if copied != expected_entry.size {
                if disk.exists(&target).await? {
                    disk.delete(&target).await?;
                }
                return Err(laravel::abort(422));
            }
            write_result?;
        }
    }
    Ok(())
}

pub(super) async fn download_archive(
    user: Authenticated<User>,
    Valid(form): Valid<ArchiveForm>,
) -> laravel::Result<Streamed> {
    if form.paths.is_empty() || form.paths.len() > 100 {
        return Err(laravel::abort(422));
    }
    let mount = form.mount.clone();
    let disk = storage::disk(&mount)?;
    let mut sources = Vec::with_capacity(form.paths.len());
    for raw_path in form.paths {
        let path = checked_path(&raw_path)?;
        if path.is_empty() {
            return Err(laravel::abort(422));
        }
        policies::authorize_download_path(&user, &mount, &path).await?;
        reject_symlink_path(&mount, &path).await?;
        let directory = disk.directory_exists(&path).await?;
        if !directory {
            disk.metadata(&path).await?;
        }
        if sources.iter().any(|source: &Source| {
            source.path == path
                || (source.directory && path.starts_with(&format!("{}/", source.path)))
        }) {
            continue;
        }
        let archive_name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        sources.push(Source {
            path,
            archive_name,
            directory,
        });
    }

    Ok(Streamed::channel(async move |sender| {
        let (writer, mut reader) = tokio::io::duplex(64 * 1024);
        let archive_disk = disk.clone();
        let writer_task = laravel::task::spawn(async move {
            let mut archive = Builder::new(writer);
            for source in sources {
                if source.directory {
                    append_directory(&mut archive, &format!("{}/", source.archive_name)).await?;
                    let mut directories = archive_disk.all_directories(&source.path);
                    while let Some(item) = directories.next().await {
                        let path = item?;
                        reject_symlink_path(&mount, &path).await?;
                        let relative = path
                            .strip_prefix(&source.path)
                            .unwrap_or("")
                            .trim_start_matches('/');
                        if !relative.is_empty() {
                            append_directory(
                                &mut archive,
                                &format!("{}/{relative}/", source.archive_name),
                            )
                            .await?;
                        }
                    }
                    let mut files = archive_disk.all_files(&source.path);
                    while let Some(item) = files.next().await {
                        let path = item?;
                        reject_symlink_path(&mount, &path).await?;
                        let relative = path
                            .strip_prefix(&source.path)
                            .unwrap_or("")
                            .trim_start_matches('/');
                        if relative.is_empty() {
                            continue;
                        }
                        append_file(
                            &mut archive,
                            &archive_disk,
                            &path,
                            &format!("{}/{relative}", source.archive_name),
                        )
                        .await?;
                    }
                } else {
                    append_file(
                        &mut archive,
                        &archive_disk,
                        &source.path,
                        &source.archive_name,
                    )
                    .await?;
                }
            }
            archive.finish().await?;
            Ok::<(), laravel::Error>(())
        });

        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let count = reader.read(&mut buffer).await?;
            if count == 0 {
                break;
            }
            sender.send(buffer[..count].to_vec()).await?;
        }
        writer_task.await??;
        Ok(())
    })
    .content_type("application/x-tar")
    .with_header("content-disposition", "attachment; filename=files.tar"))
}

async fn append_directory<W>(archive: &mut Builder<W>, archive_path: &str) -> laravel::Result<()>
where
    W: tokio::io::AsyncWrite + Unpin + Send + Sync,
{
    let mut header = Header::new_gnu();
    header.set_mode(0o755);
    header.set_size(0);
    header.set_entry_type(EntryType::Directory);
    archive
        .append_data(&mut header, archive_path, tokio::io::empty())
        .await?;
    Ok(())
}

async fn append_file<W>(
    archive: &mut Builder<W>,
    disk: &laravel::storage::Disk,
    path: &str,
    archive_path: &str,
) -> laravel::Result<()>
where
    W: tokio::io::AsyncWrite + Unpin + Send + Sync,
{
    let read = disk.read_stream(path).await?;
    let mut header = Header::new_gnu();
    header.set_size(read.metadata.size);
    let stream = read
        .stream
        .map_err(|error| std::io::Error::other(error.to_string()));
    let reader = StreamReader::new(stream);
    archive
        .append_data(&mut header, archive_path, reader)
        .await?;
    Ok(())
}
