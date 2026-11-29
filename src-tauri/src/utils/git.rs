use std::process::Command;
use std::process::Output;

fn run_git(project_path: &str, args: &[&str]) -> Result<Output, String> {
    let output = Command::new("git")
        .current_dir(project_path)
        .env("LC_ALL", "C")
        .arg("--literal-pathspecs")
        .args(args)
        .output()
        .map_err(|error| format!("Could not run Git: {error}"))?;

    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();

        return Err(if message.is_empty() {
            format!("Git failed with status: {}", output.status)
        } else {
            message
        });
    }

    Ok(output)
}

#[tauri::command]
pub fn check_git_repo(project_path: String) -> Result<Option<String>, String> {
    match run_git(&project_path, &["rev-parse", "--show-toplevel"]) {
        Ok(output) => String::from_utf8(output.stdout)
            .map(|path| Some(path.trim_end_matches(['\r', '\n']).to_owned()))
            .map_err(|error| error.to_string()),
        Err(error) if error.starts_with("fatal: not a git repository") => Ok(None),
        Err(error) => Err(error),
    }
}

#[tauri::command]
pub fn init_git_repo(project_path: String) -> Result<(), String> {
    run_git(&project_path, &["init"])?;
    Ok(())
}

#[tauri::command]
pub fn git_status(project_path: String) -> Result<String, String> {
    let output = run_git(
        &project_path,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--no-renames",
            "--untracked-files=all",
        ],
    )?;
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn git_branches(project_path: String) -> Result<String, String> {
    let output = run_git(
        &project_path,
        &[
            "for-each-ref",
            "--format=%(refname)%09%(symref)%09%(upstream)",
            "refs/heads/",
            "refs/remotes/",
        ],
    )?;
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn switch_git_branch(project_path: String, branch_ref: String) -> Result<(), String> {
    if let Some(branch) = branch_ref.strip_prefix("refs/heads/") {
        run_git(&project_path, &["switch", "--no-guess", "--", branch])?;
    } else if branch_ref.starts_with("refs/remotes/") {
        run_git(&project_path, &["switch", "--track", "--", &branch_ref])?;
    } else {
        return Err("Select a local or remote-tracking branch.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn commit(project_path: String, message: String) -> Result<(), String> {
    run_git(&project_path, &["commit", "-m", &message])?;
    Ok(())
}

#[tauri::command]
pub async fn push_git(project_path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_git(&project_path, &["push"])?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn stage_file(project_path: String, file_path: String) -> Result<(), String> {
    run_git(&project_path, &["add", "--", &file_path])?;
    Ok(())
}

#[tauri::command]
pub fn stage_all(project_path: String) -> Result<(), String> {
    run_git(&project_path, &["add", "-A"])?;
    Ok(())
}

#[tauri::command]
pub fn unstage_file(project_path: String, file_path: String) -> Result<(), String> {
    run_git(&project_path, &["reset", "--", &file_path])?;
    Ok(())
}

#[tauri::command]
pub fn unstage_all(project_path: String) -> Result<(), String> {
    run_git(&project_path, &["reset", "--", "."])?;
    Ok(())
}
