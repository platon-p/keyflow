import { Fragment, useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Action } from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { formatShortcut, matchesShortcut } from "../lib/shortcut";
import styles from "./ActionPanel.module.css";

interface Props {
  /** What the actions apply to (a command, a clipboard item). */
  title: string;
  /** The first one is the default (↵). */
  actions: Action[];
  onRun: (action: Action) => void;
  onClose: () => void;
  /** The row's ⌘1…9 number: shown next to the default action, and ⌘<number> runs it here too. */
  number?: number;
}

const actionId = (id: string) => `action-${id}`;

/** The ⌘K popup: the selected item's actions, filterable, with their shortcuts. */
export function ActionPanel({ title, actions: all, onRun, onClose, number }: Props) {
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
    // Open showing the first actions; with many, the last ones may need scrolling.
    listRef.current?.scrollTo({ top: 0 });
  }, []);

  const needle = filter.trim().toLowerCase();
  const actions = needle ? all.filter((a) => a.title.toLowerCase().includes(needle)) : all;
  const current = actions[Math.min(selected, actions.length - 1)];

  function onKeyDown(e: KeyboardEvent) {
    const shortcut = all.find(
      (a) => a.shortcut && a.shortcut !== "Enter" && matchesShortcut(e.nativeEvent, a.shortcut),
    );
    const byNumber = number !== undefined && e.metaKey && e.code === `Digit${number}`;
    if (byNumber) {
      if (all[0]) onRun(all[0]);
    } else if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelected(moveSelection(selected, 1, actions.length));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelected(moveSelection(selected, -1, actions.length));
    } else if (e.key === "Enter") {
      if (current) onRun(current);
    } else if (e.key === "Escape" || (e.metaKey && e.code === "KeyK")) {
      onClose();
    } else if (shortcut) {
      onRun(shortcut);
    } else if (e.metaKey && ["KeyW", "KeyQ", "Comma"].includes(e.code)) {
      // Window-level shortcuts (hide the panel, Settings) keep working: let the panel handle them.
      return;
    } else {
      // Typing goes to the filter; nothing else reaches the panel's own shortcuts.
      e.stopPropagation();
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  return (
    <div
      className={styles.panel}
      role="dialog"
      aria-label={`Actions for ${title}`}
      onKeyDown={onKeyDown}
    >
      <div className={styles.title}>{title}</div>
      <ul id="actions" ref={listRef} className={styles.list} role="listbox">
        {actions.map((action, i) => (
          <Fragment key={action.id}>
            {i > 0 && (actions[i - 1]?.group ?? 0) !== (action.group ?? 0) && (
              <li className={styles.divider} role="separator" />
            )}
            <li
              id={actionId(action.id)}
              role="option"
              aria-selected={action === current}
              className={action === current ? `${styles.action} ${styles.selected}` : styles.action}
              // Keep focus in the filter field.
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => onRun(action)}
            >
              <span className={styles.name}>{action.title}</span>
              {number !== undefined && action === all[0] && (
                <kbd className={styles.kbd}>⌘{number}</kbd>
              )}
              {action.shortcut && (
                <kbd className={styles.kbd}>{formatShortcut(action.shortcut)}</kbd>
              )}
            </li>
          </Fragment>
        ))}
        {actions.length === 0 && <li className={styles.empty}>No actions</li>}
      </ul>
      <input
        ref={inputRef}
        className={styles.filter}
        placeholder="Search actions…"
        value={filter}
        role="combobox"
        aria-expanded
        aria-controls="actions"
        aria-activedescendant={current ? actionId(current.id) : undefined}
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => {
          setFilter(e.target.value);
          setSelected(0);
        }}
      />
    </div>
  );
}
