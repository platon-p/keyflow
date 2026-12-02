import { useEffect, useRef, useState, type CSSProperties, type UIEvent } from "react";
import { ActionPanel } from "../components/ActionPanel";
import { SearchField } from "../components/SearchField";
import { dateTime, fileSize, relativeTime } from "../lib/format";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { matchesShortcut } from "../lib/shortcut";
import { useIcon } from "../lib/useIcon";
import styles from "./ClipboardView.module.css";

interface Props {
  /** Esc with an empty search: back to the command list. */
  onBack: () => void;
}

const rowId = (id: number) => `clip-${id}`;

/** Pointer travel (CSS px) with the button down that turns a press into a drag out. */
const DRAG_THRESHOLD = 4;
const NUMBERED_ROWS = 9;
const HINT_DELAY_MS = 100;

const PASTE: ipc.Action = { id: "paste", title: "Paste", shortcut: "Enter" };

/** Actions of a history item; the first is the default (↵). */
function actionsFor(item: ipc.ClipboardSummary): ipc.Action[] {
  return [
    PASTE,
    { id: "paste-keep-open", title: "Paste and Keep Window Open", shortcut: "alt+Enter" },
    { id: "copy", title: "Copy to Clipboard", shortcut: "super+Enter" },
    ...(item.kind === "text"
      ? []
      : [{ id: "preview", title: "Quick Preview", shortcut: "super+KeyY" }]),
    { id: "pin", title: item.pinned ? "Unpin" : "Pin", shortcut: "shift+super+KeyP" },
    { id: "delete", title: "Delete", shortcut: "control+KeyX" },
  ];
}

