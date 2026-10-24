import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { useIcon } from "../lib/useIcon";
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
 * Plugins with their visible commands. Without a filter, a plugin's commands show unless it is
 * folded. With one, every plugin with a match is shown expanded, with the matching commands (all
 * of them when the plugin's own name matches).
 */
function visibleRows(extensions: ipc.Extension[], needle: string, folded: Set<string>): Row[] {
  const rows: Row[] = [];
  for (const ext of extensions) {
    let commands = ext.commands;
    let open = !folded.has(ext.id);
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
  // Plugin ids whose commands are folded away; plugins start unfolded.
  const [folded, setFoldedIds] = useState<Set<string>>(new Set());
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
  const rows = visibleRows(extensions, needle, folded);
  const selectedIndex = Math.max(
    rows.findIndex((r) => r.id === selectedId),
    0,
  );
  const current = rows[selectedIndex];

  function setFolded(ext: ipc.Extension, fold: boolean) {
    setFoldedIds((set) => {
      const next = new Set(set);
      if (fold) next.add(ext.id);
      else next.delete(ext.id);
      return next;
    });
  }

  function update(id: string, change: (ext: ipc.Extension) => ipc.Extension) {
    setExtensions((list) => list.map((ext) => (ext.id === id ? change(ext) : ext)));
  }

  /** Flips the Enabled checkbox of the plugin `of`, or of its `command`. */
  function toggle(of: ipc.Extension, command?: ipc.ExtensionCommand) {
    let saved: Promise<void>;
    if (!command) {
      const enabled = !of.enabled;
      update(of.id, (ext) => ({ ...ext, enabled }));
      saved = ipc.setPluginEnabled(of.id, enabled);
    } else {
      const hidden = !command.hidden;
      update(of.id, (ext) => ({
        ...ext,
        commands: ext.commands.map((c) => (c.id === command.id ? { ...c, hidden } : c)),
      }));
      saved = ipc.setCommandHidden(command.id, hidden);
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
      toggle(current.ext, current.kind === "command" ? current.command : undefined);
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
            {/* Rows get only stable values (state objects, setters), so the compiler can skip
                re-rendering the ~hundreds of rows that didn't change on fold/select/toggle. */}
            {rows.map((row) => (
              <ExtensionRow
                key={row.id}
                id={row.id}
                ext={row.ext}
                command={row.kind === "command" ? row.command : undefined}
                expanded={row.kind === "plugin" && row.expanded}
                selected={row === current}
                foldable={!needle}
                onSelect={setSelectedId}
                onToggle={toggle}
                onFold={setFolded}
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
  id: string;
  ext: ipc.Extension;
  /** Set for a command row; a plugin row otherwise. */
  command: ipc.ExtensionCommand | undefined;
  /** Plugin rows: unfolded. */
  expanded: boolean;
  selected: boolean;
  /** Plugins can be folded (not while filtering: matches always show). */
  foldable: boolean;
  onSelect: (id: string) => void;
  onToggle: (ext: ipc.Extension, command?: ipc.ExtensionCommand) => void;
  onFold: (ext: ipc.Extension, fold: boolean) => void;
}

function ExtensionRow({
  id,
  ext,
  command,
  expanded,
  selected,
  foldable,
  onSelect,
  onToggle,
  onFold,
}: RowProps) {
  const ref = useRef<HTMLTableRowElement>(null);
  const icon = useIcon(command?.icon);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  const plugin = command === undefined;
  const enabled = plugin ? ext.enabled : !command.hidden;
  const title = plugin ? ext.title : command.title;
  // A command of a disabled plugin keeps its own checkbox but is out of results anyway.
  const dimmed = !enabled || !ext.enabled;
  const classes = [styles.row, plugin ? styles.pluginRow : styles.commandRow];
  if (selected) classes.push(styles.selected);

  return (
    <tr
      ref={ref}
      id={domId(id)}
      role="row"
      aria-level={plugin ? 1 : 2}
      aria-expanded={plugin ? expanded : undefined}
      aria-selected={selected}
      className={classes.join(" ")}
      // Keep focus in the filter field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => onSelect(id)}
      onDoubleClick={plugin && foldable ? () => onFold(ext, expanded) : undefined}
    >
      <td role="gridcell">
        <div className={styles.nameCell}>
          {plugin ? (
            <button
              type="button"
              tabIndex={-1}
              className={expanded ? `${styles.chevron} ${styles.open}` : styles.chevron}
              aria-label={expanded ? `Fold ${title}` : `Unfold ${title}`}
              disabled={!foldable}
              onClick={(e) => {
                e.stopPropagation();
                onSelect(id);
                onFold(ext, expanded);
              }}
            >
              ›
            </button>
          ) : icon ? (
            <img className={styles.icon} src={icon} alt="" draggable={false} decoding="async" />
          ) : (
            <span className={styles.icon} />
          )}
          <span className={dimmed ? `${styles.name} ${styles.dimmed}` : styles.name}>{title}</span>
          {plugin && <span className={styles.count}>{ext.commands.length}</span>}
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
            onSelect(id);
            onToggle(ext, command);
          }}
        />
      </td>
    </tr>
  );
}
