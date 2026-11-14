import { useEffect, useState } from "react";
import { appIcon, clipboardFavicon, loadedIcon } from "./ipc";

/**
 * The icon for `path` (see `appIcon`). An already loaded icon is returned on the first render, so
 * remounting many rows (unfolding a list, re-running a search) costs no extra render per row.
 */
/**
 * macOS app icons leave a margin around their body (824 of 1024 px). Our own icons are drawn edge
 * to edge on a 64-unit canvas, so they get the same margin to look as big as app icons.
 */
const INSET_VIEWBOX = (() => {
  const size = 64 / (824 / 1024);
  const offset = (size - 64) / 2;
  return `${-offset} ${-offset} ${size} ${size}`;
})();

/** Icons drawn here instead of taken from a bundle (`builtin:<name>` keys). */
const BUILTIN: Record<string, string> = {
  quit: svg(
    `<rect width="64" height="64" rx="14" fill="#d94b48"/>
     <path d="M32 13v19M22 19a17 17 0 1 0 20 0" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round"/>`,
  ),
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
  qrcode: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#5e5ce6"/><stop offset="1" stop-color="#3a37c4"/>
     </linearGradient></defs>
     <g fill="none" stroke="#fff" stroke-width="3">
       <rect x="14.5" y="14.5" width="13" height="13" rx="2"/>
       <rect x="36.5" y="14.5" width="13" height="13" rx="2"/>
       <rect x="14.5" y="36.5" width="13" height="13" rx="2"/>
     </g>
     <g fill="#fff">
       <rect x="19" y="19" width="4" height="4"/><rect x="41" y="19" width="4" height="4"/>
       <rect x="19" y="41" width="4" height="4"/><rect x="36" y="36" width="5" height="5"/>
       <rect x="45" y="36" width="5" height="5"/><rect x="40.5" y="40.5" width="5" height="5"/>
       <rect x="36" y="45" width="5" height="5"/><rect x="45" y="45" width="5" height="5"/>
     </g>`,
  ),
  imagesearch: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#4cd080"/><stop offset="1" stop-color="#1f9d55"/>
     </linearGradient></defs>
     <rect x="13" y="16" width="38" height="32" rx="4" fill="none" stroke="#fff" stroke-width="3"/>
     <circle cx="41" cy="26" r="4" fill="#fff"/>
     <path d="M16 44 L27 32 L35 40 L40 35 L49 44 Z" fill="#fff"/>`,
  ),
  emoji: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#ffd60a"/><stop offset="1" stop-color="#ff9f0a"/>
     </linearGradient></defs>
     <circle cx="32" cy="32" r="19" fill="#fff"/>
     <g fill="#ff9f0a">
       <circle cx="25" cy="28" r="2.8"/><circle cx="39" cy="28" r="2.8"/>
     </g>
     <path d="M23 36.5c2 4 5.4 6 9 6s7-2 9-6" fill="none" stroke="#ff9f0a" stroke-width="3" stroke-linecap="round"/>`,
  ),
  calculator: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#8e8e93"/><stop offset="1" stop-color="#5a5a5f"/>
     </linearGradient></defs>
     <rect x="16" y="12" width="32" height="40" rx="5" fill="#fff"/>
     <rect x="20" y="16" width="24" height="9" rx="2" fill="#5a5a5f"/>
     <g fill="#5a5a5f">
       <circle cx="24" cy="32" r="2.6"/><circle cx="32" cy="32" r="2.6"/><circle cx="40" cy="32" r="2.6"/>
       <circle cx="24" cy="40" r="2.6"/><circle cx="32" cy="40" r="2.6"/><circle cx="40" cy="40" r="2.6"/>
       <circle cx="24" cy="47" r="2.6"/><circle cx="32" cy="47" r="2.6"/>
     </g>
     <circle cx="40" cy="47" r="2.6" fill="#ff9f0a"/>`,
  ),
  "window-center": svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#30d158"/><stop offset="1" stop-color="#248a3d"/>
     </linearGradient></defs>
     <rect x="11" y="15" width="42" height="34" rx="4" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <rect x="22" y="23" width="20" height="18" rx="2" fill="#fff"/>`,
  ),
  "window-maximize": svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#30d158"/><stop offset="1" stop-color="#248a3d"/>
     </linearGradient></defs>
     <rect x="11" y="15" width="42" height="34" rx="4" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <rect x="15" y="19" width="34" height="26" rx="2" fill="#fff"/>`,
  ),
  "window-almost-maximize": svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#30d158"/><stop offset="1" stop-color="#248a3d"/>
     </linearGradient></defs>
     <rect x="11" y="15" width="42" height="34" rx="4" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <rect x="18" y="21.5" width="28" height="21" rx="2" fill="#fff"/>`,
  ),
  "window-next-display": svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#30d158"/><stop offset="1" stop-color="#248a3d"/>
     </linearGradient></defs>
     <rect x="9" y="19" width="20" height="16" rx="2.5" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <rect x="35" y="19" width="20" height="16" rx="2.5" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <path d="M20 46h24m-6-6 6 6-6 6" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`,
  ),
  "window-previous-display": svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#30d158"/><stop offset="1" stop-color="#248a3d"/>
     </linearGradient></defs>
     <rect x="9" y="19" width="20" height="16" rx="2.5" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <rect x="35" y="19" width="20" height="16" rx="2.5" fill="none" stroke="#fff" stroke-width="3" opacity=".55"/>
     <path d="M44 46H20m6-6-6 6 6 6" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>`,
  ),
  link: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#64d2ff"/><stop offset="1" stop-color="#0a84ff"/>
     </linearGradient></defs>
     <g fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round">
       <path d="M29 35a8 8 0 0 0 11.3 0l7-7a8 8 0 0 0-11.3-11.3l-2.5 2.5"/>
       <path d="M35 29a8 8 0 0 0-11.3 0l-7 7a8 8 0 0 0 11.3 11.3l2.5-2.5"/>
     </g>`,
  ),
  note: svg(
    `<rect width="64" height="64" rx="14" fill="url(#g)"/>
     <defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1">
       <stop offset="0" stop-color="#ffe066"/><stop offset="1" stop-color="#ffc300"/>
     </linearGradient></defs>
     <rect x="16" y="12" width="32" height="40" rx="4" fill="#fff"/>
     <rect x="22" y="21" width="20" height="3" rx="1.5" fill="#d9a400"/>
     <rect x="22" y="29" width="20" height="3" rx="1.5" fill="#d9a400" opacity=".55"/>
     <rect x="22" y="37" width="20" height="3" rx="1.5" fill="#d9a400" opacity=".55"/>
     <rect x="22" y="45" width="12" height="3" rx="1.5" fill="#d9a400" opacity=".55"/>`,
  ),
};

/** `favicon:<url>` keys: the site's icon, else the generic link icon. */
const FAVICON = "favicon:";

function load(path: string): Promise<string> {
  if (!path.startsWith(FAVICON)) return appIcon(path);
  return clipboardFavicon(path.slice(FAVICON.length)).then(insetImage, () => BUILTIN.link ?? "");
}

function svg(body: string): string {
  const markup = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${INSET_VIEWBOX}">${body}</svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(markup)}`;
}

/** A site icon (data URL) with the app icon margin, rounded like one. */
function insetImage(url: string): string {
  return svg(
    `<clipPath id="c"><rect width="64" height="64" rx="14"/></clipPath>
     <image href="${url}" width="64" height="64" clip-path="url(#c)"/>`,
  );
}

function builtin(path: string | undefined): string | undefined {
  return path?.startsWith("builtin:") ? BUILTIN[path.slice("builtin:".length)] : undefined;
}

export function useIcon(path: string | undefined): string | undefined {
  const [fetched, setFetched] = useState<{ path: string; url: string } | null>(null);

  useEffect(() => {
    if (!path || builtin(path) || loadedIcon(path)) return;
    let cancelled = false;
    load(path)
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
