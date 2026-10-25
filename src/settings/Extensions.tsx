import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { useIcon } from "../lib/useIcon";
import { useShortcutRecorder } from "./useShortcutRecorder";
import settingsStyles from "./Settings.module.css";
import styles from "./Extensions.module.css";

interface Props {
  /** Changes every time the window is shown. */
  shown: number;
  /** Select this command (clearing the filter and unfolding its plugin); `n` changes per request. */
  reveal: { id: string; n: number } | null;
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

export function Extensions({ shown, reveal }: Props) {
  const [extensions, setExtensions] = useState<ipc.Extension[]>([]);
  const [filter, setFilter] = useState("");
  // Plugin ids whose commands are folded away; plugins start unfolded.
  const [folded, setFoldedIds] = useState<Set<string>>(new Set());
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  // Cmd is held: show the ⌘L hint in the filter field.
  const [cmdHeld, setCmdHeld] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const tableRef = useRef<HTMLDivElement>(null);
  // The command whose shortcut is being recorded.
  const [recordingFor, setRecordingFor] = useState<string | null>(null);
  const recorder = useShortcutRecorder((spec) => {
    if (recordingFor) setShortcut(recordingFor, spec);
  });
  const recordingId = recorder.recording ? recordingFor : null;

  function load() {
    ipc
      .extensions()
      .then(setExtensions)
      .catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    load();
    tableRef.current?.focus();
    const unlisten = ipc.onIndexUpdated(load);
    return () => void unlisten.then((u) => u());
  }, [shown]);

  // A new reveal request adjusts state during render (React's pattern for reacting to a prop
  // change); focusing the table is the DOM part, done in an effect.
  const [revealed, setRevealed] = useState(0);
  if (reveal && reveal.n !== revealed) {
    setRevealed(reveal.n);
    const plugin = reveal.id.split(":")[0] ?? "";
    setFilter("");
    setFoldedIds((set) => {
      const next = new Set(set);
      next.delete(plugin);
      return next;
    });
    setSelectedId(reveal.id);
  }
  useEffect(() => {
    if (revealed) tableRef.current?.focus();
  }, [revealed]);

