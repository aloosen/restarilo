use crate::config::{exe_dir, resolve_path, RepoConfig};
use std::path::{Path, PathBuf};

/// Build restic `-o sftp.args=…` value so host/user/port stay in the repo URL.
///
/// Always disables interactive host-key prompts for `sftp:` repos (GUI has no TTY).
pub fn sftp_args_for_repo(repo: &RepoConfig) -> Result<Option<String>, String> {
    if !is_sftp_path(&repo.path) {
        return Ok(None);
    }
    let mut parts = Vec::new();
    if let Some(raw) = repo.ssh_key.as_ref().filter(|s| !s.is_empty()) {
        let key = resolve_ssh_key(raw)?;
        parts.push(format!("-i {}", shell_quote(&key)));
        parts.push("-o IdentitiesOnly=yes".into());
    }
    parts.push("-o StrictHostKeyChecking=no".into());
    parts.push(format!(
        "-o UserKnownHostsFile={}",
        known_hosts_discard_path()
    ));
    parts.push("-o BatchMode=yes".into());
    Ok(Some(parts.join(" ")))
}

fn is_sftp_path(path: &str) -> bool {
    path.trim_start()
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("sftp:"))
}

fn known_hosts_discard_path() -> &'static str {
    if cfg!(windows) {
        "NUL"
    } else {
        "/dev/null"
    }
}

pub fn resolve_ssh_key(raw: &str) -> Result<PathBuf, String> {
    let path = resolve_path(raw, &exe_dir()?)?;
    if !path.is_file() {
        return Err(format!("ssh_key not found: {}", path.display()));
    }
    Ok(path)
}

/// Quote a path for inclusion in `sftp.args` (spaces + Windows backslashes).
fn shell_quote(path: &Path) -> String {
    let s = path.to_string_lossy();
    if !s.contains([' ', '\t', '\'', '"', '\\']) {
        return s.into_owned();
    }
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}

#[cfg(test)]
mod tests {
    use super::{is_sftp_path, known_hosts_discard_path, shell_quote, sftp_args_for_repo};
    use crate::config::RepoConfig;
    use std::path::Path;

    #[test]
    fn quotes_spaces() {
        let q = shell_quote(Path::new("/keys/my key"));
        assert_eq!(q, "'/keys/my key'");
    }

    #[test]
    fn quotes_windows_backslashes_with_spaces() {
        let q = shell_quote(Path::new(r"C:\My Keys\id_ed25519"));
        assert!(q.starts_with('\''));
        assert!(q.contains(r"C:\My Keys\id_ed25519") || q.contains("C:\\My Keys\\id_ed25519"));
    }

    #[test]
    fn detects_sftp_paths() {
        assert!(is_sftp_path("sftp:user@host:/repo"));
        assert!(is_sftp_path("SFTP:user@host:repo"));
        assert!(!is_sftp_path("/local/repo"));
        assert!(!is_sftp_path(r"\\nas\share\repo"));
    }

    #[test]
    fn sftp_args_disable_host_key_prompt_without_key() {
        let repo = RepoConfig {
            name: "box".into(),
            path: "sftp:u@host:restic/repo".into(),
            password_file: None,
            password_command: None,
            insecure_no_password: true,
            ssh_key: None,
        };
        let args = sftp_args_for_repo(&repo).unwrap().expect("sftp args");
        assert!(args.contains("StrictHostKeyChecking=no"), "{args}");
        assert!(
            args.contains(&format!("UserKnownHostsFile={}", known_hosts_discard_path())),
            "{args}"
        );
        assert!(args.contains("BatchMode=yes"), "{args}");
        assert!(!args.contains("-i "), "{args}");
    }

    #[test]
    fn non_sftp_repo_has_no_sftp_args() {
        let repo = RepoConfig {
            name: "local".into(),
            path: "/var/backup/repo".into(),
            password_file: None,
            password_command: None,
            insecure_no_password: true,
            ssh_key: Some("id_ed25519".into()),
        };
        assert!(sftp_args_for_repo(&repo).unwrap().is_none());
    }
}
