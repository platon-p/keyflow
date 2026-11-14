# Frequently used apps rank higher

Status: merged

## Requirements

- «Часто используемые айтемы должны быть выше в выдаче.»
- «давай учитывать только запуски из лаунчера» — global shortcuts do not affect ranking.
- «пиши лог открытий. есть план потом считать score по окну или нескольким окнам (с разными весами)»
  — each entry: time, command, query and the command's position for that query; kept forever.

- «давай сделаем поисковые ассоциации» — use existing history; exact query ignoring case.

## Behavior

- Successful launches from the launcher count toward ranking; global shortcuts do not. Failed
  launches don't count. Stored locally only.
- Existing ranking data is preserved, including past shortcut launches, because its counts do not
  distinguish the launch origin.
- Non-empty query: match score × `(1 + 0.5 · f / (f + 10))` (≤ ×1.5), so usage reorders similar
  matches ("no": Notion above Notes after one recent launch) but never lifts a scattered match over a
  prefix match ("term": Terminal stays above a heavily used "Alternative Remote").
- For a nonempty query, the most recently selected command for the same query (case-insensitive) comes first among ordinary results, even if its name no longer matches. Shortcut runs do not create associations. Query-specific results remain first.
- Empty query: apps with history first (most frecent first, ties A–Z), then the rest A–Z.
- Old habits fade; entries for missing apps or unused for 90 days are dropped.
- **Run log:** every successful run is also appended to `history.jsonl` (app data dir), one JSON
  object per line: `{"ts": <unix secs>, "id": "<command id>", "query": "<query as typed>",
"position": <0-based index in the results>}`. Never pruned or rewritten. Used to restore search associations.

## Implementation

- `plugins/history.rs`: restores the latest panel selection per normalized query from the run log on a background thread; new selections update the in-memory map immediately. Append-only writer (one `write` per line under a mutex, `O_APPEND`); a write
  failure is logged and never fails the run. `run_command` takes `query` and `position` from the UI.
- `plugins::run` records usage only for panel runs; eligible shortcut runs remain in the run log.
- `plugins/usage.rs` (was `apps/usage.rs`): per command id `{count, last_used}`; record: `count += 1`; when the sum of counts > 1000
  all ×0.9, entries < 0.5 dropped. Frecency = count × recency (<1 h ×4, <1 day ×2, <1 week ×1,
  <1 month ×0.5, older ×0.25). Pruned at startup and on index refresh.
- `usage.json` (`version: 1`) in the app data dir, atomic background writes; corrupt → empty; no data
  dir → memory only.
- Root search puts the associated visible command before other ordinary results, even if it no longer fuzzy-matches. Query-specific results stay first; Search Quicklinks uses ordinary ranking.
- `rank()` takes a frecency lookup; `search` reads usage with one `now` per query; `launch` records
  after success. Unit tests cover decay/drop, recent-beats-old, pruning and the ranking scenarios.

## Decisions

- Log separate from `usage.json`: append-only, so a build that doesn't know it can't corrupt it (an old
  build did wipe migrated `usage.json` entries once), and windows can be recomputed from scratch.
- `query` is the raw query the results were computed for; `position` is 0-based (Cmd+1 on a scrolled
  list logs the real index).

- zoxide-style aging over per-visit history (Firefox): less data, same visible result.
- Bounded multiplicative boost over an additive one: additive would dominate short queries.

## Open

- Manual: launch a command repeatedly by global shortcut and verify its ranking does not rise; then
  launch it from the panel and verify its ranking rises.

- Manual (run log): after opening a couple of commands, `history.jsonl` has one line each with the
  right query and position (incl. Cmd+N on a scrolled list); a failed run adds nothing.

- Manual: `usage.json` appears after a launch and survives restart; Terminal rises after a few launches;
  a failed launch doesn't change the file.
- User accepted the search associations after trying them; log recovery and shortcut exclusion are covered by automated tests; a real restart remains unchecked.
- Not planned: history reset UI, favorites.