/** The clipboard history: search, list on the left, preview of the selected item on the right. */
export function ClipboardView({ onBack }: Props) {
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<ipc.ClipboardSummary[]>([]);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [detail, setDetail] = useState<ipc.ClipboardDetail | null>(null);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);
  const [showActions, setShowActions] = useState(false);
  const [showHints, setShowHints] = useState(false);
  const [firstVisible, setFirstVisible] = useState(0);
  const hintTimer = useRef<number | undefined>(undefined);
  const inputRef = useRef<HTMLInputElement>(null);
  const queryRef = useRef("");
  // Something was pasted while the panel stayed open: the next paste is separated by a space.
  const pastedKeepingOpen = useRef(false);
  // Responses for anything but the latest request are dropped.
  const lastRequest = useRef(0);

  function hideHints() {
    window.clearTimeout(hintTimer.current);
    hintTimer.current = undefined;
    setShowHints(false);
  }

  useEffect(() => {
    window.addEventListener("blur", hideHints);
    return () => {
      window.removeEventListener("blur", hideHints);
      window.clearTimeout(hintTimer.current);
    };
  }, []);

  function load(q: string) {
    const request = ++lastRequest.current;
    ipc
      .clipboardItems(q)
      .then((list) => {
        if (request === lastRequest.current) setItems(list);
      })
      .catch((e: unknown) => setMessage({ text: String(e), error: true }));
  }

  useEffect(() => {
    load("");
    inputRef.current?.focus();
    const updated = ipc.onClipboardUpdated(() => load(queryRef.current));
    // Subscribe once; the handler reads the latest query through queryRef.
    return () => void updated.then((u) => u());
  }, []);

  const selectedIndex = Math.max(
    items.findIndex((i) => i.id === selectedId),
    0,
  );
  const current = items[selectedIndex];

  const currentId = current?.id;
  useEffect(() => {
    if (currentId === undefined) return;
    let cancelled = false;
    ipc
      .clipboardItem(currentId)
      .then((d) => {
        if (!cancelled) setDetail(d);
      })
      .catch((e: unknown) => setMessage({ text: String(e), error: true }));
    return () => {
      cancelled = true;
    };
  }, [currentId]);

  function changeQuery(q: string) {
    queryRef.current = q;
    setQuery(q);
    setSelectedId(null);
    setFirstVisible(0);
    load(q);
  }

  function run(item: ipc.ClipboardSummary, action: ipc.Action) {
    hideHints();
    setShowActions(false);
    inputRef.current?.focus();
    setMessage(null);
    const fail = (e: unknown) => setMessage({ text: String(e), error: true });
    switch (action.id) {
      case "paste":
      case "paste-keep-open": {
        const keepOpen = action.id === "paste-keep-open";
        ipc
          .clipboardPaste(item.id, keepOpen, pastedKeepingOpen.current)
          .then((pasted) => {
            if (pasted && keepOpen) pastedKeepingOpen.current = true;
            if (!pasted) {
              setMessage({
                text: "Copied. To paste directly, allow keyflow in System Settings → Privacy & Security → Accessibility.",
                error: false,
              });
            }
          })
          .catch(fail);
        break;
      }
      case "copy":
        ipc.clipboardCopy(item.id).catch(fail);
        break;
      case "preview":
        ipc.clipboardQuickPreview(item.id).catch(fail);
        break;
      case "pin":
        ipc.clipboardPin(item.id, !item.pinned).catch(fail);
        break;
      case "delete": {
        // Keep the selection in place: the next item moves up.
        const next = items[selectedIndex + 1] ?? items[selectedIndex - 1];
        setSelectedId(next?.id ?? null);
        ipc.clipboardDelete(item.id).catch(fail);
        break;
      }
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.defaultPrevented) return;
    // Selection can direct keys outside the React panel, including its window shortcuts.
    if (e.metaKey && (e.code === "KeyW" || e.code === "KeyQ")) {
      e.preventDefault();
      void ipc.hidePanel();
      return;
    }
    if (e.metaKey && e.code === "Comma") {
      e.preventDefault();
      void ipc.openSettings();
      return;
    }
    if (showActions) return;
    if (e.key === "Meta") {
      if (hintTimer.current === undefined) {
        hintTimer.current = window.setTimeout(() => setShowHints(true), HINT_DELAY_MS);
      }
      return;
    }
    // Modified arrows keep native text-selection behavior in the preview/search field.
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && (e.shiftKey || e.metaKey || e.altKey))
      return;
    const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
    const action = current
      ? actionsFor(current).find((a) => a.shortcut && matchesShortcut(e, a.shortcut))
      : undefined;
    if (e.metaKey && digit) {
      const item = items[firstVisible + Number(digit) - 1];
      if (item) run(item, PASTE);
    } else if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      inputRef.current?.focus({ preventScroll: true });
      setSelectedId(items[moveSelection(selectedIndex, 1, items.length)]?.id ?? null);
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      inputRef.current?.focus({ preventScroll: true });
      setSelectedId(items[moveSelection(selectedIndex, -1, items.length)]?.id ?? null);
    } else if (e.metaKey && e.code === "KeyK") {
      hideHints();
      if (current) setShowActions(true);
    } else if (current && action) {
      run(current, action);
    } else if (e.key === "Escape") {
      if (query) changeQuery("");
      else onBack();
    } else {
      // Native text-selection shortcuts, including ⌘C, remain untouched.
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  // WebKit can target the document after selecting preview text, outside the React view.
  useEffect(() => {
    function onKeyUp(e: KeyboardEvent) {
      if (e.key === "Meta") hideHints();
    }
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  });

  function onScroll(e: UIEvent<HTMLUListElement>) {
    const list = e.currentTarget;
    const top = list.getBoundingClientRect().top;
    const first = Array.from(list.children).findIndex((row) => {
      const rect = row.getBoundingClientRect();
      return rect.top + rect.height / 2 >= top;
    });
    setFirstVisible(Math.max(first, 0));
  }

  return (
    <div className={styles.view}>
      <SearchField
        ref={inputRef}
        value={query}
        activeId={current ? rowId(current.id) : undefined}
        onChange={changeQuery}
        placeholder="Search clipboard history…"
        controls="clipboard-items"
      />
      <div className={styles.body}>
        <ul
          id="clipboard-items"
          className={styles.list}
          role="listbox"
          aria-label="Clipboard"
          onScroll={onScroll}
        >
          {items.map((item, index) => (
            <Row
              key={item.id}
              item={item}
              selected={item === current}
              hint={
                showHints && index >= firstVisible && index < firstVisible + NUMBERED_ROWS
                  ? index - firstVisible + 1
                  : undefined
              }
              onSelect={(id) => {
                inputRef.current?.focus({ preventScroll: true });
                setSelectedId(id);
              }}
              onPaste={(i) => run(i, PASTE)}
            />
          ))}
          {items.length === 0 && (
            <li className={styles.empty}>{query ? "No matches" : "Nothing copied yet"}</li>
          )}
        </ul>
        <Preview detail={current && detail?.id === current.id ? detail : null} />
      </div>
      {message && (
        <div className={message.error ? `${styles.message} ${styles.error}` : styles.message}>
          {message.text}
        </div>
      )}
      {showActions && current && (
        <ActionPanel
          title={current.title}
          actions={actionsFor(current)}
          onRun={(a) => run(current, a)}
          onClose={() => {
            setShowActions(false);
            inputRef.current?.focus();
          }}
        />
      )}
      <footer className={styles.footer}>
        <span>
          <kbd>↵</kbd> Paste
        </span>
        <span>
          <kbd>⌥↵</kbd> Paste, keep open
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

interface RowProps {
  item: ipc.ClipboardSummary;
  selected: boolean;
  hint: number | undefined;
  onSelect: (id: number) => void;
  onPaste: (item: ipc.ClipboardSummary) => void;
}

/** The site icon for a link, once loaded; `undefined` while loading or if the site has none. */
function useFavicon(url: string | null): string | undefined {
  const [loaded, setLoaded] = useState<{ url: string; icon: string } | null>(null);
  useEffect(() => {
    if (!url) return;
    let cancelled = false;
    ipc
      .clipboardFavicon(url)
      .then((icon) => {
        if (!cancelled) setLoaded({ url, icon });
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [url]);
  return url && loaded?.url === url ? loaded.icon : undefined;
}

function Row({ item, selected, hint, onSelect, onPaste }: RowProps) {
  const ref = useRef<HTMLLIElement>(null);
  const appIcon = useIcon(item.sourcePath ?? undefined);
  // Links show their site's icon; until it loads, or without one, the source app's.
  const icon = useFavicon(item.url) ?? appIcon;
  // Where the button went down, while a drag out may still start.
  const press = useRef<{ x: number; y: number } | null>(null);
  const hintStyle =
    hint === undefined ? undefined : ({ "--hint-index": hint - 1 } as CSSProperties);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <li
      ref={ref}
      id={rowId(item.id)}
      role="option"
      aria-selected={selected}
      className={selected ? `${styles.row} ${styles.selected}` : styles.row}
      // Keep focus in the search field.
      onMouseDown={(e) => e.preventDefault()}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        press.current = { x: e.screenX, y: e.screenY };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        const start = press.current;
        if (!start) return;
        if ((e.buttons & 1) === 0) {
          press.current = null;
          return;
        }
        if (Math.hypot(e.screenX - start.x, e.screenY - start.y) < DRAG_THRESHOLD) return;
        press.current = null;
        onSelect(item.id);
        // Drop it into any app: text as text, images and files as files.
        void ipc.clipboardDragOut(item.id);
      }}
      onPointerUp={() => {
        press.current = null;
      }}
      onClick={() => onSelect(item.id)}
      onDoubleClick={() => onPaste(item)}
    >
      {icon ? (
        <img
          className={hint === undefined ? styles.icon : `${styles.icon} ${styles.covered}`}
          style={hintStyle}
          src={icon}
          alt=""
          draggable={false}
        />
      ) : (
        <span className={styles.icon} />
      )}
      {hint !== undefined && (
        <kbd className={styles.hint} style={hintStyle} aria-label={`Paste item ${hint}`}>
          {hint}
        </kbd>
      )}
      <span className={styles.title}>{item.title}</span>
      {item.pinned && (
        <span className={styles.pin} aria-label="Pinned" title="Pinned">
          ●
        </span>
      )}
      <span className={styles.time}>{relativeTime(item.copied)}</span>
    </li>
  );
}

function Preview({ detail }: { detail: ipc.ClipboardDetail | null }) {
  const sourceIcon = useIcon(detail?.sourcePath ?? undefined);
  if (!detail) return <div className={styles.preview} />;

  const rows: [string, string][] = [];
  if (detail.kind === "text" && detail.text !== null) {
    rows.push(["Content type", "Text"]);
    rows.push(["Characters", detail.text.length.toLocaleString()]);
    rows.push(["Words", detail.text.split(/\s+/).filter(Boolean).length.toLocaleString()]);
  } else if (detail.kind === "image") {
    rows.push(["Content type", "Image"]);
    rows.push(["Dimensions", `${detail.width ?? 0}×${detail.height ?? 0}`]);
    if (detail.bytes !== null) rows.push(["Size", fileSize(detail.bytes)]);
  } else {
    rows.push(["Content type", detail.files.length === 1 ? "File" : "Files"]);
    rows.push(["Count", String(detail.files.length)]);
  }
  rows.push(["Copied", dateTime(detail.copied)]);
  if (detail.created !== detail.copied) rows.push(["First copied", dateTime(detail.created)]);

  return (
    <div className={styles.preview}>
      <div className={styles.content}>
        {detail.kind === "text" && (
          <pre className={styles.text} data-no-drag>
            {detail.text}
          </pre>
        )}
        {detail.kind === "image" && detail.image && (
          <img className={styles.image} src={detail.image} alt="" draggable={false} />
        )}
        {detail.kind === "files" && (
          <ul className={styles.files}>
            {detail.files.map((path) => (
              <FileRow key={path} path={path} />
            ))}
          </ul>
        )}
      </div>
      <dl className={styles.meta}>
        {detail.sourceName && (
          <div className={styles.metaRow}>
            <dt>Source</dt>
            <dd>
              {sourceIcon && <img className={styles.metaIcon} src={sourceIcon} alt="" />}
              {detail.sourceName}
            </dd>
          </div>
        )}
        {rows.map(([label, value]) => (
          <div key={label} className={styles.metaRow}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

function FileRow({ path }: { path: string }) {
  const icon = useIcon(path);
  return (
    <li className={styles.file} title={path}>
      {icon ? (
        <img className={styles.fileIcon} src={icon} alt="" />
      ) : (
        <span className={styles.fileIcon} />
      )}
      <span className={styles.fileName}>{path.split("/").pop()}</span>
    </li>
  );
}
