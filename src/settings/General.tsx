import { useEffect, useRef, useState } from "react";
import * as ipc from "../lib/ipc";
import { DEFAULT_HOTKEY, record } from "../lib/shortcut";
import styles from "./Settings.module.css";

interface Props {
  /** Changes every time the window is shown. */
  shown: number;
}

export function General({ shown }: Props) {
  const [info, setInfo] = useState<ipc.HotkeyInfo | null>(null);
  const [recording, setRecording] = useState(false);
  // Modifiers held (or the rejected combo) while recording.
  const [pending, setPending] = useState("");
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  // Set when a combo was just recorded: its key-up must not click the button again (Space would).
  const justRecorded = useRef(false);

  function load() {
    ipc
      .hotkeyInfo()
      .then(setInfo)
      .catch((e: unknown) => setMessage({ text: String(e), error: true }));
  }

  useEffect(() => {
    load();
    buttonRef.current?.focus();
  }, [shown]);

  // While recording, every key goes to the recorder (window-level, capture phase): a clicked
  // button doesn't take focus in WebKit, so the button's own key events can't be relied on.
  // Switching to another app ends recording, so the global hotkey isn't left paused.
  useEffect(() => {
    const onKeyUp = (e: KeyboardEvent) => {
      if (!justRecorded.current) return;
      justRecorded.current = false;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keyup", onKeyUp, true);
    if (recording) {
      window.addEventListener("keydown", onKeyDown, true);
      window.addEventListener("blur", cancel);
    }
    return () => {
      window.removeEventListener("keyup", onKeyUp, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("blur", cancel);
    };
  });

  function start() {
    setRecording(true);
    setPending("");
    setMessage(null);
    buttonRef.current?.focus();
    void ipc.pauseHotkey();
  }

  function cancel() {
    if (!recording) return;
    setRecording(false);
    setPending("");
    void ipc.resumeHotkey();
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

  function onKeyDown(e: KeyboardEvent) {
    // Including the window's own shortcuts (⌘1, ⌘W).
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape" && !e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey) {
      cancel();
      return;
    }
    const result = record(e);
    setPending(result.label);
    if (result.kind === "invalid") {
      setMessage({ text: result.message, error: false });
    } else if (result.kind === "done") {
      setRecording(false);
      setPending("");
      justRecorded.current = true;
      apply(result.spec);
    }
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
            onClick={() => (recording ? cancel() : start())}
          >
            {recording ? pending || "Type a shortcut…" : (info?.label ?? "…")}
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
        {message && <p className={message.error ? styles.error : styles.hint}>{message.text}</p>}
      </div>
    </section>
  );
}
