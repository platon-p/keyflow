import { useEffect, useState } from "react";
import { appIcon, loadedIcon } from "./ipc";

/**
 * The icon for `path` (see `appIcon`). An already loaded icon is returned on the first render, so
 * remounting many rows (unfolding a list, re-running a search) costs no extra render per row.
 */
export function useIcon(path: string | undefined): string | undefined {
  const [fetched, setFetched] = useState<{ path: string; url: string } | null>(null);

  useEffect(() => {
    if (!path || loadedIcon(path)) return;
    let cancelled = false;
    appIcon(path)
      .then((url) => {
        if (!cancelled) setFetched({ path, url });
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [path]);

  if (!path) return undefined;
  return loadedIcon(path) ?? (fetched?.path === path ? fetched.url : undefined);
}
