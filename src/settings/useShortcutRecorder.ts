import { useEffect, useRef, useState } from "react";
import * as ipc from "../lib/ipc";
import { record } from "../lib/shortcut";

/**
 * Records a global shortcut: while recording, all global shortcuts are paused and every key goes to
 * the recorder (window-level, capture phase — a clicked button doesn't take focus in WebKit, and the
 * window's own shortcuts like ⌘1 / ⌘W must be recordable). Esc or switching to another app cancels.
 *
 * `onRecorded` gets a valid spec; it must apply it through a command that also resumes the global
 * shortcuts (`setHotkey`, `setCommandShortcut`).
 */
export function useShortcutRecorder(onRecorded: (spec: string) => void) {
  const [recording, setRecording] = useState(false);
  // Modifiers held (or the rejected combo) while recording.
  const [pending, setPending] = useState("");
  // Why the last key can't be a shortcut.
  const [hint, setHint] = useState<string | null>(null);
  // Set when a combo was just recorded: its key-up must not click a focused button again (Space).
  const justRecorded = useRef(false);

  function start() {
    setRecording(true);
    setPending("");
    setHint(null);
    void ipc.pauseHotkey();
  }

  function cancel() {
    if (!recording) return;
    setRecording(false);
    setPending("");
    setHint(null);
    void ipc.resumeHotkey();
  }

  function onKeyDown(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape" && !e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey) {
      cancel();
      return;
    }
    const result = record(e);
    setPending(result.label);
    if (result.kind === "invalid") {
      setHint(result.message);
    } else if (result.kind === "done") {
      setRecording(false);
      setPending("");
      setHint(null);
      justRecorded.current = true;
      onRecorded(result.spec);
    }
  }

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

  return { recording, pending, hint, start, cancel };
}
