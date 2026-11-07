# Notes

Status: merged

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

- «хочу видеть у заметочного окна верхушку. macos "светофорчик", название и кнопка pin. первый показывается только если мышь наведена на окошко»
- «внизу полоска с characters (видно постоянно)»
- «еще хочу чтобы после `##<space>` был не просто курсор побольше а еще плейсхолдер»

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
  - Empty headings show `Heading 1` / `Heading 2` / `Heading 3` while the cursor is in them,
    including after typing a markdown heading marker and space. Typing text hides the placeholder.
  - Saved automatically (shortly after typing stops, and when the window hides). A note left empty
    is not kept (no file).
  - A permanent top bar shows the current note title and pin. Native macOS traffic lights appear
    only while the pointer is over the window (including when another app is active).
  - A permanent bottom bar shows the live character count of the rendered plain text, including
    spaces and line breaks, excluding markdown syntax.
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

## Implementation

- **Plugin crate** `src-tauri/plugins/notes` (`keyflow-notes`, depends only on `keyflow-plugin`):
  - `store.rs`: `Store` over `<app data>/notes/<id>.md`. `list(query)` reads every `.md` file
    (title + content filter, case-insensitive; mtime desc, then id desc), `read`, `save` (atomic
    tmp + rename; blank content removes the file), `delete`, `new_id` (milliseconds since the
    epoch, bumped until no file has it). Ids are file stems, so `.md` files dropped in from
    elsewhere show up too; ids with `/`, `\`, NUL or a leading `.` are rejected. Unit tests:
    `title` and the list order/filter (`matching`).
  - `lib.rs`: managed `Notes` (store + `notes-window.json` `{ alwaysOnTop, frame }`, default
    always on top). `NotesPlugin` (Create Note → `show(new_id, isNew: true)`, the app hides the
    panel after the run; Manage Notes → `host(app).open_view("notes")`). `init` (startup) applies
    always-on-top and the saved frame (logical points; skipped if its top-left is on no connected
    screen). `on_window_event` (the app forwards the `notes` window's events): `CloseRequested` →
    prevent + `hide`; `Moved`/`Resized` → frame written (only when it changed). `show` = show +
    focus + emit `notes-open { id, isNew }`; `hide` = hide + emit `notes-hidden`; `open` (Manage
    → ↵) hides the panel first. `set_always_on_top` via Tauri's `set_always_on_top`, persisted.
- **App**: `notes` window in `tauri.conf.json` (560×640, min 360×260, hidden, centered,
  `alwaysOnTop`, `skipTaskbar`, no minimize/maximize, `titleBarStyle: Overlay` + `hiddenTitle`,
  popover vibrancy like Settings), `capabilities/notes.json` (`core:default` +
  `core:window:allow-start-dragging` for the title bar drag region), `notes.html` Vite entry;
  `lib.rs` manages `Notes`, calls `keyflow_notes::init` after the other windows, forwards the
  window's events; thin commands in `commands.rs` (`notes_list`, `note`, `note_save`,
  `note_delete`, `note_open`, `notes_window_hide`, `notes_set_always_on_top`,
  `notes_window_state`) with wrappers in `src/lib/ipc.ts`; registry entry after Emojis;
  `builtin:note` icon in `useIcon`.
- **Native chrome** `src-tauri/src/notes_window.rs`: a content-view tracking area toggles the
  native Close / Miniaturize / Zoom buttons on pointer enter/exit, active even when another app
  has focus. Its zero-size owner view is retained by the content view and does not intercept input.
  Focus rechecks pointer position for reopening under a stationary cursor.
- **UI** (`src/notes/`):
  - `editor.ts`: Tiptap 3 extensions shared by both editors — StarterKit (headings 1–3, no
    underline, Link without open-on-click, autolink), TaskList + TaskItem (nested), Placeholder,
    `@tiptap/markdown`; ⌘⇧X → strikethrough; a `[ ] ` / `[x] ` input rule inside a bullet item
    lifts that item out and turns it into a task (so `- [ ] ` makes a task, not a bullet with a
    nested task list). `content.module.css` styles the rendered markdown.
    Placeholder text adapts to heading level; empty-heading CSS uses the node's `is-empty` class,
    so it also works beyond the first block and in nonempty notes.
  - `NotesWindow.tsx`: permanent drag-region title bar with live plain-text title (ellipsis for
    long titles) and pin button (top right); permanent footer with Unicode code-point count from
    plain editor text (spaces and single line breaks included), updated on editor create/update; the editor
    (`NoteEditor`, recreated on every `notes-open` — fresh content from the file and a fresh undo
    history), Esc / ⌘W → `notesWindowHide`, ⇧⌘T → toggle pin. Saves 400 ms after the last change,
    on `notes-hidden`, and before switching notes (save finishes before the next note is read); an
    empty editor saves `""` (file removed).
  - `NotesView.tsx` (panel view `notes`): search, list (title + relative time), read-only Tiptap
    preview, ↵ / double click open, ⌃X twice within 3 s deletes (message line asks; any other
    non-modifier key cancels), ⌘K Open / Delete (Delete from the popup = the first ⌃X), Esc
    clears the search then goes back.

## Decisions

- No `notes.json` index: title comes from the first line, order from the file's mtime — the `.md`
  files stay the only source of truth and can be edited elsewhere.
- The Notes window is the plugin's own (it shows/hides it through Tauri directly); only its
  declaration (`tauri.conf.json`, capability, HTML entry) lives in the app. `Host` doesn't grow.
- A regular window (not an `NSPanel`) so it can take the keyboard like Settings; always-on-top via
  Tauri's safe API — no new `unsafe`.
- **`@tiptap/markdown`** (official, versioned with Tiptap 3) instead of `tiptap-markdown` (0.9,
  built for Tiptap 2). Round-trip of headings, emphasis, strike, code, links, nested / ordered /
  task lists, quotes, code blocks and rules checked headlessly with its `MarkdownManager`: only
  blank lines get normalized.
- **Tiptap pinned to 3.32.2**, not the latest 3.33.0: pnpm's minimum release age refused 3.33.0
  (published the same day) and auto-wrote a `pnpm-workspace.yaml` exclusion list; the gate was
  kept and the exclusions dropped.
- **Note id = milliseconds since the epoch** instead of the planned `YYYYMMDD-HHMMSS-xxxx`: equally
  time-based and sortable, no date formatting code (local time would need a time zone crate).
- **Save on hide is done by the window**: Rust hides the window and emits `notes-hidden`, the page
  flushes its pending save — one path for Esc, ⌘W and the close button.
- **Frame is written on every `Moved`/`Resized` that changes it** (small JSON, atomic write), so
  it survives a quit without a hide.

## Open

`pnpm check` passed (format, lint, TypeScript, Rust fmt/clippy, workspace tests).

User accepted the window chrome, character footer and heading placeholders. Heading placeholders
were confirmed after restarting the app (the existing editor retained old options through HMR).

Remaining manual checks (not independently verified):

- Create Note → window opens with the cursor in an empty note; typing `# Title`, `- [ ] task`,
  `**bold**` formats live; the file appears in `notes/`; an empty note leaves no file.
- Switching to another app keeps the window on top; ⇧⌘T / pin button turns it off (window goes
  behind), state survives restart; Esc / ⌘W hide; size/position survive restart.
- Manage Notes lists notes newest first, search by content works, ↵ opens, ⌃X ⌃X deletes.
- A markdown file round-trips without losing formatting (headings, lists, tasks, code, links).
- Typing `- [ ] ` in a new line and in the middle of an existing bullet list makes a task item;
  task checkboxes toggle by click; ⌘B / ⌘I / ⌘⇧X / ⌘E / ⌘Z / ⇧⌘Z work (the app menu's Edit
  Undo/Redo items must not swallow ⌘Z).
- After Esc / ⌘W the previously active app may not get the keyboard back (keyflow stays active
  with no visible window) — check; Settings behaves the same today.
- The pin button and the title bar drag the window / don't steal the editor's cursor.
