import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import styles from "./Settings.module.css";

interface Props {
  /** Changes every time the window is shown. */
  shown: number;
}

/** One line of the list: a plugin, or one of its commands. */
type Row =
  | { kind: "plugin"; id: string; ext: ipc.Extension }
  | { kind: "command"; id: string; ext: ipc.Extension; command: ipc.ExtensionCommand };

const rowId = (id: string) => `ext-${id}`;

/** Plugins with the commands matching `needle`; a plugin whose title matches keeps all of them. */
function visibleRows(extensions: ipc.Extension[], needle: string): Row[] {
  const rows: Row[] = [];
  for (const ext of extensions) {
    const all = !needle || ext.title.toLowerCase().includes(needle);
    const commands = all
      ? ext.commands
      : ext.commands.filter((c) => c.title.toLowerCase().includes(needle));
    if (!all && commands.length === 0) continue;
    rows.push({ kind: "plugin", id: `plugin:${ext.id}`, ext });
    for (const command of commands) rows.push({ kind: "command", id: command.id, ext, command });
  }
  return rows;
}

export function Extensions({ shown }: Props) {
  const [extensions, setExtensions] = useState<ipc.Extension[]>([]);
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState(0);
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

  const rows = visibleRows(extensions, filter.trim().toLowerCase());
  const current = rows[Math.min(selected, rows.length - 1)];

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
    if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelected(moveSelection(selected, 1, rows.length));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelected(moveSelection(selected, -1, rows.length));
    } else if (e.key === "Enter" && current) {
      toggle(current);
    } else if (e.key === "Escape" && filter) {
      setFilter("");
      setSelected(0);
    } else {
      return;
    }
    e.preventDefault();
  }

  return (
    <section className={`${styles.section} ${styles.listSection}`}>
      <h1 className={styles.title}>Extensions</h1>
      <p className={styles.hint}>
        Unchecked extensions and commands don&apos;t appear in search results.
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
        aria-activedescendant={current ? rowId(current.id) : undefined}
        onChange={(e) => {
          setFilter(e.target.value);
          setSelected(0);
        }}
        onKeyDown={onKeyDown}
      />
      {error && <p className={styles.error}>{error}</p>}
      <ul id="settings-extensions" className={styles.list} role="listbox" aria-label="Extensions">
        {rows.map((row, i) => (
          <ExtensionRow
            key={row.id}
            row={row}
            selected={row === current}
            onToggle={() => {
              setSelected(i);
              toggle(row);
            }}
          />
        ))}
        {rows.length === 0 && extensions.length > 0 && (
          <li className={styles.empty}>No commands</li>
        )}
      </ul>
      <footer className={styles.footer}>
        <span>
          <kbd className={styles.kbd}>↑↓</kbd> Select
        </span>
        <span>
          <kbd className={styles.kbd}>↵</kbd> Enable / disable
        </span>
      </footer>
    </section>
  );
}

interface RowProps {
  row: Row;
  selected: boolean;
  onToggle: () => void;
}

function ExtensionRow({ row, selected, onToggle }: RowProps) {
  const ref = useRef<HTMLLIElement>(null);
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
  const checked = plugin ? row.ext.enabled : !row.command.hidden;
  const title = plugin ? row.ext.title : row.command.title;
  const dimmed = !checked || !row.ext.enabled;
  const classes = [styles.app, plugin ? styles.plugin : styles.command];
  if (selected) classes.push(styles.selected);

  return (
    <li
      ref={ref}
      id={rowId(row.id)}
      role="option"
      aria-selected={selected}
      aria-checked={checked}
      className={classes.join(" ")}
      // Keep focus in the filter field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={onToggle}
    >
      <input
        className={styles.checkbox}
        type="checkbox"
        checked={checked}
        tabIndex={-1}
        readOnly
        aria-label={plugin ? `Enable ${title}` : `Show ${title} in results`}
      />
      {/* Plugins have no icons of their own yet. */}
      {icon ? (
        <img className={styles.icon} src={icon} alt="" draggable={false} />
      ) : (
        !plugin && <span className={styles.icon} />
      )}
      <span className={dimmed ? `${styles.name} ${styles.dimmed}` : styles.name}>{title}</span>
      {plugin && <span className={styles.count}>{row.ext.commands.length} commands</span>}
    </li>
  );
}
