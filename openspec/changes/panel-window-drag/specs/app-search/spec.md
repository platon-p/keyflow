# Spec Delta

## ADDED Requirements

### Requirement: Drag an app out as a file
Dragging an app result out of the panel SHALL start a system file drag of that app's `.app` bundle,
with its icon as the drag image, so any drop target accepts it as it would from Finder. A press
without movement SHALL keep behaving as a click.

#### Scenario: Drop into the Dock
- **WHEN** the user drags "Calculator" from the results onto the Dock
- **THEN** the Dock adds Calculator as it would when dragged from Finder

#### Scenario: Drop into a terminal
- **WHEN** the user drags an app result into a Terminal window
- **THEN** the app's path is inserted at the prompt

#### Scenario: Click still opens
- **WHEN** the user clicks a result without moving the mouse
- **THEN** the app opens as before
