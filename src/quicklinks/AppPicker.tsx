import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useIcon } from "../lib/useIcon";
import styles from "./QuicklinkForm.module.css";

type App = { name: string; path: string };

function AppOption({ app }: { app: App }) {
  const icon = useIcon(app.path);
  return (
    <>
      {icon ? (
        <img className={styles.appIcon} src={icon} alt="" />
      ) : (
        <span className={styles.appIcon} />
      )}
      <span>{app.name}</span>
    </>
  );
}

export function AppPicker({
  apps,
  value,
  onChange,
}: {
  apps: App[];
  value: string;
  onChange: (path: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const container = useRef<HTMLDivElement>(null);
  const selected = apps.find((app) => app.path === value);
  const options = [{ name: "Default", path: "" }, ...apps];
  if (value && !selected) options.push({ name: value, path: value });
  const filtered = options.filter((app) =>
    app.name.toLocaleLowerCase().includes(query.toLocaleLowerCase()),
  );
  const index = Math.min(active, filtered.length - 1);

  useEffect(() => {
    if (!open) return;
    function dismiss(event: PointerEvent) {
      if (!container.current?.contains(event.target as Node)) setOpen(false);
    }
    document.addEventListener("pointerdown", dismiss);
    return () => document.removeEventListener("pointerdown", dismiss);
  }, [open]);

  useEffect(() => {
    if (open && index >= 0)
      document.getElementById(`app-option-${index}`)?.scrollIntoView({ block: "nearest" });
  }, [open, index]);

  function choose(app: App) {
    onChange(app.path);
    setOpen(false);
    setQuery("");
  }

  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Escape" && open) {
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
      setQuery("");
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) {
        setOpen(true);
        setQuery("");
        setActive(0);
      } else
        setActive(
          Math.max(0, Math.min(filtered.length - 1, index + (event.key === "ArrowDown" ? 1 : -1))),
        );
    } else if (event.key === "Enter" && open && !event.metaKey) {
      event.preventDefault();
      if (filtered[index]) choose(filtered[index]);
    } else if (event.key === "Tab") {
      setOpen(false);
      setQuery("");
    }
  }

  return (
    <div className={styles.picker} ref={container}>
      <input
        id="quicklink-app"
        className={styles.pickerInput}
        role="combobox"
        aria-expanded={open}
        aria-controls="quicklink-app-options"
        aria-activedescendant={open && index >= 0 ? `app-option-${index}` : undefined}
        aria-autocomplete="list"
        value={open ? query : (selected?.name ?? (value || "Default"))}
        placeholder="Search applications…"
        onFocus={() => {
          setOpen(true);
          setQuery("");
          setActive(0);
        }}
        onClick={() => {
          if (!open) {
            setOpen(true);
            setQuery("");
            setActive(0);
          }
        }}
        onChange={(event) => {
          setQuery(event.target.value);
          setActive(0);
          setOpen(true);
        }}
        onKeyDown={onKeyDown}
        autoComplete="off"
        spellCheck={false}
      />
      {open && (
        <ul className={styles.appOptions} id="quicklink-app-options" role="listbox">
          {filtered.map((app, i) => (
            <li
              id={`app-option-${i}`}
              key={app.path}
              role="option"
              aria-selected={i === index}
              className={`${styles.appOption} ${i === index ? styles.appActive : ""}`}
              onMouseDown={(event) => event.preventDefault()}
              onMouseMove={() => setActive(i)}
              onClick={() => choose(app)}
            >
              {app.path ? (
                <AppOption app={app} />
              ) : (
                <>
                  <span className={styles.appIcon} />
                  Default
                </>
              )}
            </li>
          ))}
          {filtered.length === 0 && <li className={styles.appEmpty}>No applications found</li>}
        </ul>
      )}
    </div>
  );
}
