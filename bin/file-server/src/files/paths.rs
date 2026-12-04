pub(crate) fn checked_path(value: &str) -> laravel::Result<String> {
    if value.contains('\\')
        || value.starts_with('/')
        || value.split('/').any(|part| part == ".." || part == ".")
    {
        return Err(laravel::abort(422));
    }
    Ok(value.trim_matches('/').to_owned())
}

pub(crate) fn validate_name(value: &str) -> laravel::Result<&str> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.starts_with(".laravel-storage-")
    {
        return Err(laravel::abort(422));
    }
    Ok(value)
}

pub(super) fn join_child(directory: &str, name: &str) -> laravel::Result<String> {
    let directory = checked_path(directory)?;
    let name = validate_name(name)?;
    Ok(if directory.is_empty() {
        name.to_owned()
    } else {
        format!("{directory}/{name}")
    })
}

pub(super) fn parent_path(path: &str) -> &str {
    path.rsplit_once('/')
        .map(|(parent, _)| parent)
        .unwrap_or("")
}

pub(super) fn browse_url(mount: &str, path: &str) -> String {
    let base = format!("/m/{mount}");
    if path.is_empty() {
        base
    } else {
        format!("{base}/{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::{checked_path, join_child, validate_name};

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        for path in [
            "/etc/passwd",
            "../secret",
            "a/../../secret",
            r"a\secret",
            "./x",
        ] {
            assert!(checked_path(path).is_err(), "accepted {path:?}");
        }
        assert_eq!(checked_path("a/b").unwrap(), "a/b");
        assert_eq!(checked_path("").unwrap(), "");
    }

    #[test]
    fn accepts_only_single_safe_entry_names() {
        assert!(validate_name("..").is_err());
        assert!(validate_name("folder/file").is_err());
        assert!(validate_name(".laravel-storage-tmp").is_err());
        assert_eq!(
            join_child("folder", "report.txt").unwrap(),
            "folder/report.txt"
        );
    }
}
