# Image search

Status: implemented — change/image-search

## Requirements

- «можно ли сделать поиск по картинке? например запускаю команду, она открываю скришотилку а потом
  google image search»
- «ладно давай пока только yandex и только из буфера обмена»

## Behavior

- Plugin **Image Search** with one command, **Search Clipboard Image with Yandex** (subtitle
  "Image Search"). Works from the panel and from its global shortcut, like any command.
- Running it hides the panel, takes the image currently on the pasteboard (image data, or a copied
  image file from Finder), uploads it to Yandex Images and opens the results page in the default
  browser.
- No image on the pasteboard → failure toast "No image in clipboard". Upload/network error → failure
  toast "Image search failed" with the error.

## Implementation

- `src-tauri/plugins/image-search/` (crate `keyflow-image-search`, `ImageSearchPlugin`, command key
  `yandex`, icon `builtin:imagesearch`). `run` spawns a thread: reads the pasteboard image on the main
  thread (`pasteboard::image`), uploads it (`http::post`, multipart field `upfile`), parses the JSON
  (`results_url`, pure, unit-tested), opens the results page (`macos::open_url`). Errors → toast.
- `keyflow-macos` `pasteboard::image()` → `Image::Files(paths)` or `Image::Png(bytes)`; shares
  `file_paths` / `png_image` helpers with `read()`.
- `keyflow-macos` `http::post` (NSURLSession POST) next to `http::get`; both use the private `send`.
- `src/lib/useIcon.ts` — new built-in `imagesearch` icon (green frame with a picture).
- Registered in `src-tauri/Cargo.toml` (workspace + app deps) and `src-tauri/src/plugins/mod.rs`.

## Decisions

- Yandex response format differs from the first assumption: `blocks[0].params` has **no `url`**;
  it has `cbirId` (e.g. `1534468/dqG_wBtf…`) and `originalImageUrl`. Verified with curl (2026-10-30
  test, JPEG/PNG/GIF all 200 with `cbirId`). The results page is
  `https://yandex.ru/images/search?rpt=imageview&cbir_id=<cbirId, percent-encoded>` (also
  `&url=<originalImageUrl>` loads; the `cbir_id` form is used). `params.url` is still accepted if
  Yandex sends it. A bad file also returns 200 with no `cbirId` → failure toast "Image search failed"
  ("Yandex did not return a results link").
- Copied files: png, jpg/jpeg, gif, webp by extension (the first image file in the copy wins).
  Other formats (HEIC, TIFF files) are "No image in clipboard". webp is not verified against Yandex.
- Image data (not files) is sent as PNG (TIFF converted, as Clipboard History does). Max 20 MB.
- Icon: no existing built-in fits, so a new `imagesearch` one was added (not QR's).
- Upload from Rust, not via the browser: Google/Yandex need the image uploaded, a URL alone isn't
  enough. The Yandex upload endpoint is not a public API and may change.
- Later (agreed design, not built): Search Screenshot command; Google Lens as ↵ and Yandex as ⌘↵
  actions; Clipboard History ⌘K actions on image items.

## Open

- Manual checks: copy an image (browser "Copy image", screenshot to clipboard ⌃⇧⌘4, a .png file in
  Finder) → Yandex results open; copy text → "No image in clipboard" toast.
