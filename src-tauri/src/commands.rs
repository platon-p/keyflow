//! Tauri commands. Keep them thin: delegate to the modules that own the behavior.
//! Typed wrappers live in `src/lib/ipc.ts`.

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::apps::{self, AppEntry, AppIndex, IconCache, Usage};
use crate::panel;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    request_id: u32,
    results: Vec<AppEntry>,
}

#[tauri::command]
pub async fn search(
    index: State<'_, AppIndex>,
    usage: State<'_, Usage>,
    query: String,
    request_id: u32,
) -> Result<SearchResponse, String> {
    let entries = index.snapshot();
    let now = apps::now_secs();
    let results = usage.with(|u| {
        apps::rank(&entries, &query, |path| u.frecency(path, now))
            .into_iter()
            .cloned()
            .collect()
    });
    Ok(SearchResponse {
        request_id,
        results,
    })
}

#[tauri::command]
pub async fn launch(app: AppHandle, usage: State<'_, Usage>, path: String) -> Result<(), String> {
    apps::launch(&path)?;
    // Only successful launches count.
    usage.record(&path);
    panel::hide(&app);
    Ok(())
}

#[tauri::command]
pub async fn app_icon(icons: State<'_, IconCache>, path: String) -> Result<String, String> {
    icons.get(&path)
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    panel::hide(&app);
}
