import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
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
  const [error, setError] = useState<string | null>(null);
  const nameRef = useRef<HTMLInputElement>(null);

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
    ipc
      .saveQuicklink(id, name, link, application || null)
      .catch((err: unknown) => setError(String(err)));
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape") {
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
            className={styles.input}
            value={link}
            onChange={(e) => setLink(e.target.value)}
            placeholder="https://github.com"
            spellCheck={false}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
          />
        </label>
        <label className={styles.field}>
          <span className={styles.label}>Open With</span>
          <select
            className={styles.select}
            value={application}
            onChange={(e) => setApplication(e.target.value)}
          >
            <option value="">Default</option>
            {application && !apps.some((app) => app.path === application) && (
              <option value={application}>{application}</option>
            )}
            {apps.map((app) => (
              <option key={app.path} value={app.path}>
                {app.name}
              </option>
            ))}
          </select>
        </label>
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
