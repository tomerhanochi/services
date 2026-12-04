//! Optional, administrator-configured file workflows.
//!
//! Workflows are configured out of band. Requests can select an opaque workflow ID and a scoped
//! file, but can never submit a program, argument list, environment variable, or shell script.

use crate::{files, models::User, policies};
use laravel::{
    auth::Authenticated,
    http::{Json, Request},
    prelude::*,
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{OnceLock, RwLock},
    time::Duration,
};

#[derive(Default)]
struct Settings {
    enabled: bool,
    json: Option<String>,
}

static SETTINGS: OnceLock<RwLock<Settings>> = OnceLock::new();

pub(crate) fn configure(enabled: bool, json: Option<String>) {
    let settings = SETTINGS.get_or_init(|| RwLock::new(Settings::default()));
    if let Ok(mut current) = settings.write() {
        *current = Settings { enabled, json };
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfiguredWorkflow {
    id: String,
    label: String,
    program: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Serialize)]
struct WorkflowSummary {
    id: String,
    label: String,
}

#[derive(Serialize)]
struct WorkflowList {
    workflows: Vec<WorkflowSummary>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(deny_unknown_fields)]
struct RunWorkflow {
    path: String,
}

#[derive(Serialize)]
struct WorkflowResult {
    success: bool,
    #[serde(rename = "exitCode", skip_serializing_if = "Option::is_none")]
    exit_code: Option<i32>,
}

pub fn routes(route: &mut laravel::routing::Router) {
    route.get("/workflows", index);
    route.post("/workflows/{id}/run", run);
}

fn settings() -> laravel::Result<Settings> {
    SETTINGS
        .get()
        .and_then(|settings| {
            settings.read().ok().map(|settings| Settings {
                enabled: settings.enabled,
                json: settings.json.clone(),
            })
        })
        .ok_or_else(|| laravel::abort(503))
}

fn configured() -> laravel::Result<Vec<ConfiguredWorkflow>> {
    let raw = settings()?.json.ok_or_else(|| laravel::abort(503))?;
    parse_config(&raw)
}

fn parse_config(raw: &str) -> laravel::Result<Vec<ConfiguredWorkflow>> {
    let workflows: Vec<ConfiguredWorkflow> =
        serde_json::from_str(&raw).map_err(|_| laravel::abort(503))?;
    if workflows.is_empty() || workflows.len() > 32 {
        return Err(laravel::abort(503));
    }
    let mut ids = std::collections::HashSet::new();
    for workflow in &workflows {
        if !valid_id(&workflow.id)
            || workflow.label.trim().is_empty()
            || workflow.label.len() > 100
            || !valid_program(&workflow.program)
            || workflow.args.len() > 64
            || workflow
                .args
                .iter()
                .any(|arg| arg.len() > 2048 || arg.contains('\0'))
            || !ids.insert(workflow.id.as_str())
        {
            return Err(laravel::abort(503));
        }
    }
    Ok(workflows)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn valid_program(program: &str) -> bool {
    let path = std::path::Path::new(program);
    path.is_absolute()
        && !path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
        && !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                matches!(
                    name,
                    "sh" | "bash" | "dash" | "zsh" | "cmd" | "powershell" | "pwsh"
                )
            })
}

fn require_enabled() -> laravel::Result<()> {
    if settings()?.enabled {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

async fn index(user: Authenticated<User>) -> laravel::Result<Json<WorkflowList>> {
    require_enabled()?;
    policies::authorize_execute(&user).await?;
    let workflows = configured()?
        .into_iter()
        .map(|workflow| WorkflowSummary {
            id: workflow.id,
            label: workflow.label,
        })
        .collect();
    Ok(Json(WorkflowList { workflows }))
}

async fn run(
    user: Authenticated<User>,
    Params(id): Params<String>,
    request: Request,
) -> laravel::Result<Json<WorkflowResult>> {
    require_enabled()?;
    policies::authorize_execute(&user).await?;
    let input = request.parse::<RunWorkflow>()?;
    let path = files::checked_path(&input.path)?;
    policies::authorize_download_path(&user, &path).await?;
    let source = files::absolute_existing_file(&path).await?;

    let workflow = configured()?
        .into_iter()
        .find(|workflow| workflow.id == id)
        .ok_or_else(|| laravel::abort(404))?;
    let cwd = source.parent().ok_or_else(|| laravel::abort(422))?;
    let arguments = workflow
        .args
        .iter()
        .map(|arg| expand(arg, &source, cwd))
        .collect::<Vec<_>>();
    let mut command = Vec::with_capacity(arguments.len() + 1);
    command.push(workflow.program);
    command.extend(arguments);

    // Do not inherit application/OIDC credentials, expose output, or put subprocess diagnostics
    // in Laravel's error/log stream. The configured workflow is trusted deployment config.
    let result = laravel::process::Process::new(command)
        .path(PathBuf::from(cwd))
        .timeout(Duration::from_secs(30))
        .without_inheriting_env()
        .quietly()
        .run()
        .await
        .map_err(|_| laravel::abort(500))?;
    Ok(Json(WorkflowResult {
        success: result.successful(),
        exit_code: result.exit_code(),
    }))
}

fn expand(argument: &str, source: &std::path::Path, cwd: &std::path::Path) -> String {
    // Keep a user-controlled filename from being interpreted as an option by the configured tool.
    let name = format!(
        "./{}",
        source.file_name().unwrap_or_default().to_string_lossy()
    );
    argument
        .replace("{path}", &source.to_string_lossy())
        .replace("{name}", &name)
        .replace("{directory}", &cwd.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::{expand, parse_config, valid_id, valid_program};
    use std::path::Path;

    #[test]
    fn validates_opaque_identifiers_and_absolute_non_shell_programs() {
        assert!(valid_id("image-optimize"));
        assert!(!valid_id("../image"));
        assert!(valid_program("/usr/bin/convert"));
        assert!(!valid_program("convert"));
        assert!(!valid_program("/bin/sh"));
    }

    #[test]
    fn expands_values_inside_one_argv_item() {
        let source = Path::new("/srv/files/a photo.jpg");
        let cwd = source.parent().unwrap();
        assert_eq!(
            expand("--file={path}", source, cwd),
            "--file=/srv/files/a photo.jpg"
        );
        assert_eq!(expand("{name}", source, cwd), "./a photo.jpg");
        let option_named = Path::new("/srv/files/--delete-all");
        assert_eq!(expand("{name}", option_named, cwd), "./--delete-all");
    }

    #[test]
    fn accepts_only_bounded_unique_workflow_configuration() {
        let valid =
            r#"[{"id":"thumb","label":"Thumbnail","program":"/usr/bin/true","args":["{path}"]}]"#;
        assert_eq!(parse_config(valid).unwrap().len(), 1);
        assert!(parse_config(r#"[{"id":"thumb","label":"A","program":"/bin/true"},{"id":"thumb","label":"B","program":"/bin/true"}]"#).is_err());
        assert!(parse_config(r#"[{"id":"shell","label":"Unsafe","program":"/bin/sh","args":["-c","echo {path}"]}]"#).is_err());
    }
}
