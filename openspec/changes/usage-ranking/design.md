# Design

## Context

From `scaffold-launcher`: `apps/rank.rs` scores with `nucleo-matcher` (score desc → shorter name → A–Z,
empty query alphabetical, cap 50); `commands::launch` calls `apps::launch` and hides the panel. There
is no persisted state yet. See `proposal.md` for motivation and `specs/app-search` for the contract.

## Goals / Non-Goals

**Goals:**
- Predictable ordering: usage reorders similar matches, never buries an obviously better one.
- Cheap: ranking stays well under 1 ms for ~1,000 apps; no I/O on the search path.

**Non-Goals:**
- Machine learning, per-query adaptation, or tracking launches outside keyflow.

## Decisions

### Frecency model (zoxide-style)

Per app path: `{ count: f64, last_used: unix seconds }`. On a successful launch: `count += 1`,
`last_used = now`. When the sum of all counts exceeds 1,000, every count is multiplied by 0.9 and
entries below 0.5 are dropped — this bounds the data and makes old habits fade. Frecency at query time:

```
frecency = count × recency(now − last_used)
recency: < 1 h → 4, < 1 day → 2, < 1 week → 1, < 1 month → 0.5, else 0.25
```

On load (and on index refresh) entries whose bundle no longer exists or whose `last_used` is older than
90 days are discarded.

*Alternatives:* Firefox-style frecency over a per-visit history — more data and work per query for no
visible difference at launcher scale; plain launch counts — never forget old habits (fails the
"recent beats old" scenario).

### Combining with match score: bounded multiplicative boost

`final = match_score × (1 + 0.5 × f / (f + 10))`, where `f` is frecency (0 when no history). The factor
is ≤ 1.5. nucleo awards large bonuses for prefix/word-start/consecutive matches, so a scattered match
typically scores well under two-thirds of a prefix match of the same length — a ×1.5 cap reorders
near-equal matches (Notes vs. Notion on "no") but keeps "Terminal" above a heavily used
"Alternative Remote" on "term". The constants live in `rank.rs` and are pinned by unit tests for both
spec scenarios; if a real case violates the spec, the cap is lowered, not the test.

*Alternative:* additive bonus — its effect depends on query length (short queries have small scores),
so short queries would be dominated by usage.

### Empty query

Apps with `f > 0` sorted by `f` desc (ties → A–Z), then the rest A–Z; cap 50 as before.

### Storage

`usage.json` in `app_data_dir()`: `{ "version": 1, "apps": { "<path>": { "count", "lastUsed" } } }`.
Loaded once at startup into `Usage` managed state (`RwLock<HashMap<String, Entry>>`). `record` updates
memory and writes the file atomically (temp file + rename) on a background thread; a launch is a rare
event, so writing every time is fine. Unreadable or corrupt file → start empty and log; never fatal.
`search` takes a read lock and computes frecency with one `now` per query.

*Implementation note:* `Usage` wraps its state in an `Arc` so the background writer can own a handle;
each write thread takes a write mutex and serializes the *current* state, so overlapping writes can't
leave an older snapshot on disk. If the app data dir can't be resolved, usage works in memory only
(logged).

Recording happens in `commands::launch` only after `apps::launch` returns `Ok` (failed launches are not
counted, per spec).

### Tests

Per the minimal-tests policy, only `rank.rs`/`usage.rs` pure logic gets tests: the two new
fuzzy-ordering scenarios, empty-query ordering, recent-beats-old, and the decay/drop rule. `rank`
gains a `now`/frecency-lookup parameter so tests don't depend on the clock.

## Risks / Trade-offs

- [The ×1.5 cap is tuned by intuition] → pinned by tests for the spec scenarios; easy to adjust in one
  constant.
- [Path as key: an app moved to another folder loses its history] → acceptable; it rebuilds quickly.
- [Concurrent writes from two keyflow instances] → impossible: single-instance plugin.
