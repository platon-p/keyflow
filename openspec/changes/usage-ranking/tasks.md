# Tasks

## 1. Usage store

- [x] 1.1 Add `apps/usage.rs`: entries `{count, last_used}`, `record(path, now)` with 1,000-sum ×0.9 decay and <0.5 drop, `frecency(path, now)` with the recency multipliers, prune of missing/90-day-old entries; unit tests for decay/drop and recent-beats-old; verify `cargo test` passes
- [x] 1.2 Persist to `usage.json` in the app data dir (load at startup into managed state, atomic background write on record, corrupt file → empty + log); verify launching an app creates/updates the file and restarting keyflow keeps the history

## 2. Ranking

- [x] 2.1 Extend `rank` with a frecency lookup: bounded boost `×(1 + 0.5·f/(f+10))` for queries, frecent-first then A–Z for the empty query; unit tests for "no" → Notion above Notes with Notion history, "term" → Terminal above a heavily used Alternative Remote, empty-query order, and unchanged behavior with no history; verify `cargo test` passes
- [x] 2.2 Pass usage into `search` and record a use in `launch` only after a successful `apps::launch`; prune on index refresh; verify opening Terminal a few times moves it to the top of the empty-query list and a failed launch (deleted app) does not change `usage.json`

## 3. Verification

- [x] 3.1 Run `openspec validate usage-ranking --strict`; verify it passes (the "target spec does not exist" info is expected until `scaffold-launcher` is archived)
- [x] 3.2 Run `pnpm check`; verify format, lint, TS, cargo fmt, clippy and cargo test all pass
- [ ] 3.3 Manual pass in `pnpm dev`: frequently opened apps rise for empty and short queries, a much better match still wins, ordering survives restart

## Workflow follow-up

- Archive `scaffold-launcher` first, then merge and `/opsx:archive usage-ranking`; `scripts/wt rm usage-ranking`.
- `rank.rs` is also touched by nothing in `panel-window-drag`, so the two changes merge independently.
