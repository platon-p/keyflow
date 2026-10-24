import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import settingsStyles from "./Settings.module.css";
import styles from "./Extensions.module.css";

interface Props {
  /** Changes every time the window is shown. */
  shown: number;
}

/** One table row: a plugin, or one of its commands (a child row of the plugin). */
type Row =
  | { kind: "plugin"; id: string; ext: ipc.Extension; expanded: boolean }
  | { kind: "command"; id: string; ext: ipc.Extension; command: ipc.ExtensionCommand };

const pluginRowId = (ext: ipc.Extension) => `plugin:${ext.id}`;
const domId = (id: string) => `ext-${id}`;

/**
 * Plugins with their visible commands. Without a filter, a plugin's commands show only when it is
 * expanded. With one, every plugin with a match is shown expanded, with the matching commands (all
 * of them when the plugin's own name matches).
 */
function visibleRows(extensions: ipc.Extension[], needle: string, expanded: Set<string>): Row[] {
  const rows: Row[] = [];
  for (const ext of extensions) {
    let commands = ext.commands;
    let open = expanded.has(ext.id);
    if (needle) {
      if (!ext.title.toLowerCase().includes(needle)) {
        commands = commands.filter((c) => c.title.toLowerCase().includes(needle));
        if (commands.length === 0) continue;
      }
      open = true;
    }
    rows.push({ kind: "plugin", id: pluginRowId(ext), ext, expanded: open });
    if (!open) continue;
    for (const command of commands) rows.push({ kind: "command", id: command.id, ext, command });
  }
  return rows;
}

export function Extensions({ shown }: Props) {
  const [extensions, setExtensions] = useState<ipc.Extension[]>([]);
  const [filter, setFilter] = useState("");
  // Plugin ids whose commands are unfolded; plugins start folded.
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  function load() {
    ipc
      .extensions()
      .then(setExtensions)
      .catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    load();
    inputRef.current?.focus();
    const unlisten = ipc.onIndexUpdated(load);
    return () => void unlisten.then((u) => u());
  }, [shown]);

  const needle = filter.trim().toLowerCase();
  const rows = visibleRows(extensions, needle, expanded);
  const selectedIndex = Math.max(
    rows.findIndex((r) => r.id === selectedId),
    0,
  );
  const current = rows[selectedIndex];

  function setFolded(ext: ipc.Extension, folded: boolean) {
    setExpanded((set) => {
      const next = new Set(set);
      if (folded) next.delete(ext.id);
      else next.add(ext.id);
      return next;
    });
  }

  function update(id: string, change: (ext: ipc.Extension) => ipc.Extension) {
    setExtensions((list) => list.map((ext) => (ext.id === id ? change(ext) : ext)));
  }

  function toggle(row: Row) {
    let saved: Promise<void>;
    if (row.kind === "plugin") {
      const enabled = !row.ext.enabled;
      update(row.ext.id, (ext) => ({ ...ext, enabled }));
      saved = ipc.setPluginEnabled(row.ext.id, enabled);
    } else {
      const hidden = !row.command.hidden;
      update(row.ext.id, (ext) => ({
        ...ext,
        commands: ext.commands.map((c) => (c.id === row.command.id ? { ...c, hidden } : c)),
      }));
      saved = ipc.setCommandHidden(row.command.id, hidden);
    }
    saved.catch((e: unknown) => {
      setError(String(e));
      load();
    });
  }

  function onKeyDown(e: KeyboardEvent) {
    // ←/→ fold only while the filter is empty; otherwise they move the caret in the field.
    const folding = !needle && current !== undefined;
    if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelectedId(rows[moveSelection(selectedIndex, 1, rows.length)]?.id ?? null);
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelectedId(rows[moveSelection(selectedIndex, -1, rows.length)]?.id ?? null);
    } else if (folding && e.key === "ArrowRight") {
      if (current.kind === "plugin" && !current.expanded) setFolded(current.ext, false);
      else if (current.kind === "plugin") setSelectedId(rows[selectedIndex + 1]?.id ?? current.id);
    } else if (folding && e.key === "ArrowLeft") {
      if (current.kind === "command") setSelectedId(pluginRowId(current.ext));
      else if (current.expanded) setFolded(current.ext, true);
    } else if (e.key === "Enter" && current) {
      toggle(current);
    } else if (e.key === "Escape" && filter) {
      setFilter("");
    } else {
      return;
    }
    e.preventDefault();
  }

  return (
    <section className={`${settingsStyles.section} ${styles.section}`}>
      <h1 className={settingsStyles.title}>Extensions</h1>
      <p className={settingsStyles.hint}>
        Disabled extensions and commands don&apos;t appear in search results.
      </p>
      <input
        ref={inputRef}
        className={styles.filter}
        type="search"
        placeholder="Filter commands"
        value={filter}
        role="combobox"
        aria-expanded
        aria-controls="settings-extensions"
        aria-activedescendant={current ? domId(current.id) : undefined}
        onChange={(e) => setFilter(e.target.value)}
        onKeyDown={onKeyDown}
      />
      {error && <p className={settingsStyles.error}>{error}</p>}
      <div className={styles.scroller}>
        <table id="settings-extensions" className={styles.table} role="treegrid">
          <thead>
            <tr>
              <th className={styles.nameColumn}>Name</th>
              <th className={styles.typeColumn}>Type</th>
              <th className={styles.enabledColumn}>Enabled</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <ExtensionRow
                key={row.id}
                row={row}
                selected={row === current}
                foldable={!needle}
                onSelect={() => setSelectedId(row.id)}
                onToggle={() => {
                  setSelectedId(row.id);
                  toggle(row);
                }}
                onFold={() => {
                  if (row.kind === "plugin") setFolded(row.ext, row.expanded);
                }}
              />
            ))}
          </tbody>
        </table>
        {rows.length === 0 && extensions.length > 0 && <p className={styles.empty}>No commands</p>}
      </div>
      <footer className={settingsStyles.footer}>
        <span>
          <kbd className={settingsStyles.kbd}>↑↓</kbd> Select
        </span>
        <span>
          <kbd className={settingsStyles.kbd}>←→</kbd> Fold
        </span>
        <span>
          <kbd className={settingsStyles.kbd}>↵</kbd> Enable / disable
        </span>
      </footer>
    </section>
  );
}

