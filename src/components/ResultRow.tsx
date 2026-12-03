import { useEffect, useRef, useState, type CSSProperties } from "react";
import { rateAge, unitName } from "../lib/format";
import { dragAppOut, type Command } from "../lib/ipc";
import { useIcon } from "../lib/useIcon";
import styles from "./ResultRow.module.css";

/** Pointer travel (CSS px) with the button down that turns a press into a file drag. */
const DRAG_THRESHOLD = 4;

interface Props {
  id: string;
  command: Command;
  selected: boolean;
  /** Cmd+number shortcut to show while Cmd is held. */
  hint: number | undefined;
  onOpen: () => void;
}

export function ResultRow({ id, command, selected, hint, onOpen }: Props) {
  const ref = useRef<HTMLLIElement>(null);
  const icon = useIcon(command.icon);
  const rateTime = command.card?.rateUpdated;
  const [now, setNow] = useState(() => Date.now() / 1000);
  // Where the button went down, while a drag-out may still start.
  const press = useRef<{ x: number; y: number } | null>(null);
  // Set once a drag-out started, so the press doesn't also count as a click.
  const draggedOut = useRef(false);

  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  useEffect(() => {
    if (rateTime == null) return;
    const timer = window.setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => window.clearInterval(timer);
  }, [rateTime]);

  // While the hints show, what they cover dims.
  const covered = (className: string | undefined) =>
    hint === undefined ? className : `${className} ${styles.covered}`;

  // Stagger the pop-in from the top row down.
  const hintStyle =
    hint === undefined ? undefined : ({ "--hint-index": hint - 1 } as CSSProperties);

  return (
    <li
      ref={ref}
      id={id}
      role="option"
      aria-selected={selected}
      className={[styles.row, command.card && styles.card, selected && styles.selected]
        .filter(Boolean)
        .join(" ")}
      draggable={false}
      // Keep focus in the search field.
      onMouseDown={(e) => e.preventDefault()}
      onPointerDown={(e) => {
        if (e.button !== 0 || !command.file) return;
        press.current = { x: e.screenX, y: e.screenY };
        draggedOut.current = false;
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        const start = press.current;
        if (!start) return;
        if ((e.buttons & 1) === 0) {
          press.current = null;
          return;
        }
        if (Math.hypot(e.screenX - start.x, e.screenY - start.y) < DRAG_THRESHOLD) return;
        press.current = null;
        if (!command.file) return;
        draggedOut.current = true;
        void dragAppOut(command.file);
      }}
      onPointerUp={() => {
        press.current = null;
      }}
      onClick={() => {
        if (draggedOut.current) {
          draggedOut.current = false;
          return;
        }
        onOpen();
      }}
    >
      {command.card ? (
        <>
          <span className={styles.cardSide}>
            <span className={styles.cardValue}>{command.card.question}</span>
            <span className={styles.cardLabel}>
              {command.card.questionUnit ? unitName(command.card.questionUnit) : "question"}
            </span>
          </span>
          <span className={styles.cardArrow}>
            <span aria-hidden>→</span>
            {rateTime != null && (
              <span className={styles.rateAge}>
                Updated
                <br />
                {rateAge(rateTime, now)}
              </span>
            )}
          </span>
          <span className={styles.cardSide}>
            <span className={styles.cardValue}>{command.card.answer}</span>
            <span className={styles.cardLabel}>
              {command.card.answerUnit ? unitName(command.card.answerUnit) : "result"}
            </span>
          </span>
        </>
      ) : (
        <>
          {icon ? (
            <img
              className={covered(styles.icon)}
              src={icon}
              alt=""
              draggable={false}
              style={hintStyle}
            />
          ) : (
            <span className={styles.icon} />
          )}
          {command.running && <span className={styles.running} aria-label="Running" />}
          <span className={styles.nameGroup}>
            <span className={styles.name}>{command.title}</span>
            {command.shortcut && (
              <kbd className={styles.shortcut} aria-label="Global shortcut">
                {command.shortcut}
              </kbd>
            )}
          </span>
          <span className={styles.subtitle}>{command.subtitle}</span>
        </>
      )}
      {hint !== undefined && (
        <span className={styles.hints}>
          <span className={styles.numberSlot}>
            <kbd className={styles.hint} aria-label={`Command ${hint}`} style={hintStyle}>
              {hint}
            </kbd>
          </span>
        </span>
      )}
    </li>
  );
}
