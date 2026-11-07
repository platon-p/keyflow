import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { EditorContent, useEditor } from "@tiptap/react";
import { ActionPanel } from "../components/ActionPanel";
import { SearchField } from "../components/SearchField";
import { relativeTime } from "../lib/format";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { matchesShortcut } from "../lib/shortcut";
import { noteExtensions } from "./editor";
import content from "./content.module.css";
import styles from "./NotesView.module.css";

interface Props {
  /** Esc with an empty search: back to the command list. */
  onBack: () => void;
}

const rowId = (id: string) => `note-${id}`;

/** A second ⌃X within this time deletes the note. */
const CONFIRM_DELETE_MS = 3000;

const OPEN: ipc.Action = { id: "open", title: "Open Note", shortcut: "Enter" };
const ACTIONS: ipc.Action[] = [
  OPEN,
  { id: "delete", title: "Delete Note", shortcut: "control+KeyX" },
];

/** Manage Notes: search, list of notes on the left, read-only preview of the selected one. */
export function NotesView({ onBack }: Props) {
  const [query, setQuery] = useState("");
  const [notes, setNotes] = useState<ipc.NoteSummary[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [preview, setPreview] = useState<ipc.Note | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showActions, setShowActions] = useState(false);
  // The note waiting for a second ⌃X.
  const [confirming, setConfirming] = useState<ipc.NoteSummary | null>(null);
  const confirmTimer = useRef<number | undefined>(undefined);
  const inputRef = useRef<HTMLInputElement>(null);
  const queryRef = useRef("");
  // Responses for anything but the latest request are dropped.
  const lastRequest = useRef(0);

  function load(q: string) {
    const request = ++lastRequest.current;
    ipc
      .notesList(q)
      .then((list) => {
        if (request === lastRequest.current) setNotes(list);
      })
      .catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    load("");
    inputRef.current?.focus();
    return () => window.clearTimeout(confirmTimer.current);
  }, []);

  const selectedIndex = Math.max(
    notes.findIndex((n) => n.id === selectedId),
    0,
  );
  const current = notes[selectedIndex];

  const currentId = current?.id;
  useEffect(() => {
    if (currentId === undefined) return;
    let cancelled = false;
    ipc
      .note(currentId)
      .then((n) => {
        if (!cancelled) setPreview(n);
      })
      .catch((e: unknown) => setError(String(e)));
    return () => {
      cancelled = true;
    };
  }, [currentId]);

  function changeQuery(q: string) {
    queryRef.current = q;
    setQuery(q);
    setSelectedId(null);
    load(q);
  }

  function cancelDelete() {
    window.clearTimeout(confirmTimer.current);
    setConfirming(null);
  }

  function run(note: ipc.NoteSummary, action: ipc.Action) {
    setShowActions(false);
    inputRef.current?.focus();
    setError(null);
    const fail = (e: unknown) => setError(String(e));
    if (action.id === "open") {
      cancelDelete();
      ipc.noteOpen(note.id).catch(fail);
    } else if (action.id === "delete" && confirming?.id === note.id) {
      cancelDelete();
      // Keep the selection in place: the next note moves up.
      const next = notes[selectedIndex + 1] ?? notes[selectedIndex - 1];
      setSelectedId(next?.id ?? null);
      ipc
        .noteDelete(note.id)
        .then(() => load(queryRef.current))
        .catch(fail);
    } else if (action.id === "delete") {
      window.clearTimeout(confirmTimer.current);
      setConfirming(note);
      confirmTimer.current = window.setTimeout(() => setConfirming(null), CONFIRM_DELETE_MS);
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    // A modifier on its own is the start of a shortcut, not "another key".
    if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
    const action = current
      ? ACTIONS.find((a) => a.shortcut && matchesShortcut(e.nativeEvent, a.shortcut))
      : undefined;
    if (confirming && action?.id !== "delete") cancelDelete();
    if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelectedId(notes[moveSelection(selectedIndex, 1, notes.length)]?.id ?? null);
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelectedId(notes[moveSelection(selectedIndex, -1, notes.length)]?.id ?? null);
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
        activeId={current ? rowId(current.id) : undefined}
        onChange={changeQuery}
        placeholder="Search notes…"
        controls="notes-list"
      />
      <div className={styles.body}>
        <ul id="notes-list" className={styles.list} role="listbox" aria-label="Notes">
          {notes.map((note) => (
            <Row
              key={note.id}
              note={note}
              selected={note === current}
              onSelect={setSelectedId}
              onOpen={(n) => run(n, OPEN)}
            />
          ))}
          {notes.length === 0 && (
            <li className={styles.empty}>{query ? "No matches" : "No notes yet"}</li>
          )}
        </ul>
        <Preview markdown={current && preview?.id === current.id ? preview.content : null} />
      </div>
      {confirming ? (
        <div className={`${styles.message} ${styles.error}`}>
          Press ⌃X again to delete "{confirming.title}"
        </div>
      ) : (
        error && <div className={`${styles.message} ${styles.error}`}>{error}</div>
      )}
      {showActions && current && (
        <ActionPanel
          title={current.title}
          actions={ACTIONS}
          onRun={(a) => run(current, a)}
          onClose={() => {
            setShowActions(false);
            inputRef.current?.focus();
          }}
        />
      )}
      <footer className={styles.footer}>
        <span>
          <kbd>↵</kbd> Open
        </span>
        <span>
          <kbd>⌃X</kbd> Delete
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
  note: ipc.NoteSummary;
  selected: boolean;
  onSelect: (id: string) => void;
  onOpen: (note: ipc.NoteSummary) => void;
}

function Row({ note, selected, onSelect, onOpen }: RowProps) {
  const ref = useRef<HTMLLIElement>(null);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <li
      ref={ref}
      id={rowId(note.id)}
      role="option"
      aria-selected={selected}
      className={selected ? `${styles.row} ${styles.selected}` : styles.row}
      // Keep focus in the search field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => onSelect(note.id)}
      onDoubleClick={() => onOpen(note)}
    >
      <span className={styles.title}>{note.title}</span>
      <span className={styles.time}>{relativeTime(note.modified)}</span>
    </li>
  );
}

/** The selected note rendered read-only (`null`: nothing yet). */
function Preview({ markdown }: { markdown: string | null }) {
  const editor = useEditor({
    extensions: noteExtensions(),
    editable: false,
    content: markdown ?? "",
    contentType: "markdown",
    editorProps: { attributes: { class: content.content ?? "" } },
  });
  useEffect(() => {
    editor.commands.setContent(markdown ?? "", { contentType: "markdown", emitUpdate: false });
  }, [editor, markdown]);
  return <EditorContent editor={editor} className={styles.preview} data-no-drag />;
}