interface RowProps {
  row: Row;
  selected: boolean;
  /** Plugins can be folded (not while filtering: matches always show). */
  foldable: boolean;
  onSelect: () => void;
  onToggle: () => void;
  onFold: () => void;
}

function ExtensionRow({ row, selected, foldable, onSelect, onToggle, onFold }: RowProps) {
  const ref = useRef<HTMLTableRowElement>(null);
  const [icon, setIcon] = useState<string | null>(null);
  const iconPath = row.kind === "command" ? row.command.icon : undefined;

  useEffect(() => {
    if (!iconPath) return;
    let cancelled = false;
    ipc
      .appIcon(iconPath)
      .then((url) => {
        if (!cancelled) setIcon(url);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [iconPath]);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const plugin = row.kind === "plugin";
  const enabled = plugin ? row.ext.enabled : !row.command.hidden;
  const title = plugin ? row.ext.title : row.command.title;
  // A command of a disabled plugin keeps its own checkbox but is out of results anyway.
  const dimmed = !enabled || !row.ext.enabled;
  const classes = [styles.row, plugin ? styles.pluginRow : styles.commandRow];
  if (selected) classes.push(styles.selected);

  return (
    <tr
      ref={ref}
      id={domId(row.id)}
      role="row"
      aria-level={plugin ? 1 : 2}
      aria-expanded={plugin ? row.expanded : undefined}
      aria-selected={selected}
      className={classes.join(" ")}
      // Keep focus in the filter field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={onSelect}
      onDoubleClick={plugin && foldable ? onFold : undefined}
    >
      <td role="gridcell">
        <div className={styles.nameCell}>
          {plugin ? (
            <button
              type="button"
              tabIndex={-1}
              className={row.expanded ? `${styles.chevron} ${styles.open}` : styles.chevron}
              aria-label={row.expanded ? `Fold ${title}` : `Unfold ${title}`}
              disabled={!foldable}
              onClick={(e) => {
                e.stopPropagation();
                onSelect();
                onFold();
              }}
            >
              ›
            </button>
          ) : icon ? (
            <img className={styles.icon} src={icon} alt="" draggable={false} />
          ) : (
            <span className={styles.icon} />
          )}
          <span className={dimmed ? `${styles.name} ${styles.dimmed}` : styles.name}>{title}</span>
          {plugin && <span className={styles.count}>{row.ext.commands.length}</span>}
        </div>
      </td>
      <td role="gridcell" className={styles.type}>
        {plugin ? "Plugin" : "Command"}
      </td>
      <td role="gridcell" className={styles.enabled}>
        <input
          type="checkbox"
          tabIndex={-1}
          checked={enabled}
          readOnly
          aria-label={plugin ? `Enable ${title}` : `Show ${title} in results`}
          onClick={(e) => {
            e.stopPropagation();
            onToggle();
          }}
        />
      </td>
    </tr>
  );
}
