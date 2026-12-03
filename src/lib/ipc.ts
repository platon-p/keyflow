// Typed wrappers over the Rust commands and events (src-tauri/src/commands.rs).
// This is the only module that talks to @tauri-apps/api.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview, type DragDropEvent } from "@tauri-apps/api/webview";

export function onFileDrag(handler: (event: DragDropEvent) => void): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent((event) => handler(event.payload));
}

export function processId(): Promise<number> {
  return invoke<number>("process_id");
}

/** A plugin command, as search returns it (src-tauri/src/plugins/mod.rs). */
export interface Command {
  /** `<plugin>:<key>`, unique. */
  id: string;
  title: string;
  /** The kind of command, e.g. "Application". */
  subtitle: string;
  /** Icon key for `appIcon`: a bundle path or `type:<uniform type id>`. */
  icon: string;
  /** A file the row can be dragged out as (apps only). */
  file: string | null;
  /** The ⌘K actions; the first is the default (↵). */
  actions: Action[];
  /** Label of the command's global shortcut, e.g. "⌃⌥T". */
  shortcut: string | null;
  /** Whether this application is currently running. */
  running: boolean;
  /** Shown as a full-width card instead of a row (a calculation's answer). */
  card: {
    question: string;
    answer: string;
    /** Unit or currency code of a simple input, when recognized. */
    questionUnit?: string | null;
    /** Unit or currency code of the computed result, when recognized. */
    answerUnit?: string | null;
    /** Unix seconds of the rate provider's last update, when known. */
    rateUpdated?: number | null;
    /** Unix seconds when the rate table was downloaded. */
    rateFetched?: number | null;
  } | null;
}

export interface Action {
  /** "open" (default, see `runCommand`), "disable" or plugin-specific like "hide" (see `runAction`). */
  id: string;
  title: string;
  /** Spec like "Enter" or "control+KeyX" (see lib/shortcut.ts). */
  shortcut: string | null;
  /** The popup draws a divider where the group changes (default 0). */
  group?: number;
}

export interface SearchResponse {
  requestId: number;
  results: Command[];
}

export function search(query: string, requestId: number): Promise<SearchResponse> {
  return invoke<SearchResponse>("search", { query, requestId });
}

/**
 * Runs the command (opens the app, the settings pane, …). Rust hides the panel on success and logs
 * the run with the query the results came from and the command's 0-based position in them.
 */
export function runCommand(id: string, query: string, position: number): Promise<void> {
  return invoke("run_command", { id, query, position });
}

/** Runs a non-default action of command `id` (e.g. "disable"). */
export function runAction(id: string, action: string): Promise<void> {
  return invoke("run_action", { id, action });
}

const icons = new Map<string, Promise<string>>();
const loadedIcons = new Map<string, string>();

/** PNG data URL of the icon for `path` (a file path or `type:<uniform type id>`), memoized. */
export function appIcon(path: string): Promise<string> {
  let icon = icons.get(path);
  if (!icon) {
    icon = invoke<string>("app_icon", { path });
    icon.then(
      (url) => loadedIcons.set(path, url),
      () => icons.delete(path),
    );
    icons.set(path, icon);
  }
  return icon;
}

/** The icon for `path` if it has already been loaded, so rows can render it on mount. */
export function loadedIcon(path: string): string | undefined {
  return loadedIcons.get(path);
}

export function hidePanel(): Promise<void> {
  return invoke("hide_panel");
}

/** The panel was hidden, regardless of how it was dismissed. */
export function onPanelHidden(handler: () => void): Promise<UnlistenFn> {
  return listen("panel-hidden", handler);
}

export interface PanelPreparation {
  id: number;
  view: OpenView | null;
}

/** Prepare the next screen while the panel is still hidden. */
export function onPanelPrepare(
  handler: (preparation: PanelPreparation) => void,
): Promise<UnlistenFn> {
  return listen<PanelPreparation>("panel-prepare", (e) => handler(e.payload));
}

/** Recover an opening requested before the UI subscribed. */
export function panelPreparation(): Promise<PanelPreparation | null> {
  return invoke("panel_preparation");
}

/** The prepared screen has committed and had a rendering opportunity; reveal this opening. */
export function panelReady(id: number): Promise<void> {
  return invoke("panel_ready", { id });
}

/** The set of commands (or their visibility) changed: re-run the current query. */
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

// Toast window.

/** A toast (src-tauri/src/toast.rs); `null` clears the view after it was hidden. */
export interface Toast {
  /** Changes with every toast. */
  id: number;
  kind: "success" | "failure";
  title: string;
  message: string | null;
}

