# Installation

keyflow is a macOS menu bar application. These instructions build and install it from source.
Run the commands from the repository root.

## Prerequisites

- macOS with Xcode Command Line Tools (`xcode-select --install`).
- Rust stable with Cargo.
- Node.js 22.12 or newer.
- pnpm.

Check that the tools are available:

```sh
node --version
pnpm --version
rustc --version
cargo --version
xcode-select -p
```

If your shell selects an older Node.js installation, switch to a supported version before continuing.
On Apple Silicon, if a newer Node.js is already installed through Homebrew, you can use:

```sh
export PATH=/opt/homebrew/bin:$PATH
```

## Build and install

Use the latest accepted code on `main`. Install dependencies, run the checks and build the application:

```sh
scripts/bootstrap
pnpm check
pnpm tauri build
```

The application bundle is created at `src-tauri/target/release/bundle/macos/keyflow.app` with the
default Cargo target directory. `pnpm build` alone builds only the web frontend.

Quit any running keyflow instance through its menu bar menu, then copy the bundle to Applications:

```sh
ditto src-tauri/target/release/bundle/macos/keyflow.app /Applications/keyflow.app
open /Applications/keyflow.app
```

For future updates, repeat these steps and replace the existing application when copying. Settings
and history are stored separately from the application bundle.

## First launch

keyflow appears in the menu bar and has no Dock icon. The initial launcher shortcut is **⌥Space**.
Change it in **Settings → General** if it conflicts with another app. Existing installations keep
their saved shortcut.

macOS permissions are requested when a feature needs them:

- **Accessibility** for clipboard paste and window management.
- **Screen Recording** for screen capture, such as scanning a QR code on screen.

Grant requested access in **System Settings → Privacy & Security**. Restart keyflow if a permission
does not take effect immediately. Development and installed builds may need separate permissions.

## Development

Quit the installed application before starting a development build:

```sh
scripts/bootstrap
pnpm dev
```

Only one keyflow instance can run at a time. Starting another instance brings up the existing one.
Stop the development process with `Ctrl+C` before launching the installed application again.

Optional overrides:

```sh
KEYFLOW_DEV_PORT=1430 pnpm dev
KEYFLOW_HOTKEY=ctrl+alt+space pnpm dev
```

The default development port is `1420`. A different port avoids Vite port conflicts; it does not
allow multiple keyflow instances. `KEYFLOW_HOTKEY` overrides the saved shortcut and locks the
shortcut recorder until the app is restarted without that variable.

When running from a terminal, macOS can attribute screen capture permission to the terminal app.
For permission testing, prefer the installed `.app` launched with `open`.

## Application data

Settings and history live in:

```text
~/Library/Application Support/com.keyflow.app/
```

Development and release builds share this directory. Replacing the application preserves it.
Avoid running older builds against data that a newer build has migrated.
