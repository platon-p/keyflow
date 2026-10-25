import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ActionPanel } from "../components/ActionPanel";
import { ResultList, rowId } from "../components/ResultList";
import { SearchField } from "../components/SearchField";
import * as ipc from "../lib/ipc";
import { moveSelection } from "../lib/navigation";
import { matchesShortcut } from "../lib/shortcut";
import styles from "./QuicklinksView.module.css";

interface Props {
  /** ⌘N: the Create Quicklink form. */
  onCreate: () => void;
  /** Esc with an empty search: back. */
  onBack: () => void;
}

/** Search Quicklinks: only the saved quicklinks, with their actions; ⌘N creates one. */
export function QuicklinksView({ onCreate, onBack }: Props) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ipc.Command[]>([]);
  // The query `results` were computed for (logged with a run).
  const [resultsQuery, setResultsQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const [firstVisible, setFirstVisible] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [showActions, setShowActions] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const queryRef = useRef("");
  // Responses for anything but the latest request are dropped.
  const lastRequest = useRef(0);

  function load(q: string) {
    const requestId = ++lastRequest.current;
    ipc
      .searchQuicklinks(q, requestId)
      .then((res) => {
        if (res.requestId !== lastRequest.current) return;
        setResults(res.results);
        setResultsQuery(q);
        setSelected((s) => Math.min(s, Math.max(res.results.length - 1, 0)));
      })
      .catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    load("");
    // A quicklink was deleted (or the commands changed otherwise).
    const updated = ipc.onIndexUpdated(() => load(queryRef.current));
    return () => void updated.then((u) => u());
  }, []);

  function changeQuery(q: string) {
    queryRef.current = q;
    setQuery(q);
    setError(null);
    setSelected(0);
    setFirstVisible(0);
    load(q);
  }

  function run(index: number, action: ipc.Action) {
    const command = results[index];
    if (!command) return;
    setShowActions(false);
    inputRef.current?.focus();
    const done =
      action.id === "open"
        ? ipc.runCommand(command.id, resultsQuery, index)
        : ipc.runAction(command.id, action.id);
    done.catch((e: unknown) => setError(String(e)));
  }

  function open(index: number) {
    const action = results[index]?.actions[0];
    if (action) run(index, action);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (showActions) return;
    const current = results[selected];
    const action = current?.actions.find(
      (a) => a.shortcut && a.shortcut !== "Enter" && matchesShortcut(e.nativeEvent, a.shortcut),
    );
    if (e.metaKey && e.code === "KeyN") {
      onCreate();
    } else if (e.metaKey && e.code === "KeyK") {
      if (current) setShowActions(true);
    } else if (current && action) {
      run(selected, action);
    } else if (e.key === "ArrowDown" || (e.ctrlKey && e.code === "KeyN")) {
      setSelected(moveSelection(selected, 1, results.length));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && e.code === "KeyP")) {
      setSelected(moveSelection(selected, -1, results.length));
    } else if (e.key === "Enter") {
      open(selected);
    } else if (e.key === "Escape") {
      if (query) changeQuery("");
      else onBack();
    } else {
      return;
    }
    e.preventDefault();
  }

  const current = results[selected];

  return (
    <div className={styles.view} onKeyDown={onKeyDown}>
      <SearchField
        ref={inputRef}
        value={query}
        activeId={results.length > 0 ? rowId(selected) : undefined}
        onChange={changeQuery}
        placeholder="Search quicklinks…"
      />
      {error && <div className={styles.error}>{error}</div>}
      <ResultList
        results={results}
        selected={selected}
        firstVisible={firstVisible}
        showHints={false}
        onFirstVisibleChange={setFirstVisible}
        showEmpty
        emptyText={query.trim() ? "No results" : "No quicklinks yet — ⌘N to create one"}
        onOpen={open}
      />
      {showActions && current && (
        <ActionPanel
          title={current.title}
          actions={current.actions}
          onRun={(action) => run(selected, action)}
          onClose={() => {
            setShowActions(false);
            inputRef.current?.focus();
          }}
        />
      )}
      <footer className={styles.footer}>
        <span>
          <kbd>↵</kbd> Open
        </span>
        <span>
          <kbd>⌘N</kbd> Create Quicklink
        </span>
        <span>
          <kbd>⌘K</kbd> Actions
        </span>
        <span>
          <kbd>esc</kbd> Back
        </span>
      </footer>
    </div>
  );
}
