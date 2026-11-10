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

/** Create / edit a quicklink. ↵ or ⌘↵ saves (the panel then hides), Esc goes back. */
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
    } else if (e.key === "Enter" && e.metaKey) {
      e.preventDefault();
      save();
    }
  }

  return (
    <form className={styles.view} onSubmit={save} onKeyDown={onKeyDown}>
      <header className={styles.header}>{id ? "Edit Quicklink" : "Create Quicklink"}</header>
      <div className={styles.fields}>
        <label className={styles.field}>
          <span className={styles.label}>Name</span>
          <input
            ref={nameRef}
            className={styles.input}
            aria-invalid={attempted && !name.trim()}
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="GitHub"
            spellCheck={false}
            autoComplete="off"
          />
        </label>
        <label className={styles.field}>
          <span className={styles.label}>Link</span>
          <input
            ref={linkRef}
            className={styles.input}
            aria-invalid={attempted && !link.trim()}
            value={link}
            onChange={(e) => setLink(e.target.value)}
            placeholder="https://github.com"
            spellCheck={false}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
          />
        </label>
        <div className={styles.field}>
          <label className={styles.label} htmlFor="quicklink-app">
            Open With
          </label>
          <AppPicker apps={apps} value={application} link={link} onChange={setApplication} />
        </div>
        {error && <div className={styles.error}>{error}</div>}
      </div>
      {/* Lets ↵ in either field submit the form. */}
      <button type="submit" hidden />
      <footer className={styles.footer}>
        <span>
          <kbd>⇥</kbd> Next field
        </span>
        <span>
          <kbd>↵</kbd> Save
        </span>
        <span>
          <kbd>esc</kbd> Back
        </span>
      </footer>
    </form>
  );
}
