import { useEffect, useState } from "react";
import { onToast, type Toast as ToastData } from "../lib/ipc";
import styles from "./Toast.module.css";

/** The toast window's content: one message at the bottom of the window. */
export function Toast() {
  const [toast, setToast] = useState<ToastData | null>(null);

  useEffect(() => {
    const unlisten = onToast(setToast);
    return () => {
      void unlisten.then((u) => u());
    };
  }, []);

  if (!toast) return null;
  const success = toast.kind === "success";

  return (
    <div className={styles.area}>
      {/* Keyed by id so every toast replays the entrance animation. */}
      <div key={toast.id} className={styles.toast} role="status">
        <span className={success ? styles.success : styles.failure} aria-hidden>
          {success ? "✓" : "✕"}
        </span>
        <span className={styles.text}>
          <span className={styles.title}>{toast.title}</span>
          {toast.message && <span className={styles.message}>{toast.message}</span>}
        </span>
      </div>
    </div>
  );
}
