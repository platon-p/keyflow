import {
  Fragment,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
} from "react";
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
}

const actionId = (id: string) => `action-${id}`;

/** How long Cmd must be held before the action numbers appear (as in the result list). */
const HINT_DELAY_MS = 100;
/** Actions that get a Cmd+number shortcut, counted from the top of the (filtered) list. */
const NUMBERED_ACTIONS = 9;

/** The ⌘K popup: the selected item's actions, filterable, with their shortcuts. */
export function ActionPanel({ title, actions: all, onRun, onClose }: Props) {
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState(0);
  const [showHints, setShowHints] = useState(false);
  const hintTimer = useRef<number | undefined>(undefined);
  const inputRef = useRef<HTMLInputElement>(null);

  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
    // Open showing the first actions; with many, the last ones may need scrolling.
    listRef.current?.scrollTo({ top: 0 });
    window.addEventListener("blur", hideHints);
    return () => {
      window.removeEventListener("blur", hideHints);
      window.clearTimeout(hintTimer.current);
    };
  }, []);

  function hideHints() {
    window.clearTimeout(hintTimer.current);
    hintTimer.current = undefined;
    setShowHints(false);
  }

  const needle = filter.trim().toLowerCase();
  const actions = needle ? all.filter((a) => a.title.toLowerCase().includes(needle)) : all;
  const current = actions[Math.min(selected, actions.length - 1)];

  function onKeyDown(e: KeyboardEvent) {
    const shortcut = all.find(
      (a) => a.shortcut && a.shortcut !== "Enter" && matchesShortcut(e.nativeEvent, a.shortcut),
    );
    const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
    if (e.key === "Meta") {
      if (hintTimer.current === undefined) {
        hintTimer.current = window.setTimeout(() => setShowHints(true), HINT_DELAY_MS);
      }
      e.stopPropagation();
      return;
    }
    if (e.metaKey && digit) {
      const action = actions[Number(digit) - 1];
      if (action) onRun(action);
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
      onKeyUp={(e) => {
        if (e.key === "Meta") hideHints();
      }}
    >
      <div className={styles.title}>{title}</div>
      <ul id="actions" ref={listRef} className={styles.list} role="listbox">
        {actions.map((action, i) => {
          const hint = showHints && i < NUMBERED_ACTIONS ? i + 1 : undefined;
          // Stagger the pop-in from the top action down.
          const hintStyle =
            hint === undefined ? undefined : ({ "--hint-index": i } as CSSProperties);
          return (
            <Fragment key={action.id}>
              {i > 0 && (actions[i - 1]?.group ?? 0) !== (action.group ?? 0) && (
                <li className={styles.divider} role="separator" />
              )}
              <li
                id={actionId(action.id)}
                role="option"
                aria-selected={action === current}
                className={
                  action === current ? `${styles.action} ${styles.selected}` : styles.action
                }
                // Keep focus in the filter field.
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => onRun(action)}
              >
                <span className={styles.name}>{action.title}</span>
                {action.shortcut && (
                  <kbd
                    className={hint === undefined ? styles.kbd : `${styles.kbd} ${styles.covered}`}
                    style={hintStyle}
                  >
                    {formatShortcut(action.shortcut)}
                  </kbd>
                )}
                {hint !== undefined && (
                  <kbd className={styles.hint} aria-label={`Command ${hint}`} style={hintStyle}>
                    {hint}
                  </kbd>
                )}
              </li>
            </Fragment>
          );
        })}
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
