import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent,
} from "react";
import { ClipboardView } from "./clipboard/ClipboardView";
import { ActionPanel } from "./components/ActionPanel";
import { EmojiView } from "./emojis/EmojiView";
import { NotesView } from "./notes/NotesView";
import { ResultList, rowId } from "./components/ResultList";
import { QuicklinkForm } from "./quicklinks/QuicklinkForm";
import { RaycastImport } from "./raycast/RaycastImport";
import { QuicklinksView } from "./quicklinks/QuicklinksView";
import { SearchField } from "./components/SearchField";
import * as ipc from "./lib/ipc";
import { moveSelection } from "./lib/navigation";
import { matchesShortcut } from "./lib/shortcut";
import styles from "./App.module.css";

/** How long Cmd must be held before row numbers appear. */
const HINT_DELAY_MS = 100;
const HISTORY_KEY = "query-history";

function loadHistory(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(HISTORY_KEY) ?? "[]");
    return Array.isArray(value)
      ? value.filter((item): item is string => typeof item === "string")
      : [];
  } catch {
    return [];
  }
}

/**
 * Whether a press on `target` at `clientX` grabs the window: everything except the search field,
 * result rows and the result list's scrollbar.
 */
function isWindowSurface(target: EventTarget, clientX: number): boolean {
  if (!(target instanceof Element) || target.closest("input, [role=option], [data-no-drag]")) {
    return false;
  }
  if (target.matches("[role=listbox]")) {
    return clientX < target.getBoundingClientRect().left + target.clientWidth;
  }
  return true;
}

