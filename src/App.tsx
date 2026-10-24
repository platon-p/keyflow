import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ResultList, rowId } from "./components/ResultList";
import { SearchField } from "./components/SearchField";
import * as ipc from "./lib/ipc";
import { moveSelection } from "./lib/navigation";
import styles from "./App.module.css";

export default function App() {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ipc.AppEntry[]>([]);
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const queryRef = useRef("");
  // Responses for anything but the latest request are dropped.
  const lastRequest = useRef(0);

  function runSearch(q: string) {
    const requestId = ++lastRequest.current;
    ipc
      .search(q, requestId)
      .then((res) => {
        if (res.requestId !== lastRequest.current) return;
        setResults(res.results);
        setSelected(0);
      })
      .catch((e: unknown) => setError(String(e)));
  }

  function changeQuery(q: string) {
    queryRef.current = q;
    setQuery(q);
    setError(null);
    runSearch(q);
  }

  function open(index: number) {
    const app = results[index];
    if (!app) return;
    ipc.launch(app.path).catch((e: unknown) => setError(String(e)));
  }

  useEffect(() => {
    runSearch("");
    const shown = ipc.onPanelShown(() => {
      changeQuery("");
      inputRef.current?.focus();
    });
    const updated = ipc.onIndexUpdated(() => runSearch(queryRef.current));
    return () => {
      void shown.then((unlisten) => unlisten());
      void updated.then((unlisten) => unlisten());
    };
    // Subscribe once; handlers read the latest query through queryRef.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function onKeyDown(e: KeyboardEvent) {
    const key = e.key.toLowerCase();
    if (e.key === "ArrowDown" || (e.ctrlKey && key === "n")) {
      setSelected(moveSelection(selected, 1, results.length));
    } else if (e.key === "ArrowUp" || (e.ctrlKey && key === "p")) {
      setSelected(moveSelection(selected, -1, results.length));
    } else if (e.key === "Enter") {
      open(selected);
    } else if (e.key === "Escape") {
      if (query) changeQuery("");
      else void ipc.hidePanel();
    } else if (e.metaKey && key === "q") {
      void ipc.hidePanel();
    } else {
      return;
    }
    e.preventDefault();
  }

  return (
    <div className={styles.panel} onKeyDown={onKeyDown}>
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
        showEmpty={query.trim() !== ""}
        onOpen={open}
      />
      <footer className={styles.footer}>
        <span>
          <kbd>↵</kbd> Open
        </span>
        <span>
          <kbd>esc</kbd> Close
        </span>
      </footer>
    </div>
  );
}
