# QR Code scan

Status: implemented — change/qr-scan

## Requirements

- «Сделай плагин qr code scan. При запуске открывается системная тулза скриншота (части экрана), на
  ней распознается qr. При фейле — тост error. При успехе — тост о том что содержимое скопировано.»

## Behavior

- Plugin **QR Code** with one command, **Scan QR Code** (subtitle "QR Code", built-in QR icon). Works
  from the panel (↵ / click / ⌘1…9) and from its global shortcut, like any command.
- Running it hides the panel and starts the system screenshot selection (`screencapture -i`: drag a
  rectangle, Space switches to window mode, Esc cancels).
- QR codes found in the selection → their text is copied (several codes: one per line) and a success
  toast shows "Copied to clipboard" with the first line of the content. The copy lands in Clipboard
  History like any other.
- No QR code in the selection → failure toast "No QR code found". screencapture/Vision errors →
  failure toast "Could not scan QR code" with the error.
- Esc (selection cancelled) → nothing, no toast.
- No Screen Recording permission → macOS is asked (system dialog the first time) and a failure toast
  says to allow keyflow in Privacy & Security; the selection doesn't start.
- **Toasts** (platform piece, reusable): a dark HUD pill with a green ✓ / red ✕, title and optional
  muted message, bottom-center of the screen under the cursor, over every app and Space,
  click-through, never takes focus; disappears after ~2.2 s; a newer toast replaces the current one.

## Implementation

- `src-tauri/src/plugins/qr.rs` — plugin; `run` checks the permission and spawns a thread that runs
  `/usr/sbin/screencapture -i <tmp>/keyflow-qr-<pid>.png`, decodes, writes the pasteboard (main
  thread, `clipboard::pasteboard::write`), shows the toast; the temp image is deleted.
- `src-tauri/src/vision.rs` — the unsafe Vision boundary: `qr_codes(path)` (`VNDetectBarcodesRequest`
  limited to QR, `VNImageRequestHandler initWithURL`), deduplicated payload strings. Crate
  `objc2-vision`.
- `macos::screen_capture_allowed` — `CGPreflightScreenCaptureAccess || CGRequestScreenCaptureAccess`.
- `src-tauri/src/toast.rs` + window `toast` (`tauri.conf.json`, capability `toast.json`, page
  `toast.html` → `src/toast/`). Set up like the guides window (click-through, `orderFrontRegardless`,
  pop-up menu level, all Spaces). `toast::show(app, kind, title, message)` from any thread; a hide
  timer only hides if its toast is still the latest; after hiding the view is cleared (`null`) so the
  next toast doesn't flash the old frame.

## Decisions

- Vision over a pure-Rust decoder (`rqrr` + `image`): more robust on real screenshots (small,
  stylized, inverted codes), no image-decoding dependency; one small unsafe module.
- `screencapture -i` (the system tool the user asked for) rather than an own selection overlay.
- Shutter sound kept, like a normal screenshot (user asked; first version used `-x`).
- Cancel is silent — it's the user's choice, not a failure.
- Own toast window instead of macOS notifications: no notification permission, instant, Raycast-like
  HUD.

## Open

Manual checks (not done):

- Scan a QR on screen → success toast with the content; ⌘V pastes it; it appears in Clipboard History.
- Select an area without a QR → "No QR code found" toast. Esc → no toast.
- First run without Screen Recording permission (dev binary and the installed app are granted
  separately) → system dialog + failure toast; after granting (keyflow may need a restart) the scan
  works.
- Toast shows on the screen with the cursor, over a full-screen app, doesn't steal focus, fades out.