export default function App() {
  const [pid, setPid] = useState<number | null>(null);
  useEffect(() => {
    if (import.meta.env.DEV) void ipc.processId().then(setPid);
  }, []);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ipc.Command[]>([]);
  // The query `results` were computed for (may trail `query` while a search is in flight).
  const [resultsQuery, setResultsQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<string | null>(null);
  // Topmost visible row: Cmd+1…9 and the number hints count from here.
  const [firstVisible, setFirstVisible] = useState(0);
  const [showHints, setShowHints] = useState(false);
  // Commands' views (e.g. the clipboard history) replace the command list; a view opened from
  // another one goes on top of it, Esc goes back one. Empty: the command list.
  const [views, setViews] = useState<ipc.OpenView[]>([]);
  const view = views.at(-1) ?? null;
  // The result whose ⌘K actions popup is open.
  const [actionsFor, setActionsFor] = useState<{ command: ipc.Command; index: number } | null>(
    null,
  );
  const hintTimer = useRef<number | undefined>(undefined);
  const inputRef = useRef<HTMLInputElement>(null);
  const dragging = useRef(false);
  const queryRef = useRef("");
  const history = useRef<string[]>(loadHistory());
  const historyIndex = useRef<number | null>(null);
  const queryEdited = useRef(false);
  // Responses for anything but the latest request are dropped.
  const lastRequest = useRef(0);
  const [prepared, setPrepared] = useState<number | null>(null);
  const [viewSession, setViewSession] = useState(0);

  function runSearch(q: string) {
    const requestId = ++lastRequest.current;
    return ipc
      .search(q, requestId)
      .then((res) => {
        if (res.requestId !== lastRequest.current) return;
        setResults(res.results);
        setResultsQuery(q);
        setSelected(0);
        setFirstVisible(0);
      })
      .catch((e: unknown) => {
        if (requestId === lastRequest.current) setError(String(e));
      });
  }

  function changeQuery(q: string) {
    historyIndex.current = null;
    queryEdited.current = true;
    searchFor(q);
  }

  function searchFor(q: string) {
    queryRef.current = q;
    setQuery(q);
    setError(null);
    runSearch(q);
  }

  function rememberQuery() {
    const q = queryRef.current;
    if (!queryEdited.current || !q.trim() || history.current.at(-1) === q) return;
    queryEdited.current = false;
    history.current.push(q);
    try {
      localStorage.setItem(HISTORY_KEY, JSON.stringify(history.current));
    } catch {
      // Keep history available for this session if persistent storage is unavailable.
    }
  }

  function navigateHistory(direction: -1 | 1) {
    queryEdited.current = false;
    const next = Math.max(
      0,
      Math.min(
        history.current.length,
        (historyIndex.current ?? history.current.length) + direction,
      ),
    );
    historyIndex.current = next === history.current.length ? null : next;
    searchFor(history.current[next] ?? "");
  }

  function open(index: number) {
    const command = results[index];
    if (!command) return;
    ipc.runCommand(command.id, resultsQuery, index).catch((e: unknown) => setError(String(e)));
  }

  /**
   * Runs `action` of `command` (the result at `index`); the default one opens it, which counts in
   * usage and the run log.
   */
  function runAction(command: ipc.Command, index: number, action: ipc.Action) {
    closeActions();
    const run =
      action.id === "open"
        ? ipc.runCommand(command.id, resultsQuery, index)
        : ipc.runAction(command.id, action.id);
    run.catch((e: unknown) => setError(String(e)));
  }

  function closeActions() {
    setActionsFor(null);
    inputRef.current?.focus();
  }

  /** Closes the current view. */
  function back() {
    setViews((vs) => vs.slice(0, -1));
  }

  function hideHints() {
    window.clearTimeout(hintTimer.current);
    hintTimer.current = undefined;
    setShowHints(false);
  }

  useEffect(() => {
    runSearch("");
    window.addEventListener("blur", hideHints);
    let disposed = false;
    let latestPreparation = 0;
    async function prepare(preparation: ipc.PanelPreparation) {
      if (disposed || preparation.id <= latestPreparation) return;
      latestPreparation = preparation.id;
      setPrepared(null);
      setViewSession(preparation.id);
      hideHints();
      setActionsFor(null);
      setViews(preparation.view ? [preparation.view] : []);
      queryRef.current = "";
      historyIndex.current = null;
      queryEdited.current = false;
      setQuery("");
      setError(null);
      setResults([]);
      setResultsQuery("");
      setSelected(0);
      setFirstVisible(0);
      // Replace the old query's results before the first visible frame, too.
      await runSearch("");
      if (!disposed && preparation.id === latestPreparation) setPrepared(preparation.id);
    }
    const preparing = ipc.onPanelPrepare((preparation) => void prepare(preparation));
    void preparing
      .then(() => ipc.panelPreparation())
      .then((preparation) => {
        if (preparation) void prepare(preparation);
      });
    const updated = ipc.onIndexUpdated(() => runSearch(queryRef.current));
    const hidden = ipc.onPanelHidden(rememberQuery);
    const opened = ipc.onOpenView((v) => {
      rememberQuery();
      hideHints();
      setActionsFor(null);
      // The same view again (e.g. its global shortcut) replaces itself instead of stacking.
      setViews((vs) => (vs.at(-1)?.view === v.view ? [...vs.slice(0, -1), v] : [...vs, v]));
    });
    return () => {
      disposed = true;
      window.removeEventListener("blur", hideHints);
      void preparing.then((unlisten) => unlisten());
      void updated.then((unlisten) => unlisten());
      void hidden.then((unlisten) => unlisten());
      void opened.then((unlisten) => unlisten());
    };
    // Subscribe once; handlers read the latest query through queryRef.
  }, []);

  useLayoutEffect(() => {
    if (prepared === null) return;
    inputRef.current?.focus();
    let nextFrame = 0;
    // A layout effect runs after React commits but before paint. Allow that frame to render
    // before asking the native side to reveal the window.
    const frame = requestAnimationFrame(() => {
      nextFrame = requestAnimationFrame(() => {
        void ipc.panelReady(prepared).catch((e: unknown) => setError(String(e)));
      });
    });
    return () => {
      cancelAnimationFrame(frame);
      cancelAnimationFrame(nextFrame);
    };
  }, [prepared]);

  // Back on the command list: the search field takes the keyboard again.
  useEffect(() => {
    if (!view) inputRef.current?.focus();
  }, [view]);

  function onPointerDown(e: PointerEvent<HTMLDivElement>) {
    if (e.button !== 0 || !isWindowSurface(e.target, e.clientX)) return;
    // Keeps pointer events coming while the cursor is outside the (moving) window.
    e.currentTarget.setPointerCapture(e.pointerId);
    dragging.current = true;
    void ipc.dragStart();
  }

  function endDrag() {
    if (!dragging.current) return;
    dragging.current = false;
    void ipc.dragEnd();
  }

  function onKeyDown(e: KeyboardEvent) {
    if (view) {
      // The view handles its own keys; window-level ones still work.
      if (e.metaKey && (e.code === "KeyW" || e.code === "KeyQ")) void ipc.hidePanel();
      else if (e.metaKey && e.code === "Comma") void ipc.openSettings();
      else return;
      e.preventDefault();
      return;
    }
    if (e.key === "Meta") {
      if (hintTimer.current === undefined) {
        hintTimer.current = window.setTimeout(() => setShowHints(true), HINT_DELAY_MS);
      }
      return;
    }
    // Letter and digit shortcuts match the physical key, so they work in any keyboard layout.
    const digit = /^Digit([1-9])$/.exec(e.code)?.[1];
    // Shortcuts of the selected result's actions (↵ is handled below as "open").
    const current = results[selected];
    const action = current?.actions.find(
      (a) => a.shortcut && a.shortcut !== "Enter" && matchesShortcut(e.nativeEvent, a.shortcut),
    );
    if (e.metaKey && e.code === "KeyK") {
      if (current) {
        hideHints();
        setActionsFor({ command: current, index: selected });
      }
    } else if (current && action) {
      runAction(current, selected, action);
    } else if (e.metaKey && digit) {
      open(firstVisible + Number(digit) - 1);
    } else if (
      ((e.key === "ArrowUp" && (selected === 0 || historyIndex.current !== null)) ||
        (e.metaKey && e.code === "KeyP")) &&
      (!query || historyIndex.current !== null)
    ) {
      navigateHistory(-1);
    } else if (
      (e.key === "ArrowDown" || (e.metaKey && e.code === "KeyN")) &&
      historyIndex.current !== null
    ) {
      navigateHistory(1);
    } else if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelected(moveSelection(selected, 1, results.length));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelected(moveSelection(selected, -1, results.length));
    } else if (e.key === "Enter") {
      open(selected);
    } else if (e.key === "Escape") {
      if (query) changeQuery("");
      else void ipc.hidePanel();
    } else if (e.metaKey && (e.code === "KeyW" || e.code === "KeyQ")) {
      void ipc.hidePanel();
    } else if (e.metaKey && e.code === "Comma") {
      void ipc.openSettings();
    } else {
      return;
    }
    e.preventDefault();
  }

  return (
    <div
      className={styles.panel}
      onKeyDown={onKeyDown}
      onKeyUp={(e) => {
        if (e.key === "Meta") hideHints();
      }}
      onPointerDown={onPointerDown}
      onPointerMove={() => {
        if (dragging.current) void ipc.dragMove();
      }}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
      onLostPointerCapture={endDrag}
      // Pressing the window surface must not take focus from the search field or select text.
      onMouseDown={(e) => {
        if (actionsFor && e.target instanceof Element && !e.target.closest("[role=dialog]")) {
          closeActions();
        }
        if (isWindowSurface(e.target, e.clientX)) e.preventDefault();
      }}
      onDoubleClick={(e) => {
        if (isWindowSurface(e.target, e.clientX)) void ipc.resetPosition();
      }}
    >
      {view?.view === "clipboard" ? (
        <ClipboardView key={viewSession} onBack={back} />
      ) : view?.view === "emojis" ? (
        <EmojiView key={viewSession} onBack={back} />
      ) : view?.view === "notes" ? (
        <NotesView key={viewSession} onBack={back} />
      ) : view?.view === "quicklinks" ? (
        <QuicklinksView
          key={viewSession}
          onCreate={() => setViews((vs) => [...vs, { view: "quicklink", id: null }])}
          onBack={back}
        />
      ) : view?.view === "quicklink" ? (
        <QuicklinkForm key={`${viewSession}:${view.id ?? "new"}`} id={view.id} onBack={back} />
      ) : view?.view === "raycast-import" ? (
        <RaycastImport key={viewSession} onBack={back} />
      ) : (
        <>
          <SearchField
            ref={inputRef}
            value={query}
            activeId={results.length > 0 ? rowId(selected) : undefined}
            onChange={changeQuery}
          />
          {error && <div className={styles.error}>{error}</div>}
          <ResultList
            results={results}
            selected={selected}
            firstVisible={firstVisible}
            showHints={showHints}
            onFirstVisibleChange={setFirstVisible}
            showEmpty={query.trim() !== ""}
            onOpen={open}
          />
          {actionsFor && (
            <ActionPanel
              title={actionsFor.command.title}
              actions={actionsFor.command.actions}
              onRun={(action) => runAction(actionsFor.command, actionsFor.index, action)}
              onClose={closeActions}
            />
          )}
          <footer className={styles.footer}>
            {import.meta.env.DEV && (
              <span className={styles.buildLabel}>
                {import.meta.env.VITE_KEYFLOW_BUILD_LABEL} {pid !== null && `PID ${pid}`}
              </span>
            )}
            <span>
              <kbd>↵</kbd> Open
            </span>
            <span>
              <kbd>⌘K</kbd> Actions
            </span>
            <span>
              <kbd>esc</kbd> Close
            </span>
          </footer>
        </>
      )}
    </div>
  );
}
