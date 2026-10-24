# Proposal

## Why

Search results are ordered by match quality only, so the app you open ten times a day sits behind
rarely used apps with similar names, and the empty-query list is plain alphabetical. A launcher should
learn: apps you use often and recently should come first, so one or two keystrokes (or Cmd+1) are
enough.

Depends on `scaffold-launcher` (branched from `change/scaffold-launcher`), whose `app-search`
requirements this change modifies; that change must be archived first.

## What Changes

- keyflow records each successful app launch made through it (app path, a decaying use count, last-use
  time) in a local file. Nothing leaves the machine.
- Non-empty query: results are ordered by match quality boosted by the app's frecency
  (frequency × recency). The boost is bounded, so a frequently used app moves above similar matches
  but not above a clearly better match.
- Empty query: apps with usage history come first, most frecent first, followed by the rest
  alphabetically.
- Old usage fades: counts decay over time and entries for apps that no longer exist or haven't been used
  in 90 days are dropped.

### Out of scope

- Counting launches made outside keyflow (Dock, Finder, Spotlight).
- Per-query learning ("typing `t` should mean Terminal") — only per-app frecency.
- UI to view, reset or exclude usage history; pinning/favorites.
- Syncing usage between machines.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `app-search`: result ordering for non-empty queries (frecency boost) and for the empty query
  (frecent apps first); new requirement for recording usage locally.

## Impact

- Rust: new `apps/usage.rs` (record, decay, persistence to `usage.json` in the app data dir),
  `apps/rank.rs` takes usage into account, `launch` command records a use on success.
- UI: none (ordering comes from Rust).
- No new dependencies.
