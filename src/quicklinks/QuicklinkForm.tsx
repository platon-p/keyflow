import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { AppPicker } from "./AppPicker";
import styles from "./QuicklinkForm.module.css";

interface Props {
  /** The quicklink to edit; `null` creates one. */
  id: string | null;
  /** Esc: back to the command list. */
  onBack: () => void;
}

/** Create / edit a quicklink. ⌘↵ saves (the panel then hides), Esc goes back. */
export function QuicklinkForm({ id, onBack }: Props) {
  const [name, setName] = useState("");
  const [link, setLink] = useState("");
  const [application, setApplication] = useState("");
  const [apps, setApps] = useState<{ name: string; path: string }[]>([]);
  const [attempted, setAttempted] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const nameRef = useRef<HTMLInputElement>(null);
  const linkRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    nameRef.current?.focus();
    ipc
      .quicklinkApps()
      .then(setApps)
      .catch((e: unknown) => setError(String(e)));
    if (!id) return;
    let cancelled = false;
    ipc
      .quicklink(id)
      .then((q) => {
        if (cancelled) return;
        setName(q.name);
        setLink(q.link);
        setApplication(q.application ?? "");
        nameRef.current?.select();
      })
      .catch((e: unknown) => setError(String(e)));
    return () => {
      cancelled = true;
    };
  }, [id]);

  function save(e?: FormEvent) {
    e?.preventDefault();
    setError(null);
    setAttempted(true);
    if (!name.trim() || !link.trim()) return;
    ipc
      .saveQuicklink(id, name, link, application || null)
      .catch((err: unknown) => setError(String(err)));
  }

  function chooseFile() {
    setError(null);
    ipc
      .quicklinkChooseFile()
      .then((path) => {
        if (path !== null) setLink(path);
        linkRef.current?.focus();
      })
      .catch((err: unknown) => setError(String(err)));
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Tab" && !e.metaKey && !e.ctrlKey && !e.altKey) {
      const picker = e.currentTarget.querySelector<HTMLButtonElement>("#quicklink-app");
      const fields = [nameRef.current, linkRef.current, picker];
      const index =
        e.target instanceof Element && e.target.closest("[data-app-picker]")
          ? 2
          : fields.indexOf(e.target as HTMLInputElement);
      if (index >= 0) {
        e.preventDefault();
        fields[(index + (e.shiftKey ? 2 : 1)) % fields.length]?.focus();
      }
    } else if (e.key === "Escape") {
      e.preventDefault();
      onBack();
    } else if (e.metaKey && e.code === "KeyO" && !e.altKey && !e.ctrlKey && !e.shiftKey) {
      e.preventDefault();
      chooseFile();
    } else if (e.key === "Enter" && e.metaKey) {
      e.preventDefault();
      save();
    }
  }

  return (
    <form className={styles.view} onSubmit={(e) => e.preventDefault()} onKeyDown={onKeyDown}>
      <header className={styles.header}>{id ? "Edit Quicklink" : "Create Quicklink"}</header>
      <div className={styles.fields}>
        <div className={styles.field}>
          <label className={styles.label} htmlFor="quicklink-name">
            Name
          </label>
          <div className={styles.control}>
            <input
              id="quicklink-name"
              ref={nameRef}
              className={styles.input}
              aria-invalid={attempted && !name.trim()}
              aria-describedby={attempted && !name.trim() ? "name-error" : undefined}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="GitHub"
              spellCheck={false}
              autoComplete="off"
            />
            {attempted && !name.trim() && (
              <span id="name-error" className={styles.fieldError}>
                Name is required
              </span>
            )}
          </div>
        </div>
        <div className={styles.field}>
          <label className={styles.label} htmlFor="quicklink-link">
            Link
          </label>
          <div className={styles.control}>
            <div className={styles.linkInput}>
              <input
                id="quicklink-link"
                ref={linkRef}
                className={styles.input}
                aria-invalid={attempted && !link.trim()}
                aria-describedby={attempted && !link.trim() ? "link-error" : undefined}
                value={link}
                onChange={(e) => setLink(e.target.value)}
                placeholder="https://github.com"
                spellCheck={false}
                autoComplete="off"
                autoCorrect="off"
                autoCapitalize="off"
              />
              <button
                type="button"
                className={styles.fileButton}
                aria-label="Choose file"
                title="Choose file (⌘O)"
                tabIndex={-1}
                onClick={chooseFile}
              >
                <svg
                  width="16"
                  height="16"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.6"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  aria-hidden="true"
                >
                  <path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
                </svg>
              </button>
            </div>
            {attempted && !link.trim() && (
              <span id="link-error" className={styles.fieldError}>
                Link is required
              </span>
            )}
          </div>
        </div>
        <div className={styles.field}>
          <label className={styles.label} htmlFor="quicklink-app">
            Open With
          </label>
          <AppPicker apps={apps} value={application} link={link} onChange={setApplication} />
        </div>
        {error && <div className={styles.error}>{error}</div>}
      </div>
      <footer className={styles.footer}>
        <span>
          <kbd>⇥</kbd> Next field
        </span>
        <span>
          <kbd>⌘O</kbd> Choose file
        </span>
        <span>
          <kbd>⌘↵</kbd> Save
        </span>
        <span>
          <kbd>esc</kbd> Back
        </span>
      </footer>
    </form>
  );
}
