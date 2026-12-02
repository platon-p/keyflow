# Clipboard history

Status: merged

## Requirements

- Search must find image entries by their displayed `Image …` title, including partial matches and dimensions.
- «Добавь в clipboard просмотрщик действие cmd y - quick preview»; use system Quick Look for images and files. The preview should behave like Finder, with no separate Dock app and above keyflow.

- «Сделай колонку элементов clipboard history на 20% уже и строку элемента на 20% выше»
- «сделай текст элемента крупнее»; «сделай нормальный курсор (в правой части, preview)
  если содержимое элемента - текст (хочется удобно выделять)».
- «добавь хинт с номерами элементов списка».
- «если нажать на длинный текст в превью то стрелки начинают работать как скролл и вернуться
  к режиму навигации по элементам не получается».
- «сделай плагин clipboard history. наподобие raycast»
- Clarified with the user:
  - ↵ **pastes** into the previous app (⌘V for you), ⌘↵ only copies. Needs Accessibility, requested
    at the first paste.
  - Stores **text, images and files**.
  - Keeps **3 months**; pinned items are never removed.
  - **List + preview** layout (Raycast-like).

## Behavior

- Image titles participate in history search, including `Image` and displayed dimensions.
- ⌘Y / Quick Preview opens the selected image or files in macOS Quick Look. Space or ⌘Y closes the preview and returns to keyflow; clicking another window closes both. Clicking inside the preview keeps it open.

- A **Clipboard** plugin with one command, **Clipboard History**. Running it (from results, or its
  global shortcut from Extensions — e.g. ⇧⌘V) opens the history view in the panel (the panel shows
  first if hidden).
- keyflow watches the system clipboard while running. Each new copy becomes an item: files (copied in
  Finder), else text, else an image. Copying something already in the history moves it to the top.
  Items from password managers (pasteboard marked concealed / transient / auto-generated) are not
  stored. Nothing leaves the machine (except favicon requests to a copied link's own site).
- View: search field ("Search clipboard history…") filters by text / file names; left a list — pinned
  first, then newest first — each row with the source app's icon and a one-line title (first line of
  text, file name(s), "Image 1280×720"); right a preview of the selected item (text, image, file list)
  with metadata: source app, copied time, characters / size / dimensions.
- The list width is 33.6% (previously 42%); rows are 38.4 px tall (previously 32 px).
- Follow-up: list titles use 16 px type (previously 14 px); the text preview uses a text-selection
  cursor. Arrow navigation must work after clicking or selecting text in the preview, while ⌘C
  continues to copy selected preview text.
- Holding ⌘ for 100 ms shows numbers over the icons of the first nine visible rows; ⌘1…9
  pastes that visible item. Numbers follow scrolling, with the main list's animation and reduced-motion
  support. Release ⌘ / window blur / opening actions hides them.
- Keys: ↑↓ select; **↵ Paste** (copy to the clipboard, hide the panel, ⌘V into the app that was in
  front); **⌥↵ Paste and Keep Window Open** («alt+enter… делает вставку но не закрывает
  окно»); successive pastes from one open panel are separated by a space («если последовательно
  применять то элементы должны быть разделены пробелом») — text items only. A keep-open paste doesn't move the item to the top, so the neighbours stay put
  («после вставки элемент двигается в топ и приходится искать соседа»); ↵ / ⌘↵ still do. **⌘↵ Copy** (copy, hide); **⇧⌘P Pin / Unpin**; **⌃X Delete**; ⌘K opens the same actions
  popup as for commands. Esc clears the search, then goes back to the command list.
- A text item that is exactly one http(s) link shows the **site's favicon** instead of the source app
  icon («ссылки должны показываться как favicon»): keyflow reads the site's home page for its declared
  icons (`<link rel=icon / apple-touch-icon>`, largest first), else `/favicon.ico`; the app icon shows
  until it loads or if there is none. This is the only network access — it tells that site its link
  is in your history; no third-party favicon service.
- Rows are **draggable** into other apps («элементы clipboard history должны быть draggable»): text
  as text, images as their PNG file, files as files (after a 4 px move with the button down; a click
  still selects, a double click pastes).
- Without Accessibility permission, ↵ copies, asks macOS for the permission and says so in the view.
- Items older than 3 months (by last copy) are deleted unless pinned (checked at startup).
- Disabling the Clipboard plugin in Settings → Extensions also stops recording (decided without
  asking — privacy).

## Implementation

- Quick Preview uses the in-process macOS `QLPreviewPanel` with the stored image path or copied file paths; the launcher supplies its data source through the responder chain. While it is open, a global mouse-down monitor dismisses both windows on a click outside the preview; the monitor is removed when the preview closes.
- Quick Look uses the launcher's non-activating panel behavior, and a local key monitor handles ⌘Y before Quick Look's own shortcut handling. The monitor is removed on close.

- `src-tauri/plugins/clipboard/`: `lib.rs` (plugin, managed `Clipboard` state, monitor thread,
  record / list / detail / copy / paste / pin / delete), `store.rs` (SQLite via `rusqlite` bundled:
  `clipboard.sqlite`, table `items`, unique content hash; unit-tested dedupe, order, search,
  retention), `pasteboard.rs` (AppKit read/write, ignored marker types, size caps: text 1 MB, image
  20 MB). Images are stored as `clipboard-images/<hash>.png`.
