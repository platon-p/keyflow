# Frequently used apps rank higher

Status: implemented — `change/usage-ranking` (manual check pending; depends on scaffold-launcher)

## Requirements

- «Часто используемые айтемы должны быть выше в выдаче.»

## Behavior

- Every successful launch from keyflow counts (failed launches don't; launches outside keyflow aren't
  tracked). Stored locally only.
- Non-empty query: match score × `(1 + 0.5 · f / (f + 10))` (≤ ×1.5), so usage reorders similar
  matches ("no": Notion above Notes after one recent launch) but never lifts a scattered match over a
  prefix match ("term": Terminal stays above a heavily used "Alternative Remote").
- Empty query: apps with history first (most frecent first, ties A–Z), then the rest A–Z.
- Old habits fade; entries for missing apps or unused for 90 days are dropped.

## Implementation

- `apps/usage.rs`: per path `{count, last_used}`; record: `count += 1`; when the sum of counts > 1000
  all ×0.9, entries < 0.5 dropped. Frecency = count × recency (<1 h ×4, <1 day ×2, <1 week ×1,
  <1 month ×0.5, older ×0.25). Pruned at startup and on index refresh.
- `usage.json` (`version: 1`) in the app data dir, atomic background writes; corrupt → empty; no data
  dir → memory only.
- `rank()` takes a frecency lookup; `search` reads usage with one `now` per query; `launch` records
  after success. Unit tests cover decay/drop, recent-beats-old, pruning and the ranking scenarios.

## Decisions

- zoxide-style aging over per-visit history (Firefox): less data, same visible result.
- Bounded multiplicative boost over an additive one: additive would dominate short queries.

## Open

- Manual: `usage.json` appears after a launch and survives restart; Terminal rises after a few launches;
  a failed launch doesn't change the file.
- Not planned: per-query learning, history reset UI, favorites.
