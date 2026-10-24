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

// Moving the panel: the UI only reports pointer down/move/up; Rust reads the cursor and positions
// the panel (with snapping and guides).

export function dragStart(): Promise<void> {
  return invoke("drag_start");
}

export function dragMove(): Promise<void> {
  return invoke("drag_move");
}

export function dragEnd(): Promise<void> {
  return invoke("drag_end");
}

/** Moves the panel to the default position on its screen and forgets the saved one. */
export function resetPosition(): Promise<void> {
  return invoke("reset_position");
}

/** Starts a system file drag of the app bundle. Call while the mouse button is down. */
export function dragAppOut(path: string): Promise<void> {
  return invoke("drag_app_out", { path });
}

/** Guide positions in guides-window points; `snapX`/`snapY` mark the guides the panel sits on. */
export interface GuidesUpdate {
  left: number;
  right: number;
  top: number;
  snapX: boolean;
  snapY: boolean;
}

export function onGuidesUpdate(handler: (guides: GuidesUpdate) => void): Promise<UnlistenFn> {
  return listen<GuidesUpdate>("guides-update", (e) => handler(e.payload));
}
