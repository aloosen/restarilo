use super::is_index_hit;
use crate::config::{Config, ResticSection, RepoConfig};
use crate::restic_cmd;
use crate::restic_find;
use crate::restic_killable::{begin_action, release_action};
use std::path::Path;

#[test]
fn golden_data_star_txt_vs_restic_find() {
    let fix = Path::new("/tmp/restarilo-z1");
    let local = fix.join("local-repo");
    if !local.exists() {
        return;
    }
    let cfg = Config {
        restic: ResticSection {
            binary: Some("/usr/bin/restic".into()),
        },
        repos: vec![RepoConfig {
            name: "local".into(),
            path: local.to_string_lossy().into_owned(),
            password_file: None,
            password_command: None,
            insecure_no_password: true,
            ssh_key: None,
        }],
        cache_dir: None,
        search_index_dir: None,
    };
    let snaps = restic_cmd::list_snapshots(&cfg, "local").expect("snapshots");
    assert!(
        !snaps.is_empty(),
        "fixtures present but no snapshots in local-repo"
    );
    let snap = snaps[0].id.clone();
    let action = format!("filter-find-{}", std::process::id());
    begin_action(action.clone()).unwrap();
    let matches = restic_find::find_paths(
        &cfg,
        "local",
        "data/*.txt",
        Some(&snap),
        Some(action.clone()),
    );
    release_action(&action);
    let matches = matches.expect("find");
    assert!(
        !matches.is_empty(),
        "expected at least one data/*.txt hit under z1 fixtures"
    );
    for m in &matches {
        assert!(
            is_index_hit("data/*.txt", &m.path),
            "index filter rejected find hit {}",
            m.path
        );
    }
}
