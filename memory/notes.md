# Notes

Status: planned

## Requirements

- «сделай плагин Notes как в raycast (floating window с md заметкой). команды create, manage notes»
- Clarified with the user:
  - Editor: **WYSIWYG** (Notion-like: markdown syntax turns into formatting as you type), stored as
    markdown.
  - Window: **stays on top of other apps** until closed, **with a toggle** in the window to turn
    "always on top" off/on («1й но с тоглом» → «а»: a toggle inside the window, not a separate
    Toggle Notes command).
  - Storage: **`.md` files**, one per note.
  - Scope: only **Create Note** and **Manage Notes** — no ⌘N/⌘P in the window, no pins, no
    Recently Deleted («ничего»).

## Behavior

- A **Notes** plugin with two commands:
  - **Create Note** — hides the panel and opens the Notes window with a new empty note, cursor in
    the editor.
  - **Manage Notes** — opens a panel view: search field "Search notes…", list of notes on the left
    (newest modified first; title + relative modified time), read-only rendered preview of the
    selected note on the right. Search matches title and content.
- **Notes window** — a separate window (not the launcher panel), one note at a time:
  - WYSIWYG markdown editor: headings (`#`–`###`), bold, italic, strikethrough, inline code, code
    blocks, blockquotes, bullet / ordered / task lists (checkboxes clickable), links, horizontal
    rules. Typing markdown syntax converts it (`# ` → heading, `- [ ] ` → task, `**x**` → bold);
    the usual shortcuts work (⌘B, ⌘I, ⌘⇧X strikethrough, ⌘E inline code, ⌘Z / ⇧⌘Z).
  - The note's title is its first line (markdown markers stripped); an empty note is "Untitled".
  - Saved automatically (shortly after typing stops, and when the window hides). A note left empty
    is not kept (no file).
  - **Always on top by default**: stays above other apps' windows when you switch away. A pin
    button in the window's top-right corner and **⇧⌘T** toggle it; the choice is remembered.
  - **Esc** or **⌘W** or the close button hides the window (the note is saved). Size and position
    are remembered across restarts.
  - Opening another note (from Manage Notes) while the window is open saves the current one and
    switches.
- Manage Notes keys: ↑↓ select; **↵ Open** (hides the panel, shows the note in the Notes window);
  **⌃X Delete** — asks to confirm in the view («Press ⌃X again to delete "<title>"»); a second ⌃X
  within 3 s deletes the file; any other key cancels; ⌘K actions popup with Open / Delete; Esc
  clears the search, then goes back to the command list. Double click opens.
- Notes are not watched for outside edits; a note is read from its file each time it is opened.

## Implementation (planned)

- **Plugin crate** `src-tauri/plugins/notes` (`keyflow-notes`), depends only on `keyflow-plugin` /
  `keyflow-macos` (see architecture.md):
  - `store.rs`: notes dir `<app data>/notes/`, file `<id>.md` (id: time-based, sortable, e.g.
    `20261105-143012-ab12`), `list(query)` (modified desc, filter title/content, case-insensitive),
    `read`, `save` (blank content → delete the file), `delete`. Pure helpers `title(markdown)` and
    the list ordering/filter are unit-tested; file IO is not.
  - `lib.rs`: `NotesPlugin` (commands `create`, `manage`; Manage opens the panel view `notes` via
    `host(app).open_view`; Create hides the panel via `host` and shows the window), managed
    `Notes` state, window functions: `show(app, id, is_new)` (show + focus the `notes` window, emit
    `notes-open { id, isNew }` to it), `hide`, `set_always_on_top(bool)` (Tauri
    `set_always_on_top`, persisted), window frame persistence in `notes-window.json`
    (`{ alwaysOnTop, frame }`, restored at startup).
- **App**: `notes` window in `tauri.conf.json` (hidden at startup, `url: notes.html`, ~560×640,
  resizable with a min size, `alwaysOnTop: true`, `skipTaskbar`, transparent title bar / overlay
  style, vibrancy like Settings), `capabilities/notes.json`, `notes.html` Vite entry; `lib.rs`:
  register state, `on_window_event` for `notes` — `CloseRequested` → prevent + hide, `Moved` /
  `Resized` → persist frame; thin commands in `commands.rs` (`notes_list`, `note`, `note_save`,
  `note_delete`, `note_open`, `notes_window_hide`, `notes_set_always_on_top`,
  `notes_window_state`) + wrappers in `src/lib/ipc.ts`; registry entry; `builtin:note` icon in
  `useIcon`.
- **UI**: `src/notes/` — `main.tsx` + `NotesWindow.tsx` (Tiptap editor, listens to `notes-open`,
  debounced save ~400 ms + save on hide, pin button, Esc/⌘W/⇧⌘T), `NotesView.tsx` (Manage Notes
  panel view, list + read-only Tiptap preview), shared `editor.ts` (Tiptap extensions + markdown
  conversion, used by both). Tiptap (ProseMirror) with StarterKit, TaskList/TaskItem, Link,
  Placeholder and a markdown extension (official `@tiptap/markdown` if it is stable, else
  `tiptap-markdown`) — headless, styled with our CSS modules.

## Decisions

- No `notes.json` index: title comes from the first line, order from the file's mtime — the `.md`
  files stay the only source of truth and can be edited elsewhere.
- The Notes window is the plugin's own (it shows/hides it through Tauri directly); only its
  declaration (`tauri.conf.json`, capability, HTML entry) lives in the app. `Host` doesn't grow.
- A regular window (not an `NSPanel`) so it can take the keyboard like Settings; always-on-top via
  Tauri's safe API — no new `unsafe`.

## Open

Manual checks (not done):

- Create Note → window opens with the cursor in an empty note; typing `# Title`, `- [ ] task`,
  `**bold**` formats live; the file appears in `notes/`; an empty note leaves no file.
- Switching to another app keeps the window on top; ⇧⌘T / pin button turns it off (window goes
  behind), state survives restart; Esc / ⌘W hide; size/position survive restart.
- Manage Notes lists notes newest first, search by content works, ↵ opens, ⌃X ⌃X deletes.
- A markdown file round-trips without losing formatting (headings, lists, tasks, code, links).