  // Window-level, so a Cmd released while focus is elsewhere (sidebar, another app) still clears it.
  useEffect(() => {
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Meta") setCmdHeld(e.type === "keydown");
    };
    const release = () => setCmdHeld(false);
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    window.addEventListener("blur", release);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
      window.removeEventListener("blur", release);
    };
  }, []);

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

  /** Sets (`spec`) or removes (`null`) the global shortcut of command `id`. */
  function setShortcut(id: string, spec: string | null) {
    setError(null);
    ipc
      .setCommandShortcut(id, spec)
      .then((shortcut) =>
        setExtensions((list) =>
          list.map((ext) => ({
            ...ext,
            commands: ext.commands.map((c) => (c.id === id ? { ...c, shortcut } : c)),
          })),
        ),
      )
      .catch((e: unknown) => {
        setError(String(e));
        load();
      });
  }

  function recordShortcut(id: string) {
    setSelectedId(id);
    setError(null);
    setRecordingFor(id);
    tableRef.current?.focus();
    recorder.start();
  }

  function clearShortcut(id: string) {
    setSelectedId(id);
    setShortcut(id, null);
  }

  /** Selection and toggling keys of the table. */
  function navigate(e: KeyboardEvent): boolean {
    if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelectedId(rows[moveSelection(selectedIndex, 1, rows.length)]?.id ?? null);
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelectedId(rows[moveSelection(selectedIndex, -1, rows.length)]?.id ?? null);
    } else if (e.key === "Enter" && current) {
      toggle(current.ext, current.kind === "command" ? current.command : undefined);
    } else {
      return false;
    }
    return true;
  }

  function onFilterKeyDown(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      // ↑↓ leave the field for the table (⌘L comes back), keeping the selected row.
      tableRef.current?.focus();
    } else if (e.key === "Enter" && current) {
      toggle(current.ext, current.kind === "command" ? current.command : undefined);
    } else if (e.key === "Escape") {
      // First Esc clears the filter, the next one goes back to the table.
      if (filter) setFilter("");
      else tableRef.current?.focus();
    } else {
      return;
    }
    e.preventDefault();
  }

  function onTableKeyDown(e: KeyboardEvent) {
    if (navigate(e)) {
      e.preventDefault();
      return;
    }
    const plain = !e.metaKey && !e.ctrlKey && !e.altKey;
    if (e.metaKey && e.code === "KeyR" && current?.kind === "command") {
      recordShortcut(current.id);
    } else if (e.metaKey && e.key === "Backspace" && current?.kind === "command") {
      if (current.command.shortcut) clearShortcut(current.id);
    } else if (e.key === " " && current) {
      toggle(current.ext, current.kind === "command" ? current.command : undefined);
    } else if (e.key === "ArrowRight" && current?.kind === "plugin") {
      if (!current.expanded) setFolded(current.ext, false);
      else setSelectedId(rows[selectedIndex + 1]?.id ?? current.id);
    } else if (e.key === "ArrowLeft" && current) {
      if (current.kind === "command") setSelectedId(pluginRowId(current.ext));
      // While filtering, matches always show, so there's nothing to fold.
      else if (current.expanded && !needle) setFolded(current.ext, true);
    } else if (e.key === "Escape" && filter) {
      setFilter("");
    } else if (plain && e.key.length === 1) {
      // Type to filter: the key lands in the field once it has focus.
      inputRef.current?.focus();
      return;
    } else {
      return;
    }
    e.preventDefault();
  }

  function onSectionKeyDown(e: KeyboardEvent) {
    if (e.metaKey && e.code === "KeyL") {
      inputRef.current?.focus();
      inputRef.current?.select();
      e.preventDefault();
    }
  }

  return (
    <section className={`${settingsStyles.section} ${styles.section}`} onKeyDown={onSectionKeyDown}>
      <h1 className={settingsStyles.title}>Extensions</h1>
      <p className={settingsStyles.hint}>
        Disabled extensions and commands don&apos;t appear in search results.
      </p>
      <div className={styles.filterField}>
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
          aria-keyshortcuts="Meta+L"
          onChange={(e) => {
            setFilter(e.target.value);
            // New matches: start from the top.
            setSelectedId(null);
          }}
          onKeyDown={onFilterKeyDown}
        />
        {cmdHeld && <kbd className={styles.filterHint}>⌘L</kbd>}
      </div>
      {/* Always rendered, one line high, so messages coming and going don't shift the table. */}
      <p
        className={`${styles.status} ${error && !recorder.recording ? settingsStyles.error : settingsStyles.hint}`}
        role="status"
      >
        {recorder.recording ? (recorder.hint ?? "Press the new shortcut. Esc cancels.") : error}
      </p>
      <div
        ref={tableRef}
        className={styles.scroller}
        tabIndex={0}
        aria-activedescendant={current ? domId(current.id) : undefined}
        onKeyDown={onTableKeyDown}
      >
        <table id="settings-extensions" className={styles.table} role="treegrid">
          <thead>
            <tr>
              <th className={styles.nameColumn}>Name</th>
              <th className={styles.typeColumn}>Type</th>
              <th className={styles.shortcutColumn}>Shortcut</th>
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
                recording={row.id === recordingId}
                pending={row.id === recordingId ? recorder.pending : ""}
                onSelect={setSelectedId}
                onToggle={toggle}
                onFold={setFolded}
                onRecord={recordShortcut}
                onClearShortcut={clearShortcut}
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
          <kbd className={settingsStyles.kbd}>space</kbd> Enable / disable
        </span>
        <span>
          <kbd className={settingsStyles.kbd}>⌘R</kbd> Record shortcut
        </span>
        <span>
          <kbd className={settingsStyles.kbd}>⌘⌫</kbd> Remove shortcut
        </span>
        <span>
          <kbd className={settingsStyles.kbd}>⌘L</kbd> Filter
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
  /** This command's shortcut is being recorded; `pending` is what's held so far. */
  recording: boolean;
  pending: string;
  onRecord: (id: string) => void;
  onClearShortcut: (id: string) => void;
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
  recording,
  pending,
  onRecord,
  onClearShortcut,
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
              // Don't take focus: keys stay with the table (Space must not also press the button).
              onMouseDown={(e) => e.preventDefault()}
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
      <td role="gridcell" className={styles.shortcutCell}>
        {command &&
          (recording ? (
            <span className={`${styles.shortcutButton} ${styles.recording}`}>
              {pending || "Type shortcut…"}
            </span>
          ) : command.shortcut ? (
            <span className={styles.shortcutValue}>
              <button
                type="button"
                tabIndex={-1}
                className={styles.shortcutButton}
                title="Record another shortcut (⌘R)"
                onMouseDown={(e) => e.preventDefault()}
                onClick={(e) => {
                  e.stopPropagation();
                  onRecord(id);
                }}
              >
                {command.shortcut}
              </button>
              <button
                type="button"
                tabIndex={-1}
                className={styles.clear}
                aria-label={`Remove the shortcut of ${title}`}
                title="Remove shortcut (⌘⌫)"
                onMouseDown={(e) => e.preventDefault()}
                onClick={(e) => {
                  e.stopPropagation();
                  onClearShortcut(id);
                }}
              >
                ×
              </button>
            </span>
          ) : (
            <button
              type="button"
              tabIndex={-1}
              className={`${styles.shortcutButton} ${styles.placeholder}`}
              title="Record a shortcut (⌘R)"
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => {
                e.stopPropagation();
                onRecord(id);
              }}
            >
              Record
            </button>
          ))}
      </td>
      <td role="gridcell" className={styles.enabled}>
        <input
          type="checkbox"
          tabIndex={-1}
          checked={enabled}
          readOnly
          aria-label={plugin ? `Enable ${title}` : `Show ${title} in results`}
          // Don't take focus: Space on a focused checkbox would toggle it a second time.
          onMouseDown={(e) => e.preventDefault()}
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
