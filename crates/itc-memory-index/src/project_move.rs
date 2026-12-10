use std::{path::Path, process::Command};

use anyhow::{Context, ensure};
use sqlx::PgPool;
use uuid::Uuid;

use super::{canonical_remote, hostname, slug};

/// Reassigns an indexed checkout to its new path and Git remote without changing record IDs.
///
/// The destination must be an existing Git checkout. Conflicting indexed projects or locations
/// are rejected rather than merged.
///
/// # Errors
///
/// Returns an error if the checkout, its origin, or the indexed identity is invalid, if the
/// destination conflicts with existing data, or if the database transaction fails.
pub async fn move_project(
    pool: &PgPool,
    project: &str,
    old_root: &Path,
    new_root: &Path,
) -> anyhow::Result<String> {
    ensure!(old_root.is_absolute(), "old root must be an absolute path");
    ensure!(new_root.is_absolute(), "new root must be an absolute path");
    let new_root = std::fs::canonicalize(new_root).context("resolve the new checkout")?;
    ensure!(
        new_root.join(".git").exists(),
        "new root must be an exact Git checkout"
    );
    let origin = git_output(&new_root, &["remote", "get-url", "origin"])?;
    let remote = canonical_remote(&origin);
    ensure!(!remote.is_empty(), "the new checkout's origin is empty");
    let new_slug = slug(&remote);
    ensure!(
        !new_slug.is_empty(),
        "the new origin cannot form a project slug"
    );
    let git_dir = git_output(&new_root, &["rev-parse", "--git-dir"])?;
    let git_dir = new_root.join(git_dir);
    let old_root = old_root.to_str().context("old root is not valid UTF-8")?;
    let new_root = new_root.to_str().context("new root is not valid UTF-8")?;
    let git_dir = git_dir
        .to_str()
        .context("Git directory is not valid UTF-8")?;

    let mut transaction = pool.begin().await?;
    let locations: Vec<(Uuid, Uuid, Uuid, Option<String>, i64)> =
        sqlx::query_as(include_str!("sql/project_move/find_location.sql"))
            .bind(project)
            .bind(old_root)
            .bind(hostname())
            .fetch_all(&mut *transaction)
            .await?;
    ensure!(
        locations.len() <= 1,
        "multiple indexed locations match this project and old root"
    );
    let (project_id, repository_id, location_id, old_remote, repositories) = locations
        .into_iter()
        .next()
        .context("no indexed location matches the project and old root on this machine")?;
    if old_remote.as_deref() != Some(&remote) {
        ensure!(
            repositories == 1,
            "cannot change the remote of a multi-repository project"
        );
    }

    let conflict: bool = sqlx::query_scalar(include_str!("sql/project_move/check_conflicts.sql"))
        .bind(project_id)
        .bind(repository_id)
        .bind(location_id)
        .bind(&new_slug)
        .bind(&remote)
        .bind(hostname())
        .bind(new_root)
        .fetch_one(&mut *transaction)
        .await?;
    ensure!(
        !conflict,
        "destination project, remote, or checkout is already indexed; refusing to merge records"
    );

    if old_remote.as_deref() != Some(&remote) {
        let name = Path::new(new_root)
            .file_name()
            .and_then(|name| name.to_str())
            .context("new root has no valid directory name")?;
        sqlx::query(include_str!("sql/project_move/update_project.sql"))
            .bind(project_id)
            .bind(&new_slug)
            .bind(name)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(include_str!("sql/project_move/update_repository.sql"))
            .bind(repository_id)
            .bind(&remote)
            .bind(name)
            .execute(&mut *transaction)
            .await?;
    }
    sqlx::query(include_str!("sql/project_move/update_location.sql"))
        .bind(location_id)
        .bind(new_root)
        .bind(git_dir)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(new_slug)
}

fn git_output(root: &Path, arguments: &[&str]) -> anyhow::Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .output()
        .context("run Git for the new checkout")?;
    ensure!(
        output.status.success(),
        "Git could not inspect the new checkout: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8(output.stdout)
        .context("Git output is not valid UTF-8")?
        .trim()
        .to_owned())
}
