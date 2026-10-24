// Typed wrappers over the Rust commands and events (src-tauri/src/commands.rs).
// This is the only module that talks to @tauri-apps/api.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface AppEntry {
  name: string;
  /** Absolute path to the .app bundle; unique, used as id. */
  path: string;
}

export interface SearchResponse {
  requestId: number;
  results: AppEntry[];
}

export function search(query: string, requestId: number): Promise<SearchResponse> {
  return invoke<SearchResponse>("search", { query, requestId });
}

/** Opens the app (or focuses it if running). Rust hides the panel on success. */
export function launch(path: string): Promise<void> {
  return invoke("launch", { path });
}

const icons = new Map<string, Promise<string>>();

/** PNG data URL of the app's icon, memoized per path. */
export function appIcon(path: string): Promise<string> {
  let icon = icons.get(path);
  if (!icon) {
    icon = invoke<string>("app_icon", { path });
    icon.catch(() => icons.delete(path));
    icons.set(path, icon);
  }
  return icon;
}

export function hidePanel(): Promise<void> {
  return invoke("hide_panel");
}

/** The panel was just shown: reset the query and focus the search field. */
export function onPanelShown(handler: () => void): Promise<UnlistenFn> {
  return listen("panel-shown", handler);
}

/** The set of installed apps changed: re-run the current query. */
export function onIndexUpdated(handler: () => void): Promise<UnlistenFn> {
  return listen("index-updated", handler);
}
