import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { quicklinkDefaultApplication, searchQuicklinkApps } from "../lib/ipc";
import { useIcon } from "../lib/useIcon";
import styles from "./QuicklinkForm.module.css";

type App = { name: string; path: string };

function AppIcon({ path }: { path: string | undefined }) {
  const icon = useIcon(path);
  return icon ? (
    <img className={styles.appIcon} src={icon} alt="" />
  ) : (
    <span className={styles.appIcon} />
  );
}

export function AppPicker({
  apps,
  value,
  link,
  onChange,
}: {
  apps: App[];
  value: string;
  link: string;
  onChange: (path: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [hints, setHints] = useState(false);
  const hintTimer = useRef<number | undefined>(undefined);
  const [matches, setMatches] = useState<{
    query: string;
    defaultName: string;
    paths: string[];
  } | null>(null);
  const [resolved, setResolved] = useState<{ link: string; path: string | null } | null>(null);
  const defaultPath = link.trim() ? (resolved?.path ?? null) : null;
  const container = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const appName = (path: string) =>
    apps.find((app) => app.path === path)?.name ??
    path
      .split("/")
      .pop()
      ?.replace(/\.app$/, "") ??
    path;
  const defaultName = defaultPath ? appName(defaultPath) : null;
  const options = [{ name: "Default", path: "" }, ...apps];
  if (value && !apps.some((app) => app.path === value))
    options.push({ name: appName(value), path: value });
  const defaultLabel = defaultName ? `Default (${defaultName})` : "Default";
  const filtered =
    !query.trim() || !matches
      ? options
      : matches.paths.flatMap((path) => options.find((app) => app.path === path) ?? []);
  const index = Math.min(active, filtered.length - 1);

  useEffect(() => {
    if (!open || !query.trim()) return;
    let cancelled = false;
    searchQuicklinkApps(query, defaultLabel)
      .then((paths) => {
        if (!cancelled) setMatches({ query, defaultName: defaultLabel, paths });
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [open, query, defaultLabel]);

  useEffect(() => {
    let cancelled = false;
    if (!link.trim()) return;
    const timer = window.setTimeout(() => {
      quicklinkDefaultApplication(link)
        .then((path) => {
          if (!cancelled) setResolved({ link, path });
        })
        .catch(() => {});
    }, 800);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [link]);

  useEffect(() => {
    if (!open) return;
    search.current?.focus();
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

  function hideHints() {
    window.clearTimeout(hintTimer.current);
    hintTimer.current = undefined;
    setHints(false);
  }
  function show(initialQuery = "") {
    setQuery(initialQuery);
    setMatches(null);
    setActive(0);
    setOpen(true);
  }
  function close() {
    hideHints();
    setOpen(false);
    button.current?.focus();
  }
  function choose(app: App) {
    onChange(app.path);
    close();
  }
  function onKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    const digit = /^Digit([1-9])$/.exec(event.code)?.[1];
    if (event.key === "Meta") {
      if (hintTimer.current === undefined)
        hintTimer.current = window.setTimeout(() => setHints(true), 100);
      event.stopPropagation();
    } else if (event.metaKey && digit && !event.altKey && !event.ctrlKey && !event.shiftKey) {
      event.preventDefault();
      event.stopPropagation();
      const app = filtered[Number(digit) - 1];
      if (app) choose(app);
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      setActive(
        Math.max(0, Math.min(filtered.length - 1, index + (event.key === "ArrowDown" ? 1 : -1))),
      );
    } else if (event.key === "Enter" && !event.metaKey) {
      event.preventDefault();
      if (filtered[index]) choose(filtered[index]);
    } else if (event.key === "Tab") setOpen(false);
  }

  return (
    <div className={styles.picker} ref={container} data-app-picker>
      <button
        id="quicklink-app"
        ref={button}
        type="button"
        className={styles.pickerButton}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => (open ? close() : show())}
        onKeyDown={(event) => {
          if (open) return;
          if (event.key === "Enter" && !event.metaKey) {
            event.preventDefault();
            event.currentTarget.form?.requestSubmit();
          } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
            event.preventDefault();
            show();
          } else if (event.key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey) {
            event.preventDefault();
            show(event.key);
          }
        }}
      >
        <AppIcon path={value || defaultPath || undefined} />
        <span className={styles.pickerValue}>
          {value ? appName(value) : defaultName ? `Default (${defaultName})` : "Default"}
        </span>
        <span className={styles.chevron} aria-hidden>
          ⌄
        </span>
      </button>
      {open && (
        <div className={styles.appPopover}>
          <input
            ref={search}
            className={styles.pickerSearch}
            role="combobox"
            aria-label="Search applications"
            aria-expanded="true"
            aria-controls="quicklink-app-options"
            aria-activedescendant={index >= 0 ? `app-option-${index}` : undefined}
            aria-autocomplete="list"
            value={query}
            placeholder="Search applications…"
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => {
              setQuery(event.target.value);
              if (!event.target.value.trim()) setMatches(null);
              setActive(0);
            }}
            onKeyDown={onKeyDown}
            onKeyUp={(event) => {
              if (event.key === "Meta") hideHints();
            }}
            onBlur={hideHints}
          />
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
                <AppIcon path={app.path || defaultPath || undefined} />
                <span>
                  {app.path ? app.name : defaultName ? `Default (${defaultName})` : "Default"}
                </span>
                {hints && i < 9 && <kbd className={styles.appHint}>{i + 1}</kbd>}
              </li>
            ))}
            {filtered.length === 0 && <li className={styles.appEmpty}>No applications found</li>}
          </ul>
        </div>
      )}
    </div>
  );
}
