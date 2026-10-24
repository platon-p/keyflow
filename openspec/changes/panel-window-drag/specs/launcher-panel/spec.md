# Spec Delta

## MODIFIED Requirements

### Requirement: Global hotkey toggles the panel
The system SHALL register Option+Space as a system-wide hotkey. Pressing it SHALL show the panel when
hidden and hide it when visible, regardless of which application is frontmost.

#### Scenario: Show from another app
- **WHEN** the panel is hidden and another application is frontmost
- **AND** the user presses Option+Space
- **THEN** the panel appears on the screen that holds the mouse cursor, at the position saved for that screen, or — if none is saved — centered horizontally with its top edge at 20% of the screen height
- **AND** the search field has keyboard focus

#### Scenario: Hide when visible
- **WHEN** the panel is visible
- **AND** the user presses Option+Space
- **THEN** the panel hides

#### Scenario: Hotkey already taken
- **WHEN** Option+Space cannot be registered because another app owns it
- **THEN** keyflow keeps running, the panel stays reachable from the menu bar item, and the menu bar menu shows that the hotkey is unavailable

## ADDED Requirements

### Requirement: Search text is selectable
Text in the search field SHALL be selectable with the mouse and keyboard and copyable with Cmd+C.

#### Scenario: Select with the mouse
- **WHEN** the query is "safari" and the user drags across it with the mouse
- **THEN** the dragged-over text is selected and the panel does not move

### Requirement: Panel can be moved by dragging
Pressing the mouse on any part of the panel other than the search field or a result row and dragging
SHALL move the panel with the pointer. Dragging SHALL NOT hide the panel or take focus from the
search field.

#### Scenario: Drag by the footer
- **WHEN** the user presses on the footer and drags 200 pt to the left
- **THEN** the panel moves 200 pt to the left and stays visible with the search field focused

#### Scenario: Drag to another screen
- **WHEN** the user drags the panel onto a second screen
- **THEN** the panel follows the pointer onto that screen

### Requirement: Alignment guides while dragging
While the panel is being dragged, the screen under the pointer SHALL show three dashed guides: two
vertical lines at the left and right edges the panel has when centered horizontally, and one
horizontal line at the default top edge (20% of screen height). Guides SHALL disappear when the drag
ends and SHALL NOT intercept mouse input.

#### Scenario: Guides appear during drag
- **WHEN** the user starts dragging the panel
- **THEN** the two vertical and one horizontal dashed guides appear on that screen

#### Scenario: Guides disappear after drag
- **WHEN** the user releases the mouse
- **THEN** the guides are gone

### Requirement: Panel snaps to guides
When the panel's horizontal position is within 8 pt of centered, it SHALL snap to centered; when its
top edge is within 8 pt of the horizontal guide, it SHALL snap to it. A guide the panel is snapped to
SHALL be visibly highlighted, and snapping onto a guide SHALL give an alignment haptic tick on a Force
Touch trackpad.

#### Scenario: Snap to center
- **WHEN** the user drags the panel so its left edge is 5 pt right of the left guide
- **THEN** the panel's edges sit exactly on both vertical guides and those guides are highlighted

#### Scenario: Haptic tick on snap
- **WHEN** the user drags the panel with a Force Touch trackpad and it snaps onto the top guide
- **THEN** the trackpad gives one alignment tick, and no further tick while it stays snapped

#### Scenario: Free placement away from guides
- **WHEN** the user drags the panel so its top edge is 40 pt below the horizontal guide
- **THEN** the panel stays exactly where it was dragged

### Requirement: Position is remembered relative to the screen
After a drag, the panel's position SHALL be saved independently of screen size — per axis either "on
the guide" (when snapped) or as a proportion of the free space — and reused every time the panel is
shown, on whichever screen it opens, including after keyflow restarts. The panel SHALL therefore appear
in the same visual spot on screens of different resolutions and SHALL always be fully on screen.

#### Scenario: Reopen after moving
- **WHEN** the user drags the panel to the lower left, hides it, and shows it again on the same screen
- **THEN** it appears at the lower-left position

#### Scenario: Survives restart
- **WHEN** the user moved the panel, quits keyflow and starts it again
- **THEN** the panel appears at the moved position

#### Scenario: Same visual spot on a screen with another resolution
- **WHEN** the user dragged the panel into the lower-left corner of the laptop screen
- **AND** shows it on an external screen with a different resolution
- **THEN** it appears in the lower-left corner of the external screen

#### Scenario: Snapped position stays snapped
- **WHEN** the panel was dropped snapped to the center guides
- **AND** is shown on a screen of another size
- **THEN** it is exactly centered horizontally there too

### Requirement: Double-click resets the position
Double-clicking the window surface SHALL move the panel to the default position on its current screen
and forget the saved position.

#### Scenario: Reset
- **WHEN** the panel was moved and the user double-clicks the footer
- **THEN** the panel moves to the default position and appears there on the next show
