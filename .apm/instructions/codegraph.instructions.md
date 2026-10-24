---
description: How to explore code with CodeGraph
applyTo: "**"
---
# Code navigation (CodeGraph)

A local code graph is available via the `codegraph` MCP server (`codegraph_explore` tool).

- Use `codegraph_explore` first for "how does X work", "where is X used", call flows and blast radius,
  instead of chains of grep + read. It returns verbatim source with line numbers.
- Subagents / no MCP: use the CLI — `codegraph explore "<query>"`, `codegraph callers <sym>`,
  `codegraph impact <sym>`.
- Before changing a widely used symbol, check `codegraph impact <symbol>`.
- To pick tests for a diff: `git diff --name-only main | codegraph affected --stdin --quiet`.
- The index lives in `.codegraph/` (gitignored, per worktree) and auto-syncs while the MCP server runs.
  If results look stale: `codegraph sync`.