export function onToast(handler: (toast: Toast | null) => void): Promise<UnlistenFn> {
  return listen<Toast | null>("toast", (e) => handler(e.payload));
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

/** "Configure command" from the panel: show this command in Settings → Extensions. */
export function onConfigureCommand(handler: (id: string) => void): Promise<UnlistenFn> {
  return listen<string>("configure-command", (e) => handler(e.payload));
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

/** Keyboard layout selected when root search opens; `null` = leave the layout alone. */
export type Layout = "en" | "ru";

export function layoutOnOpen(): Promise<Layout | null> {
  return invoke<Layout | null>("layout_on_open");
}

export function setLayoutOnOpen(layout: Layout | null): Promise<void> {
  return invoke("set_layout_on_open", { layout });
}

/** Releases the global hotkey while a new one is recorded, so pressing it reaches the page. */
export function pauseHotkey(): Promise<void> {
  return invoke("pause_hotkey");
}

/** Re-registers the hotkey after `pauseHotkey`. */
export function resumeHotkey(): Promise<void> {
  return invoke("resume_hotkey");
}

export interface ExtensionCommand {
  id: string;
  title: string;
  icon: string;
  /** Excluded from search results. */
  hidden: boolean;
  /** Global shortcut label, e.g. "⌃⌥T". */
  shortcut: string | null;
}

export interface Extension {
  id: string;
  title: string;
  /** When false, none of its commands appear in search results. */
  enabled: boolean;
  /** A–Z. */
  commands: ExtensionCommand[];
}

/** Every plugin with its commands, for the Settings window. */
export function extensions(): Promise<Extension[]> {
  return invoke<Extension[]>("extensions");
}

export function setPluginEnabled(id: string, enabled: boolean): Promise<void> {
  return invoke("set_plugin_enabled", { id, enabled });
}

/**
 * Sets (`spec`, see lib/shortcut.ts) or removes (`null`) the global shortcut of command `id`, and
 * resumes paused global shortcuts. Resolves to the new label; rejects with a message if the combo is
 * invalid, already bound, or refused by the system (the old shortcut then stays).
 */
export function setCommandShortcut(id: string, spec: string | null): Promise<string | null> {
  return invoke<string | null>("set_command_shortcut", { id, spec });
}

export function setCommandHidden(id: string, hidden: boolean): Promise<void> {
  return invoke("set_command_hidden", { id, hidden });
}

// Panel views opened by commands (e.g. the clipboard history).

export interface OpenView {
  view: "clipboard" | "quicklinks" | "quicklink" | "emojis" | "notes" | "raycast-import";
  /** What the view is about, e.g. the quicklink to edit (`null`: create one). */
  id: string | null;
}

/** A command asked the panel to show one of its views. */
export function onOpenView(handler: (view: OpenView) => void): Promise<UnlistenFn> {
  return listen<OpenView>("open-view", (e) => handler(e.payload));
}

// Emojis (src-tauri/src/plugins/emojis.rs).

export interface EmojiItem {
  emoji: string;
  name: string;
}

export interface EmojiSection {
  /** Empty for search results. */
  title: string;
  emojis: EmojiItem[];
}

/** Recently used and the groups for an empty query, else one section of matches. */
export function emojiGrid(query: string): Promise<EmojiSection[]> {
  return invoke<EmojiSection[]>("emoji_grid", { query });
}

/**
 * Copies `emoji`, hides the panel and pastes it with ⌘V. Resolves `false` when it only copied
 * because Accessibility isn't granted yet.
 */
export function emojiPaste(emoji: string): Promise<boolean> {
  return invoke<boolean>("emoji_paste", { emoji });
}

export function emojiCopy(emoji: string): Promise<void> {
  return invoke("emoji_copy", { emoji });
}

// Quicklinks (src-tauri/src/plugins/quicklinks.rs).

export interface Quicklink {
  id: string;
  name: string;
  link: string;
  application: string | null;
}

export function quicklinkDefaultApplication(link: string): Promise<string | null> {
  return invoke("quicklink_default_application", { link });
}

export function searchQuicklinkApps(query: string, defaultName: string): Promise<string[]> {
  return invoke("search_quicklink_apps", { query, defaultName });
}

export function quicklinkChooseFile(): Promise<string | null> {
  return invoke("quicklink_choose_file");
}

export interface RaycastImportReport {
  quicklinksImported: number;
  notesImported: number;
  duplicatesSkipped: number;
  unsupportedSkipped: number;
  warnings: string[];
}

export function importRaycast(path: string, password: string): Promise<RaycastImportReport> {
  return invoke("import_raycast", { path, password });
}

export function quicklinkApps(): Promise<{ name: string; path: string }[]> {
  return invoke("quicklink_apps");
}

/** The saved quicklinks matching `query`, ranked like `search` (Search Quicklinks view). */
export function searchQuicklinks(query: string, requestId: number): Promise<SearchResponse> {
  return invoke<SearchResponse>("search_quicklinks", { query, requestId });
}

export function quicklink(id: string): Promise<Quicklink> {
  return invoke<Quicklink>("quicklink", { id });
}

/** Creates (`id` null) or updates a quicklink; hides the panel and shows a toast. */
export function saveQuicklink(
  id: string | null,
  name: string,
  link: string,
  application: string | null,
): Promise<void> {
  return invoke("save_quicklink", { id, name, link, application });
}

// Clipboard history (src-tauri/src/plugins/clipboard).

export type ClipboardKind = "text" | "image" | "files";

export interface ClipboardSummary {
  id: number;
  kind: ClipboardKind;
  /** One line: first line of text, file name(s), "Image 1280×720". */
  title: string;
  sourceName: string | null;
  /** Bundle path of the app it was copied in, for its icon. */
  sourcePath: string | null;
  /** Unix seconds. */
  copied: number;
  pinned: boolean;
  /** Set when the item is a single web link. */
  url: string | null;
}

export interface ClipboardDetail {
  id: number;
  kind: ClipboardKind;
  text: string | null;
  files: string[];
  /** PNG data URL. */
  image: string | null;
  width: number | null;
  height: number | null;
  bytes: number | null;
  sourceName: string | null;
  sourcePath: string | null;
  created: number;
  copied: number;
  pinned: boolean;
}

/** Open an image or file item in macOS Quick Look. */
export function clipboardQuickPreview(id: number): Promise<void> {
  return invoke("clipboard_quick_preview", { id });
}

/** Pinned first, then most recently copied; filtered by `query` (text and file paths). */
export function clipboardItems(query: string): Promise<ClipboardSummary[]> {
  return invoke<ClipboardSummary[]>("clipboard_items", { query });
}

export function clipboardItem(id: number): Promise<ClipboardDetail> {
  return invoke<ClipboardDetail>("clipboard_item", { id });
}

/**
 * Copies the item and pastes it into the app in front, hiding the panel unless `keepOpen`. With
 * `separate`, a text item is preceded by a typed space (successive pastes from one open panel).
 * Resolves `false` when it only copied because Accessibility isn't granted yet (macOS was asked; the
 * panel stays open).
 */
export function clipboardPaste(id: number, keepOpen = false, separate = false): Promise<boolean> {
  return invoke<boolean>("clipboard_paste", { id, keepOpen, separate });
}

/** Copies the item and hides the panel. */
export function clipboardCopy(id: number): Promise<void> {
  return invoke("clipboard_copy", { id });
}

export function clipboardPin(id: number, pinned: boolean): Promise<void> {
  return invoke("clipboard_pin", { id, pinned });
}

export function clipboardDelete(id: number): Promise<void> {
  return invoke("clipboard_delete", { id });
}

const favicons = new Map<string, Promise<string>>();

/** Data URL of the site icon for a link (fetched by keyflow from that site, cached), memoized. */
export function clipboardFavicon(url: string): Promise<string> {
  let icon = favicons.get(url);
  if (!icon) {
    icon = invoke<string>("clipboard_favicon", { url });
    favicons.set(url, icon);
  }
  return icon;
}

/** Starts a system drag of the item (text, image file, files). Call while the mouse button is down. */
export function clipboardDragOut(id: number): Promise<void> {
  return invoke("clipboard_drag_out", { id });
}

/** The clipboard history changed (new copy, pin, delete). */
export function onClipboardUpdated(handler: () => void): Promise<UnlistenFn> {
  return listen("clipboard-updated", handler);
}

// Notes (src-tauri/plugins/notes).

export interface NoteSummary {
  id: string;
  /** First line of the note without markdown markers; "Untitled" if empty. */
  title: string;
  /** Unix seconds. */
  modified: number;
}

export interface Note {
  id: string;
  /** Markdown. */
  content: string;
  /** Unix seconds. */
  modified: number;
}

/** Notes matching `query` in title or content, newest modified first. */
export function notesList(query: string): Promise<NoteSummary[]> {
  return invoke<NoteSummary[]>("notes_list", { query });
}

/** Reads the note from its file. */
export function note(id: string): Promise<Note> {
  return invoke<Note>("note", { id });
}

/** Writes the note's markdown; blank content deletes its file. */
export function noteSave(id: string, content: string): Promise<void> {
  return invoke("note_save", { id, content });
}

export function noteDelete(id: string): Promise<void> {
  return invoke("note_delete", { id });
}

/** Hides the panel and shows the note in the Notes window. */
export function noteOpen(id: string): Promise<void> {
  return invoke("note_open", { id });
}

/** Hides the Notes window (it then gets `onNotesHidden` and saves). */
export function notesWindowHide(): Promise<void> {
  return invoke("notes_window_hide");
}

/** Keeps the Notes window above other apps (or not); remembered. */
export function notesSetAlwaysOnTop(on: boolean): Promise<void> {
  return invoke("notes_set_always_on_top", { on });
}

export function notesWindowState(): Promise<{ alwaysOnTop: boolean }> {
  return invoke<{ alwaysOnTop: boolean }>("notes_window_state");
}

/** The Notes window should show note `id` (`isNew`: a new note with no file yet). */
export function onNotesOpen(
  handler: (open: { id: string; isNew: boolean }) => void,
): Promise<UnlistenFn> {
  return listen<{ id: string; isNew: boolean }>("notes-open", (e) => handler(e.payload));
}

/** The Notes window was hidden. */
export function onNotesHidden(handler: () => void): Promise<UnlistenFn> {
  return listen("notes-hidden", handler);
}
