# Emojis

Status: implemented — change/emojis

## Requirements

- «Сделай расширение emojis. это grid эмодзи, primary - paste, secondary - copy»
- Clarified with the user:
  - Search in **English** only (no Russian keywords).
  - «like не показывает thumbs up» → search also by emojilib keywords.
  - Empty query: **Recently used** section, then the categories with headers; a query shows a flat
    grid of matches.
  - **No skin tone** picker for now (default yellow emojis only).
  - The clipboard: the emoji **stays** on the clipboard after paste and is **recorded** in Clipboard
    History like an ordinary copy.

## Behavior

- An **Emojis** plugin with one command, **Search Emojis**; it opens a grid view in the panel (the
  panel shows first if hidden, e.g. from the command's global shortcut).
- Search field "Search emojis…"; below, a grid of 8 columns. Empty query: "Recently used" (last 16
  pasted/copied, newest first; absent when empty), then Smileys & Emotion, People & Body, … Flags.
  A query: a flat grid — emojis whose name starts with it first, then a word of the name, a
  shortcode or a keyword starting with it (`like` → 👍, ❤️), then a substring match (Unicode order
  within each).
- The selected emoji's name shows at the bottom.
- Keys: ←→ previous/next emoji, ↑↓ the same column in the row above/below (across section
  headers; a shorter row clamps to its last emoji); **↵ Paste** (copy, hide the panel, ⌘V into the
  app in front); **⌘↵ Copy** (copy, hide); ⌘K actions popup with both; Esc clears the search, then
  goes back to the command list. Click selects, double click pastes.
- Without Accessibility permission ↵ only copies, asks macOS for it and says so in the view.
- Emojis newer than the running macOS can draw are left out.

## Implementation

- `src-tauri/src/plugins/emojis.rs`: plugin, managed `Emojis` state (recently used, persisted in
  `emoji-recent.json`), pure `search` / `push_recent` (unit-tested), `grid` / `paste` / `copy`. Data
  from the `emojis` crate (CLDR names, groups, GitHub shortcodes; `iter()` has default skin tones
  only) plus emojilib's keywords, `src-tauri/resources/emoji-keywords.json` (MIT, v4.0.3, 265 KB,
  `include_str!`, parsed on first search; prettier-ignored).
- Paste writes the pasteboard on the main thread **without** updating the clipboard monitor's
  `seen`, so the monitor records it; then `panel::hide`, 120 ms, `macos::post_paste`.
- Supported emoji version from the macOS version (`macos::os_version`, table in `emojis.rs`).
- Commands `emoji_grid`, `emoji_paste`, `emoji_copy`; UI `src/emojis/EmojiView.tsx` (+ CSS module),
  grid navigation in `src/emojis/grid.ts`.

## Decisions

- `emojis` crate instead of our own table: it already carries names, groups and shortcodes.
- Keywords from emojilib, not CLDR annotations: CLDR has no "like" for 👍; emojilib does.
- macOS → emoji version table (assumption from Apple release notes: 14.4 → 15.1, 15.4 → 16.0,
  26.4 → 17.0); rejected: font glyph coverage checks (don't work for ZWJ sequences).

## Open

Manual checks (not done):

- Search Emojis opens the grid; arrows move in 2D across sections; ↵ pastes into e.g. Notes and the
  emoji appears in Clipboard History; ⌘↵ copies.
- Recently used shows pasted emojis after reopening; survives restart.
- No empty squares (unsupported emojis) on macOS 15.2.
