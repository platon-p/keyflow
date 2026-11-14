import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import styles from "../quicklinks/QuicklinkForm.module.css";
import dropStyles from "./RaycastImport.module.css";

export function RaycastImport({ onBack }: { onBack: () => void }) {
  const [path, setPath] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useState<ipc.RaycastImportReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [draggingFile, setDraggingFile] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  useEffect(() => fileRef.current?.focus(), []);

  useEffect(() => {
    let disposed = false;
    const listener = ipc.onFileDrag((event) => {
      if (event.type === "leave") {
        setDraggingFile(false);
        return;
      }
      const rect = fileRef.current?.getBoundingClientRect();
      const x = event.position.x / window.devicePixelRatio;
      const y = event.position.y / window.devicePixelRatio;
      const inside =
        !!rect && x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom;
      if (event.type === "drop") {
        setDraggingFile(false);
        if (inside && event.paths.length === 1 && event.paths[0] !== undefined) {
          setPath(event.paths[0]);
          setError(null);
        } else if (inside) {
          setError("Drop one Raycast export file");
        }
      } else {
        setDraggingFile(inside);
      }
    });
    void listener.then((unlisten) => {
      if (disposed) unlisten();
    });
    return () => {
      disposed = true;
      void listener.then((unlisten) => unlisten());
    };
  }, []);

  function chooseFile() {
    ipc
      .quicklinkChooseFile()
      .then((selected) => {
        if (selected !== null) setPath(selected);
        fileRef.current?.focus();
      })
      .catch((e: unknown) => setError(String(e)));
  }

  async function runImport() {
    if (busy) return;
    if (!path.trim()) {
      setError("Choose a Raycast export file");
      return;
    }
    setBusy(true);
    setError(null);
    setReport(null);
    try {
      setReport(await ipc.importRaycast(path, password));
      setPassword("");
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      onBack();
    } else if (e.metaKey && e.code === "KeyO" && !e.altKey && !e.ctrlKey && !e.shiftKey) {
      e.preventDefault();
      chooseFile();
    } else if (e.metaKey && e.key === "Enter") {
      e.preventDefault();
      void runImport();
    }
  }

  return (
    <form className={styles.view} onSubmit={(e) => e.preventDefault()} onKeyDown={onKeyDown}>
      <header className={styles.header}>Import from Raycast</header>
      <div className={styles.fields}>
        <div className={styles.field}>
          <label className={styles.label} htmlFor="raycast-file">
            File
          </label>
          <div className={styles.linkInput}>
            <input
              id="raycast-file"
              ref={fileRef}
              className={`${styles.input} ${draggingFile ? dropStyles.dragging : ""}`}
              value={path}
              onChange={(e) => setPath(e.target.value)}
              placeholder="Choose a .rayconfig file"
            />
            <button
              type="button"
              className={styles.fileButton}
              onClick={chooseFile}
              aria-label="Choose file"
              title="Choose file (⌘O)"
            >
              …
            </button>
          </div>
        </div>
        <div className={styles.field}>
          <label className={styles.label} htmlFor="raycast-password">
            Password
          </label>
          <input
            id="raycast-password"
            className={styles.input}
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder="Optional"
            autoComplete="off"
          />
        </div>
        {error && (
          <div className={styles.error} role="alert">
            {error}
          </div>
        )}
        {report && (
          <div className={styles.error} style={{ color: "var(--text)" }} role="status">
            Imported {report.quicklinksImported} quicklinks and {report.notesImported} notes.
            {report.duplicatesSkipped > 0 && (
              <div>Skipped {report.duplicatesSkipped} already imported records.</div>
            )}
            {report.unsupportedSkipped > 0 && (
              <div>Skipped {report.unsupportedSkipped} unsupported records.</div>
            )}
            {report.warnings.map((warning, i) => (
              <div key={i}>{warning}</div>
            ))}
          </div>
        )}
      </div>
      <footer className={styles.footer}>
        <span>
          <kbd>⌘O</kbd> Choose file
        </span>
        <span>
          <kbd>⌘↵</kbd> {busy ? "Importing…" : "Import"}
        </span>
        <span>
          <kbd>esc</kbd> Back
        </span>
      </footer>
    </form>
  );
}
