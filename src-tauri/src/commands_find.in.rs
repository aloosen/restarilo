#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindPathsResult {
    matches: Vec<crate::restic_find::FindMatch>,
    partial: bool,
    truncated: bool,
}

#[tauri::command]
pub async fn find_paths(
    app: tauri::AppHandle,
    repo_name: String,
    query: String,
    snapshot_id: Option<String>,
    snapshot_ids: Option<Vec<String>>,
    action_id: Option<String>,
) -> Result<FindPathsResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cfg = cached_config()?;
        let scope_ids = resolve_scope_ids(snapshot_id.as_deref(), snapshot_ids);
        let scope = if scope_ids.len() == 1 && snapshot_id.is_some() {
            "current"
        } else {
            "all"
        };
        match crate::config::resolve_search_index_dir(cfg)? {
            Some(_) => {
                let indexed = crate::search_index_search::search_indexed(
                    &app,
                    cfg,
                    &repo_name,
                    &query,
                    &scope_ids,
                    scope,
                    action_id,
                )?;
                Ok(FindPathsResult {
                    matches: indexed.matches,
                    partial: indexed.partial,
                    truncated: indexed.truncated,
                })
            }
            None => {
                let matches = crate::restic_find::find_paths(
                    cfg,
                    &repo_name,
                    &query,
                    snapshot_id.as_deref(),
                    action_id,
                )?;
                let (matches, truncated) = crate::search_index_emit::cap_matches(matches);
                Ok(FindPathsResult {
                    matches,
                    partial: false,
                    truncated,
                })
            }
        }
    })
    .await
    .map_err(|e| format!("find_paths task failed: {e}"))?
}

fn resolve_scope_ids(
    snapshot_id: Option<&str>,
    snapshot_ids: Option<Vec<String>>,
) -> Vec<String> {
    if let Some(ids) = snapshot_ids {
        if !ids.is_empty() {
            return ids;
        }
    }
    snapshot_id
        .map(|s| vec![s.to_string()])
        .unwrap_or_default()
}