- Monitor: a thread wakes every 500 ms and runs a check on the main thread (`changeCount`); reading
  happens there, hashing/files/DB on a spawned thread. The first check is only a baseline (so the
  clipboard at launch isn't recorded). keyflow's own writes update `seen`, so they don't count as
  copies; copying/pasting from the history `touch`es the item (moves it to the top).
- Paste: `macos::accessibility_trusted(prompt)` (`AXIsProcessTrustedWithOptions`), pasteboard write,
  `panel::hide`, then 120 ms later `macos::post_paste(None)` (CGEvent ⌘V, keycode 9, HID tap). ⌥↵:
  no hide; ⌘V goes straight to the frontmost app's process (`CGEventPostToPid`), since keyflow's panel
  keeps the keyboard. The view remembers a keep-open paste happened (reset when the view remounts, i.e.
  every panel show) and asks for `separate`; Rust then types a space (keycode 49) before ⌘V for text.
- Favicons: `plugins/clipboard/src/favicon.rs` fetches in Rust (NSURLSession) because many sites send
  `Cross-Origin-Resource-Policy: same-origin`, which blocked loading `/favicon.ico` in the web view
  (Instagram didn't show). Cached per origin in memory and in `clipboard-favicons/` (an empty file =
  "no icon", not asked again). The `<link>` parsing is unit-tested.
- Drag out: `drag_out.rs` now takes a `Payload` (`Files` / `Text`, several dragging items fan out);
  `clipboard_drag_out(id)` builds it from the item (`clipboard::drag_payload`; images use the stored
  `clipboard-images/*.png`).
- Platform: `Plugin::opens_view` — `run_command` and the shortcut handler don't hide the panel for
  such commands; the plugin's `run` shows the panel if needed and emits `open-view`. `App.tsx` keeps a
  `view` state (reset on `panel-shown`) and renders `ClipboardView` instead of the command list; in a
  view, App only handles ⌘W / ⌘Q / ⌘,.
- UI: `src/clipboard/ClipboardView.tsx` (+ module CSS), `src/lib/format.ts` (relative time, sizes),
  `ActionPanel` now takes `title` + `actions` (shared with the command list), `SearchField` takes a
  placeholder, `useIcon` resolves `builtin:clipboard` to an inline SVG. `[data-no-drag]` keeps text
  selection in the preview from dragging the window.
- Clipboard keyboard handling listens on `window` so navigation also handles events targeting the
  document after selecting preview text. Plain ↑↓ restores search focus without scrolling; modified
  arrows retain native selection behavior. The handler yields to the actions popup and native copy.
- Window shortcuts (⌘W / ⌘Q to hide, ⌘, for Settings) are also handled there: the React panel's
  handler is bypassed when preview selection directs events outside it.

## Decisions

- SQLite instead of JSON: histories get large (texts up to 1 MB, thousands of items) and need search
  and partial updates.
- Content type priority: files > text > image (Finder copies carry names and icons too; apps put text
  next to rich formats). Formatting (RTF/HTML) isn't kept — only plain text.
- Content hash = `DefaultHasher` of kind + bytes (stable within a build; worst case after a Rust
  upgrade a re-copy makes a duplicate).
- Paste goes to whatever app takes the keyboard after the panel hides (the Raycast focus issue in
  launcher.md applies).
- After swapping NSWindow to NSPanel, set `_setPreventsActivation:YES` if available: adding
  NonactivatingPanel alone left click/selection activation enabled on macOS 27.0.1. This private API
  workaround was explicitly agreed and the user confirmed it preserves the previous window's focus.
  References: https://github.com/electron/electron/issues/53889 and
  https://github.com/wine-mirror/wine/blob/master/dlls/winemac.drv/cocoa_window.m#L966-L975.

## Verification

- `pnpm check` passed.
- User confirmed arrows restore search focus after preview selection, ⌘W works directly after
  selection, and the native activation-prevention workaround fixes the previous window losing focus.

## Open

Manual checks (not done):

- Search for `image`, a partial title, and displayed image dimensions; confirm matching images and text entries appear in the expected order.
- Select an image or file item and invoke ⌘Y or Quick Preview from ⌘K; check that the system preview appears above keyflow without a separate Dock app, closes, and returns focus to keyflow.
- Press ⌘Y repeatedly: Quick Preview alternates between open and closed, Clipboard History remains open, and the previous app does not receive the shortcut. Check ⌘Y → Space → ⌘Y repeatedly, clicking inside the preview, clicking another app, and pasting into the previous app.

- Check the narrower list and taller rows in the running app, including long titles and keyboard scrolling.
- Click/select long preview text → ↑↓ selects neighbouring history items; ⌘C copies selected text.
  Check the text cursor and larger list titles. Hold ⌘, scroll the list, then ⌘1…9: hints match the
  visible items and paste the chosen item. Check that ⌘K actions retain their own navigation/numbers.
- Copy text / a screenshot (⌃⇧⌘4) / files in Finder → they appear in Clipboard History with the
  source app; copying the same text again moves it up; a password copied from a password manager
  doesn't appear.
- ↵ the first time → macOS asks for Accessibility, the view says it copied; after allowing (may need a
  restart of keyflow), ↵ pastes into the previous app. ⌘↵ copies; ⇧⌘P pins (dot, stays on top); ⌃X
  deletes; ⌘K shows the actions; Esc clears search, then returns to commands.
- ⌥↵ pastes into the app behind while the panel stays open (CGEventPostToPid to an app that isn't
  key — unverified that every app accepts it).
- Assign a global shortcut to Clipboard History in Extensions → it opens the panel on the history.
- Dev and release builds need Accessibility separately (different binaries).
