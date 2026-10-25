import { useEffect, useState, type KeyboardEvent } from "react";
import * as ipc from "../lib/ipc";
import { Extensions } from "./Extensions";
import { General } from "./General";
import styles from "./Settings.module.css";

const SECTIONS = [
  { id: "general", title: "General" },
  { id: "extensions", title: "Extensions" },
] as const;

type Section = (typeof SECTIONS)[number]["id"];

export function Settings() {
  const [section, setSection] = useState<Section>("general");
  // Bumped every time the window is shown, so the sections reload what they display.
  const [shown, setShown] = useState(0);
  // A command to show in Extensions ("Configure command" in the panel); `n` re-triggers.
  const [reveal, setReveal] = useState<{ id: string; n: number } | null>(null);

  useEffect(() => {
    const shownUnlisten = ipc.onSettingsShown(() => setShown((n) => n + 1));
    const configureUnlisten = ipc.onConfigureCommand((id) => {
      setSection("extensions");
      setReveal((r) => ({ id, n: (r?.n ?? 0) + 1 }));
    });
    return () => {
      void shownUnlisten.then((u) => u());
      void configureUnlisten.then((u) => u());
    };
  }, []);

  /** Switching sections by hand drops a pending reveal, so coming back doesn't repeat it. */
  function go(target: Section) {
    setSection(target);
    setReveal(null);
  }

  // Shortcuts match the physical key, so they work in any keyboard layout.
  function onKeyDown(e: KeyboardEvent) {
    if (!e.metaKey) return;
    const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
    const target = digit ? SECTIONS[Number(digit) - 1] : undefined;
    if (target) {
      go(target.id);
    } else if (e.code === "KeyW") {
      void ipc.closeSettings();
    } else {
      return;
    }
    e.preventDefault();
  }

  return (
    <div className={styles.window} onKeyDown={onKeyDown}>
      <nav className={styles.sidebar} aria-label="Settings sections">
        {SECTIONS.map((s, i) => (
          <button
            key={s.id}
            type="button"
            className={s.id === section ? `${styles.item} ${styles.active}` : styles.item}
            aria-current={s.id === section ? "page" : undefined}
            onClick={() => go(s.id)}
          >
            <span>{s.title}</span>
            <kbd className={styles.kbd}>⌘{i + 1}</kbd>
          </button>
        ))}
      </nav>
      <main className={styles.content}>
        {section === "general" ? (
          <General shown={shown} />
        ) : (
          <Extensions shown={shown} reveal={reveal} />
        )}
      </main>
    </div>
  );
}
