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

// Settings window.

/** Opens the Settings window (or brings it forward) and hides the panel. */
export function openSettings(): Promise<void> {
  return invoke("open_settings");
}

/** Hides the Settings window. */
export function closeSettings(): Promise<void> {
  return invoke("close_settings");
}

/** The Settings window was just shown: refresh what it displays. */
export function onSettingsShown(handler: () => void): Promise<UnlistenFn> {
  return listen("settings-shown", handler);
}

export interface HotkeyInfo {
  /** As shown to the user, e.g. "⌥Space". */
  label: string;
  /** The hotkey could not be registered (taken by another app or the system). */
  unavailable: boolean;
  /** Set by the KEYFLOW_HOTKEY env var; can't be changed. */
  overridden: boolean;
}

export function hotkeyInfo(): Promise<HotkeyInfo> {
  return invoke<HotkeyInfo>("hotkey_info");
}

/**
 * Changes the global hotkey (`spec` like "alt+Space", see lib/shortcut.ts) and saves it.
 * Rejects with a message if it is invalid or taken; the old hotkey then stays.
 */
export function setHotkey(spec: string): Promise<HotkeyInfo> {
  return invoke<HotkeyInfo>("set_hotkey", { spec });
}

/** Releases the global hotkey while a new one is recorded, so pressing it reaches the page. */
export function pauseHotkey(): Promise<void> {
  return invoke("pause_hotkey");
}

/** Re-registers the hotkey after `pauseHotkey`. */
export function resumeHotkey(): Promise<void> {
  return invoke("resume_hotkey");
}

export interface SettingsApp extends AppEntry {
  /** Excluded from search results. */
  hidden: boolean;
}

/** All installed apps A–Z with their visibility. */
export function settingsApps(): Promise<SettingsApp[]> {
  return invoke<SettingsApp[]>("settings_apps");
}

export function setAppHidden(path: string, hidden: boolean): Promise<void> {
  return invoke("set_app_hidden", { path, hidden });
}
