import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import styles from "./Settings.module.css";

interface Props {
  /** Changes every time the window is shown. */
  shown: number;
}

const rowId = (path: string) => `app-${path}`;

export function Apps({ shown }: Props) {
  const [apps, setApps] = useState<ipc.SettingsApp[]>([]);
  const [filter, setFilter] = useState("");
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  function load() {
    ipc
      .settingsApps()
      .then(setApps)
      .catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    load();
    inputRef.current?.focus();
    const unlisten = ipc.onIndexUpdated(load);
    return () => void unlisten.then((u) => u());
  }, [shown]);

  const needle = filter.trim().toLowerCase();
  const visible = needle ? apps.filter((a) => a.name.toLowerCase().includes(needle)) : apps;
  const hiddenCount = apps.filter((a) => a.hidden).length;
  const current = visible[Math.min(selected, visible.length - 1)];

  function toggle(app: ipc.SettingsApp) {
    const hidden = !app.hidden;
    setApps((list) => list.map((a) => (a.path === app.path ? { ...a, hidden } : a)));
    ipc.setAppHidden(app.path, hidden).catch((e: unknown) => {
      setError(String(e));
      load();
    });
  }

  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelected(moveSelection(selected, 1, visible.length));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelected(moveSelection(selected, -1, visible.length));
    } else if (e.key === "Enter" && current) {
      toggle(current);
    } else if (e.key === "Escape" && filter) {
      setFilter("");
      setSelected(0);
    } else {
      return;
    }
    e.preventDefault();
  }

  return (
    <section className={`${styles.section} ${styles.appsSection}`}>
      <h1 className={styles.title}>Apps</h1>
      <p className={styles.hint}>
        Unchecked apps don&apos;t appear in search results.
        {hiddenCount > 0 && ` ${hiddenCount} hidden.`}
      </p>
      <input
        ref={inputRef}
        className={styles.filter}
        type="search"
        placeholder="Filter apps"
        value={filter}
        role="combobox"
        aria-expanded
        aria-controls="settings-apps"
        aria-activedescendant={current ? rowId(current.path) : undefined}
        onChange={(e) => {
          setFilter(e.target.value);
          setSelected(0);
        }}
        onKeyDown={onKeyDown}
      />
      {error && <p className={styles.error}>{error}</p>}
      <ul id="settings-apps" className={styles.apps} role="listbox" aria-label="Apps">
        {visible.map((app) => (
          <AppRow
            key={app.path}
            app={app}
            selected={app === current}
            onToggle={() => toggle(app)}
            onSelect={() => setSelected(visible.indexOf(app))}
          />
        ))}
        {visible.length === 0 && apps.length > 0 && <li className={styles.empty}>No apps</li>}
      </ul>
      <footer className={styles.footer}>
        <span>
          <kbd className={styles.kbd}>↑↓</kbd> Select
        </span>
        <span>
          <kbd className={styles.kbd}>↵</kbd> Show / hide
        </span>
      </footer>
    </section>
  );
}

interface RowProps {
  app: ipc.SettingsApp;
  selected: boolean;
  onToggle: () => void;
  onSelect: () => void;
}

function AppRow({ app, selected, onToggle, onSelect }: RowProps) {
  const ref = useRef<HTMLLIElement>(null);
  const [icon, setIcon] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    ipc
      .appIcon(app.path)
      .then((url) => {
        if (!cancelled) setIcon(url);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [app.path]);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  return (
    <li
      ref={ref}
      id={rowId(app.path)}
      role="option"
      aria-selected={selected}
      aria-checked={!app.hidden}
      className={selected ? `${styles.app} ${styles.selected}` : styles.app}
      // Keep focus in the filter field.
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => {
        onSelect();
        onToggle();
      }}
    >
      <input
        className={styles.checkbox}
        type="checkbox"
        checked={!app.hidden}
        tabIndex={-1}
        readOnly
        aria-label={`Show ${app.name} in results`}
      />
      {icon ? (
        <img className={styles.icon} src={icon} alt="" draggable={false} />
      ) : (
        <span className={styles.icon} />
      )}
      <span className={app.hidden ? `${styles.name} ${styles.dimmed}` : styles.name}>
        {app.name}
      </span>
    </li>
  );
}
