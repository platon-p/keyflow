# Quicklinks

Status: implemented — change/quicklink-app

## Requirements

- «Сделай плагин quicklinks наподобие raycast.»
- Clarified with the user:
  - Created and edited in a **form in the panel** (Raycast-like: "Create Quicklink" command; Edit /
    Delete through ⌘K on a quicklink).
  - **No arguments** (`{argument}` placeholders) for now.
  - Originally opened with the default handler only.
  - Icon: the site's **favicon**.

- «добавь команду search quicklinks; в ней существующие quicklinks и по cmd+n открывается create
  quick link»

- «Сделай в quicklink настройку в каком приложении открывать picker с вариантом default»

- «добавь также возможность выбрать по cmd+<n> и нечеткий поиск например gch - Google Chrome»

- «сопроводи текстом ошибки; в поле ввода содержимого добавь возможность выбрать файл ... на cmd o; сабмит на cmd enter»

## Behavior

- Plugin **Quicklinks**. Command **Create Quicklink** opens a form in the panel; every saved quicklink
  is its own command (title = name, subtitle "Quicklink", favicon icon; a generic link icon when the
  link isn't a web link or the site has no icon). Quicklinks rank, count usage, get global shortcuts
  and show up in Settings → Extensions like any command.
- Command **Search Quicklinks** opens a list view of only the saved quicklinks (search field
  "Search quicklinks…", same ranking as the main search): ↵ opens, ⌘K shows the same actions,
  **⌘N** opens the Create Quicklink form, Esc clears the search, then goes back. Edit / Create opened
  from this list return to it on Esc. Empty: "No quicklinks yet — ⌘N to create one".
- Each quicklink shows its Open With selection and has a searchable popup with Default and installed applications with icons. The popup ranks applications with fuzzy search and ⌘1…9 selects one of the first nine results. Default previews the current system handler for the link, but remains dynamic when opened. Existing links default to Default. Running a quicklink opens its link with the selected application or default handler and hides the panel. Links: any URL
  with a scheme (`https://…`, `mailto:…`, `obsidian://…`); a bare `example.com/x` gets `https://`;
  a path (`/…` or `~/…`) opens the file/folder.
- ⌘K on a quicklink: **Open Quicklink** (↵), **Edit Quicklink** (⌘E), **Delete Quicklink** (⌃X —
  replaces Disable for quicklinks; deletes right away, the list refreshes, the panel stays open),
  then Configure command.
- Form: fields **Name**, **Link**, and **Open With** (Name focused; Tab / ⇧Tab cycle between them, including from the application search popup). ⌘↵ saves; ⌘O or the file button opens a file chooser and inserts the selected path;
  Esc goes back to the command list. Empty name/link → highlight each empty field and show its error text after saving is attempted, nothing saved; clear the highlight as the field is filled. Saving hides the
  panel and shows a toast ("Quicklink created" / "Quicklink saved"). Editing keeps the quicklink's
  id, so usage and its global shortcut stay.

## Implementation

- `src-tauri/plugins/quicklinks/`: `Quicklinks` (managed `Arc`, shared with the plugin) holds
  `quicklinks.json` in the data dir (`[{id, name, link, application}]`, written via tmp + rename); id = hex
  millis. `normalize_link` (unit-tested) adds `https://` unless the link is a path or has a scheme
  (`host:port` isn't a scheme). Paths open with `macos::open_path` (`~` expanded), the rest with
  `macos::open_url`.
- `Plugins` is now built in `setup` (it needs the data dir for quicklinks), before usage is loaded
  (usage pruning asks plugins whether commands exist).
- Platform changes: `Plugin::actions(key)` is per command (Create Quicklink keeps the default
  actions); `Plugin::run_action` returns `After::{HidePanel, KeepPanel}` (Edit opens the form,
  Delete refreshes the list via `index-updated`); the `open-view` event payload is
  `OpenView { view, id }`.
- Icons: `favicon:<url>` keys; `useIcon` resolves them through the favicon fetcher of the clipboard
  plugin (`clipboard_favicon`), falling back to `builtin:link`.
- Search Quicklinks: `search_quicklinks(query)` ranks the plugin's link commands (`is_link`) with
  the main search's `ranked` helper; UI `src/quicklinks/QuicklinksView.tsx` reuses `ResultList` /
  `ActionPanel`. The panel keeps a **stack of views** (`App.tsx`): a view opened from a view goes on
  top, Esc pops; the same view opened again replaces itself; panel show clears the stack.
- UI: `src/quicklinks/QuicklinkForm.tsx` (+ CSS module), IPC `quicklink(id)`,
  `save_quicklink(id?, name, link, application?)` (validates, saves, hides the panel, toast).

## Decisions

- Delete has no confirmation (same as Clipboard History's delete) and replaces Disable for
  quicklinks — disabling a link you made yourself makes little sense.
- Saving hides the panel with a toast (Raycast does the same) instead of returning to the list.

## Open

Manual checks (not done):

- Open the file chooser via ⌘O and the Link button; choose a file or cancel, and verify the form stays open and retains keyboard focus. Verify plain Enter does not save, ⌘Enter saves, and required fields show their error text.

- Cycle through all fields with Tab and Shift+Tab, including from the app search; Esc and ⌘W remain usable.

- Create and edit a quicklink with Default and a selected application; verify each opens in the expected app and the selection persists.

- Create Quicklink → form; ⌘↵ saves, toast, the panel hides; the quicklink shows in search with its
  favicon (or the link icon); ↵ opens it in the default browser.
- `github.com` is saved as `https://github.com`; `~/Downloads` opens Finder; `mailto:` opens Mail.
- ⌘K → Edit Quicklink (⌘E) prefilled, saving keeps usage and the global shortcut; Delete (⌃X)
  removes it and the list refreshes; empty name/link → invalid fields are highlighted.
- Search Quicklinks: lists only quicklinks, filters, ↵ opens, ⌘N → form → Esc back to the list,
  ⌘E edit → Esc back to the list, ⌃X deletes and the list refreshes.
- Quicklinks appear in Settings → Extensions; a global shortcut on a quicklink opens the link.
