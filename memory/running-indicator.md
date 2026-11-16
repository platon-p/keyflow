# Running app indicator

Status: merged

## Requirements

- «Добавь для команд типа приложение индикатор запущенности под иконкой размеры list element и иконки остаются прежними»

## Behavior

- App commands show an indicator under their icon when the application is running.
- The list row and icon retain their existing dimensions.

## Implementation

- Search marks app results using running bundle paths from `NSWorkspace`, matching canonical paths as in app hide. The row places a dot in the existing padding below the icon.
- State refreshes on each search and when the panel is reopened.

## Open

- Manual check: running and stopped apps, reopening after a state change, icon and row dimensions, light and dark appearance.
