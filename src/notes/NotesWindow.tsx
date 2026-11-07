import { useEffect, useRef, useState } from "react";
import { EditorContent, useEditor } from "@tiptap/react";
import type { Editor } from "@tiptap/core";
import * as ipc from "../lib/ipc";
import { noteExtensions } from "./editor";
import content from "./content.module.css";
import styles from "./NotesWindow.module.css";

/** Typing pauses this long before the note is saved. */
const SAVE_DELAY_MS = 400;

interface Opened {
  id: string;
  /** Markdown read from the file when the note was opened. */
  content: string;
  isNew: boolean;
  /** Changes with every open, so the editor is recreated (fresh content and undo history). */
  seq: number;
}

/** The Notes window: one note in a WYSIWYG markdown editor, saved as you type. */
export function NotesWindow() {
  const [opened, setOpened] = useState<Opened | null>(null);
  const [pinned, setPinned] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [details, setDetails] = useState({ title: "Untitled", characters: 0 });
  const pinnedRef = useRef(true);
  // The latest unsaved markdown of the open note.
  const pending = useRef<{ id: string; markdown: string } | null>(null);
  const saveTimer = useRef<number | undefined>(undefined);
  const openCount = useRef(0);

  function save(): Promise<void> {
    window.clearTimeout(saveTimer.current);
    saveTimer.current = undefined;
    const note = pending.current;
    if (!note) return Promise.resolve();
    pending.current = null;
    return ipc.noteSave(note.id, note.markdown).catch((e: unknown) => setError(String(e)));
  }

  function changed(id: string, markdown: string) {
    pending.current = { id, markdown };
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => void save(), SAVE_DELAY_MS);
  }

  function showPinned(on: boolean) {
    pinnedRef.current = on;
    setPinned(on);
  }

  function togglePin() {
    const on = !pinnedRef.current;
    showPinned(on);
    ipc.notesSetAlwaysOnTop(on).catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    ipc
      .notesWindowState()
      .then((s) => showPinned(s.alwaysOnTop))
      .catch((e: unknown) => setError(String(e)));
    const opens = ipc.onNotesOpen(({ id, isNew }) => {
      setError(null);
      // The current note is saved before the next one is read (it may be the same note).
      save()
        .then(() => (isNew ? "" : ipc.note(id).then((n) => n.content)))
        .then((markdown) => setOpened({ id, content: markdown, isNew, seq: ++openCount.current }))
        .catch((e: unknown) => setError(String(e)));
    });
    const hidden = ipc.onNotesHidden(() => void save());
    function onKeyDown(e: KeyboardEvent) {
      if (e.isComposing) return;
      if (e.key === "Escape" || (e.metaKey && e.code === "KeyW")) {
        void ipc.notesWindowHide();
      } else if (e.metaKey && e.shiftKey && e.code === "KeyT") {
        togglePin();
      } else {
        return;
      }
      e.preventDefault();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      void opens.then((unlisten) => unlisten());
      void hidden.then((unlisten) => unlisten());
    };
    // Subscribe once; the handlers only use refs and state setters.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className={styles.window}>
      <header className={styles.titleBar} data-tauri-drag-region>
        <span className={styles.title} data-tauri-drag-region title={details.title}>
          {details.title}
        </span>
        <button
          type="button"
          className={pinned ? `${styles.pin} ${styles.pinned}` : styles.pin}
          aria-pressed={pinned}
          title={pinned ? "Keep on top: on (⇧⌘T)" : "Keep on top: off (⇧⌘T)"}
          tabIndex={-1}
          // Keep the cursor in the editor.
          onMouseDown={(e) => e.preventDefault()}
          onClick={togglePin}
        >
          <PinIcon />
        </button>
      </header>
      {opened && (
        <NoteEditor
          key={opened.seq}
          note={opened}
          onChange={(markdown) => changed(opened.id, markdown)}
          onDetails={setDetails}
        />
      )}
      {error && <div className={styles.error}>{error}</div>}
      <footer className={styles.statusBar}>{details.characters.toLocaleString()} characters</footer>
    </div>
  );
}

function NoteEditor({
  note,
  onChange,
  onDetails,
}: {
  note: Opened;
  onChange: (markdown: string) => void;
  onDetails: (details: { title: string; characters: number }) => void;
}) {
  function updateDetails(editor: Editor) {
    const text = editor.getText({ blockSeparator: "\n" });
    onDetails({
      title:
        text
          .split("\n")
          .find((line) => line.trim())
          ?.trim() || "Untitled",
      characters: Array.from(text).length,
    });
  }
  const editor = useEditor({
    extensions: noteExtensions("Start writing…"),
    content: note.content,
    contentType: "markdown",
    autofocus: note.isNew ? "start" : "end",
    editorProps: { attributes: { class: content.content ?? "" } },
    // An emptied note saves as "" so it isn't kept.
    onCreate: ({ editor }) => updateDetails(editor),
    onUpdate: ({ editor }) => {
      onChange(editor.isEmpty ? "" : editor.getMarkdown());
      updateDetails(editor);
    },
  });
  return <EditorContent editor={editor} className={styles.scroll} />;
}

function PinIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden>
      <path d="M10.6 1.2a1 1 0 0 1 1.4 0l2.8 2.8a1 1 0 0 1 0 1.4l-.9.9a1 1 0 0 1-1 .25l-2.3 2.3.4 2.4a1 1 0 0 1-.28.87l-.7.7a1 1 0 0 1-1.42 0L6.2 10.4l-3.5 3.5a.7.7 0 0 1-1-1l3.5-3.5-2.4-2.4a1 1 0 0 1 0-1.42l.7-.7a1 1 0 0 1 .87-.28l2.4.4 2.3-2.3a1 1 0 0 1 .25-1z" />
    </svg>
  );
}
