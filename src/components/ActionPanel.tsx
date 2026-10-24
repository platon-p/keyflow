import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Action, Command } from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { formatShortcut, matchesShortcut } from "../lib/shortcut";
import styles from "./ActionPanel.module.css";

interface Props {
  command: Command;
  onRun: (action: Action) => void;
  onClose: () => void;
}

const actionId = (id: string) => `action-${id}`;

/** The ⌘K popup: the selected command's actions, filterable, with their shortcuts. */
export function ActionPanel({ command, onRun, onClose }: Props) {
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const needle = filter.trim().toLowerCase();
  const actions = needle
    ? command.actions.filter((a) => a.title.toLowerCase().includes(needle))
    : command.actions;
  const current = actions[Math.min(selected, actions.length - 1)];

  function onKeyDown(e: KeyboardEvent) {
    const shortcut = command.actions.find(
      (a) => a.shortcut && a.shortcut !== "Enter" && matchesShortcut(e.nativeEvent, a.shortcut),
    );
    if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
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
      aria-label={`Actions for ${command.title}`}
      onKeyDown={onKeyDown}
    >
      <div className={styles.title}>{command.title}</div>
      <ul id="actions" className={styles.list} role="listbox">
        {actions.map((action) => (
          <li
            key={action.id}
            id={actionId(action.id)}
            role="option"
            aria-selected={action === current}
            className={action === current ? `${styles.action} ${styles.selected}` : styles.action}
            // Keep focus in the filter field.
            onMouseDown={(e) => e.preventDefault()}
            onMouseMove={() => setSelected(actions.indexOf(action))}
            onClick={() => onRun(action)}
          >
            <span className={styles.name}>{action.title}</span>
            {action.shortcut && <kbd className={styles.kbd}>{formatShortcut(action.shortcut)}</kbd>}
          </li>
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
