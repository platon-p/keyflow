import { useEffect, useRef, useState } from "react";
import * as ipc from "../lib/ipc";
import { DEFAULT_HOTKEY } from "../lib/shortcut";
import styles from "./Settings.module.css";
import { useShortcutRecorder } from "./useShortcutRecorder";

interface Props {
  /** Changes every time the window is shown. */
  shown: number;
}

export function General({ shown }: Props) {
  const [info, setInfo] = useState<ipc.HotkeyInfo | null>(null);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);
  const [layout, setLayout] = useState<ipc.Layout | null>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const recorder = useShortcutRecorder(apply);
  const recording = recorder.recording;

  function load() {
    ipc
      .hotkeyInfo()
      .then(setInfo)
      .catch((e: unknown) => setMessage({ text: String(e), error: true }));
    ipc
      .layoutOnOpen()
      .then(setLayout)
      .catch((e: unknown) => setMessage({ text: String(e), error: true }));
  }

  function changeLayout(value: string) {
    const next = value === "en" || value === "ru" ? value : null;
    setLayout(next);
    ipc.setLayoutOnOpen(next).catch((e: unknown) => setMessage({ text: String(e), error: true }));
  }

  useEffect(() => {
    load();
    buttonRef.current?.focus();
  }, [shown]);

  function start() {
    setMessage(null);
    buttonRef.current?.focus();
    recorder.start();
  }

  function apply(spec: string) {
    setMessage(null);
    ipc
      .setHotkey(spec)
      .then(setInfo)
      .catch((e: unknown) => {
        setMessage({ text: String(e), error: true });
        load();
      });
  }

  const overridden = info?.overridden ?? false;

  return (
    <section className={styles.section}>
      <h1 className={styles.title}>General</h1>
      <div className={styles.field}>
        <div className={styles.label}>
          <div>Launcher hotkey</div>
          <div className={styles.hint}>Shows and hides the keyflow panel from anywhere.</div>
        </div>
        <div className={styles.controls}>
          <button
            ref={buttonRef}
            type="button"
            className={recording ? `${styles.recorder} ${styles.recording}` : styles.recorder}
            disabled={overridden}
            onClick={() => (recording ? recorder.cancel() : start())}
          >
            {recording ? recorder.pending || "Type a shortcut…" : (info?.label ?? "…")}
          </button>
          <button
            type="button"
            className={styles.button}
            disabled={overridden || recording}
            onClick={() => apply(DEFAULT_HOTKEY)}
          >
            Reset to ⌥Space
          </button>
        </div>
      </div>
      <div className={styles.notes}>
        {recording && <p className={styles.hint}>Press the new shortcut. Esc cancels.</p>}
        {!recording && overridden && (
          <p className={styles.hint}>Set by the KEYFLOW_HOTKEY environment variable.</p>
        )}
        {!recording && info?.unavailable && (
          <p className={styles.error}>
            {info.label} is taken by another app or the system. Pick another shortcut.
          </p>
        )}
        {recorder.hint && <p className={styles.hint}>{recorder.hint}</p>}
        {message && <p className={message.error ? styles.error : styles.hint}>{message.text}</p>}
      </div>
      <div className={`${styles.field} ${styles.spaced}`}>
        <div className={styles.label}>
          <div>Keyboard layout on open</div>
          <div className={styles.hint}>
            Switches to this layout when the launcher opens and back when it hides.
          </div>
        </div>
        <select
          className={styles.select}
          value={layout ?? ""}
          onChange={(e) => changeLayout(e.target.value)}
        >
          <option value="">—</option>
          <option value="en">EN</option>
          <option value="ru">RU</option>
        </select>
      </div>
    </section>
  );
}
