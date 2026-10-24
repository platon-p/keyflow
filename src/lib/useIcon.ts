import { useEffect, useState } from "react";
import { appIcon, loadedIcon } from "./ipc";

/**
 * The icon for `path` (see `appIcon`). An already loaded icon is returned on the first render, so
 * remounting many rows (unfolding a list, re-running a search) costs no extra render per row.
 */
/** Icons drawn here instead of taken from a bundle (`builtin:<name>` keys). */
const BUILTIN: Record<string, string> = {
  clipboard: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#ff8a5c"/><stop offset="1" stop-color="#f2503b"/>
     </linearGradient></defs>
     <rect x="18" y="15" width="28" height="36" rx="4" fill="#fff"/>
     <rect x="25" y="11" width="14" height="8" rx="3" fill="#fff" stroke="#f2503b" stroke-width="2"/>
     <rect x="23" y="26" width="18" height="3" rx="1.5" fill="#f2503b" opacity=".55"/>
     <rect x="23" y="33" width="18" height="3" rx="1.5" fill="#f2503b" opacity=".55"/>
     <rect x="23" y="40" width="11" height="3" rx="1.5" fill="#f2503b" opacity=".55"/>`,
  ),
};

function svg(body: string): string {
  const markup = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${body}</svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(markup)}`;
}

function builtin(path: string | undefined): string | undefined {
  return path?.startsWith("builtin:") ? BUILTIN[path.slice("builtin:".length)] : undefined;
}

export function useIcon(path: string | undefined): string | undefined {
  const [fetched, setFetched] = useState<{ path: string; url: string } | null>(null);

  useEffect(() => {
    if (!path || builtin(path) || loadedIcon(path)) return;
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
  return builtin(path) ?? loadedIcon(path) ?? (fetched?.path === path ? fetched.url : undefined);
}
