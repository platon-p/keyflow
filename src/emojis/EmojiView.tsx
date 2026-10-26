import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ActionPanel } from "../components/ActionPanel";
import { SearchField } from "../components/SearchField";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { matchesShortcut } from "../lib/shortcut";
import { gridRows, moveVertically } from "./grid";
import styles from "./EmojiView.module.css";

interface Props {
  /** Esc with an empty search: back to the command list. */
  onBack: () => void;
}

/** Must match `grid-template-columns` in the CSS. */
const COLUMNS = 8;

const cellId = (index: number) => `emoji-${index}`;

const PASTE: ipc.Action = { id: "paste", title: "Paste", shortcut: "Enter" };
const ACTIONS: ipc.Action[] = [
  PASTE,
  { id: "copy", title: "Copy to Clipboard", shortcut: "super+Enter" },
];

/** The emoji picker: search, then a grid of sections (recently used, the groups). */
export function EmojiView({ onBack }: Props) {
  const [query, setQuery] = useState("");
  const [sections, setSections] = useState<ipc.EmojiSection[]>([]);
  const [selected, setSelected] = useState(0);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);
  const [showActions, setShowActions] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  // Responses for anything but the latest request are dropped.
  const lastRequest = useRef(0);

  function load(q: string) {
    const request = ++lastRequest.current;
    ipc
      .emojiGrid(q)
      .then((list) => {
        if (request !== lastRequest.current) return;
        setSections(list);
        setSelected(0);
      })
      .catch((e: unknown) => setMessage({ text: String(e), error: true }));
  }

  useEffect(() => {
    load("");
    inputRef.current?.focus();
  }, []);

  const items = sections.flatMap((s) => s.emojis);
  const sizes = sections.map((s) => s.emojis.length);
  const rows = gridRows(sizes, COLUMNS);
  // Flat index of each section's first emoji.
  const starts = sizes.map((_, i) => sizes.slice(0, i).reduce((a, b) => a + b, 0));
  const current = items[selected];

  function changeQuery(q: string) {
    setQuery(q);
    load(q);
  }

  function run(item: ipc.EmojiItem, action: ipc.Action) {
    setShowActions(false);
    inputRef.current?.focus();
    setMessage(null);
    const fail = (e: unknown) => setMessage({ text: String(e), error: true });
    if (action.id === "copy") {
      ipc.emojiCopy(item.emoji).catch(fail);
      return;
    }
    ipc
      .emojiPaste(item.emoji)
      .then((pasted) => {
        if (!pasted) {
          setMessage({
            text: "Copied. To paste directly, allow keyflow in System Settings → Privacy & Security → Accessibility.",
            error: false,
          });
        }
      })
      .catch(fail);
  }

  function onKeyDown(e: KeyboardEvent) {
    const action = current
      ? ACTIONS.find((a) => a.shortcut && matchesShortcut(e.nativeEvent, a.shortcut))
      : undefined;
    if (e.key === "ArrowRight") {
      setSelected(moveSelection(selected, 1, items.length));
    } else if (e.key === "ArrowLeft") {
      setSelected(moveSelection(selected, -1, items.length));
    } else if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelected(moveVertically(selected, 1, rows));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelected(moveVertically(selected, -1, rows));
    } else if (e.metaKey && e.code === "KeyK") {
      if (current) setShowActions(true);
    } else if (current && action) {
      run(current, action);
    } else if (e.key === "Escape") {
      if (query) changeQuery("");
      else onBack();
    } else {
      // Window-level keys (⌘W, ⌘,) go on to the panel.
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  return (
    <div className={styles.view} onKeyDown={onKeyDown}>
      <SearchField
        ref={inputRef}
        value={query}
        activeId={current ? cellId(selected) : undefined}
        onChange={changeQuery}
        placeholder="Search emojis…"
        controls="emoji-grid"
      />
      <div id="emoji-grid" className={styles.body} role="listbox" aria-label="Emojis">
        {sections.map((section, s) => {
          const start = starts[s] ?? 0;
          return (
            <section key={section.title || "results"} className={styles.section}>
              {section.title && <h2 className={styles.header}>{section.title}</h2>}
              <div className={styles.grid}>
                {section.emojis.map((item, i) => (
                  <Cell
                    key={item.emoji}
                    index={start + i}
                    item={item}
                    selected={start + i === selected}
                    onSelect={setSelected}
                    onPaste={(it) => run(it, PASTE)}
                  />
                ))}
              </div>
            </section>
          );
        })}
        {items.length === 0 && <div className={styles.empty}>No emojis</div>}
      </div>
      {message && (
        <div className={message.error ? `${styles.message} ${styles.error}` : styles.message}>
          {message.text}
        </div>
      )}
      {showActions && current && (
        <ActionPanel
          title={`${current.emoji} ${current.name}`}
          actions={ACTIONS}
          onRun={(a) => run(current, a)}
          onClose={() => {
            setShowActions(false);
            inputRef.current?.focus();
          }}
        />
      )}
      <footer className={styles.footer}>
        <span className={styles.name}>{current?.name}</span>
        <span>
          <kbd>↵</kbd> Paste
        </span>
        <span>
          <kbd>⌘↵</kbd> Copy
        </span>
        <span>
          <kbd>⌘K</kbd> Actions
        </span>
        <span>
          <kbd>esc</kbd> Back
        </span>
      </footer>
    </div>
  );
}

interface CellProps {
  index: number;
  item: ipc.EmojiItem;
  selected: boolean;
  onSelect: (index: number) => void;
  onPaste: (item: ipc.EmojiItem) => void;
}

function Cell({ index, item, selected, onSelect, onPaste }: CellProps) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <div
      ref={ref}
      id={cellId(index)}
      role="option"
      aria-selected={selected}
      aria-label={item.name}
      title={item.name}
      className={selected ? `${styles.cell} ${styles.selected}` : styles.cell}
      // Keep focus in the search field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => onSelect(index)}
      onDoubleClick={() => onPaste(item)}
    >
      {item.emoji}
    </div>
  );
}
