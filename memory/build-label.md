# Build label

Status: merged

## Requirements

- «зафиксируй чтобы агент когда сдает проверять запускал нужный билд»
- «добавь возможность запускать билд с опциональной пометкой в ui; release без пометки; пометка на главной в нижнем баре слева»
- «добавь еще pid (dev) и команду quit keyflow»

## Behavior

- A development build can display an optional label at the left of the main screen's bottom bar.
- Release builds have no label.
- The development footer shows the keyflow process PID, with or without a label.
- The searchable command `Quit keyflow` exits the app.
- Before handing work over for testing, the agent starts the current build and verifies it is running.

## Implementation

`VITE_KEYFLOW_BUILD_LABEL=<label> pnpm dev` passes a label through Vite; the root footer renders it and the process PID only in development. A built-in keyflow plugin exposes the quit command. The APM workflow requires starting and verifying the feature build before handoff.

## Open

- Release appearance has not been manually checked.
