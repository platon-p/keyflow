# Spec Delta

## Purpose

The launcher panel is keyflow's primary surface: a floating, keyboard-driven window summoned by a
global hotkey, where the user types a query and acts on results without touching the mouse.

## ADDED Requirements

### Requirement: Global hotkey toggles the panel
The system SHALL register Option+Space as a system-wide hotkey. Pressing it SHALL show the panel when
hidden and hide it when visible, regardless of which application is frontmost.

#### Scenario: Show from another app
- **WHEN** the panel is hidden and another application is frontmost
- **AND** the user presses Option+Space
- **THEN** the panel appears centered horizontally in the upper third of the screen that holds the mouse cursor
- **AND** the search field has keyboard focus

#### Scenario: Hide when visible
- **WHEN** the panel is visible
- **AND** the user presses Option+Space
- **THEN** the panel hides

#### Scenario: Hotkey already taken
- **WHEN** Option+Space cannot be registered because another app owns it
- **THEN** keyflow keeps running, the panel stays reachable from the menu bar item, and the menu bar menu shows that the hotkey is unavailable

### Requirement: Panel appears quickly
The panel SHALL become visible within 100 ms of the hotkey press on a warm app (after first launch).

#### Scenario: Warm show latency
- **WHEN** keyflow has been running and the panel was shown at least once
- **AND** the user presses the hotkey
- **THEN** the panel is visible and accepting input within 100 ms

### Requirement: Panel does not disturb the frontmost app
Showing the panel SHALL NOT activate keyflow as the frontmost application or switch Spaces; the
previously frontmost app SHALL remain active underneath. The panel SHALL appear over full-screen apps.

#### Scenario: Frontmost app stays active
- **WHEN** a text editor is frontmost and the user shows the panel
- **THEN** the editor remains the active application in the menu bar
- **AND** after the panel hides, keystrokes go to the editor again without clicking

#### Scenario: Over a full-screen app
- **WHEN** a full-screen app is in front and the user presses the hotkey
- **THEN** the panel appears on top of that app on the current Space

### Requirement: Panel hides when it loses focus
The panel SHALL hide when the user clicks outside it or another window becomes key.

#### Scenario: Click outside
- **WHEN** the panel is visible and the user clicks another window
- **THEN** the panel hides

### Requirement: Query resets between sessions
Each time the panel is shown, the search field SHALL be empty and the result list SHALL show the
empty-query state.

#### Scenario: Reopen after a search
- **WHEN** the user typed a query, hid the panel, and shows it again
- **THEN** the search field is empty

### Requirement: Keyboard navigation of results
The first result SHALL be selected after every query change. ↓ and Ctrl+N SHALL move the selection
down, ↑ and Ctrl+P up, without wrapping. The selected row SHALL always be scrolled into view.

#### Scenario: Move selection
- **WHEN** results are listed and the first is selected
- **AND** the user presses ↓ twice
- **THEN** the third result is selected

#### Scenario: Emacs-style keys
- **WHEN** the second result is selected
- **AND** the user presses Ctrl+P
- **THEN** the first result is selected

#### Scenario: No wrap at edges
- **WHEN** the last result is selected and the user presses ↓
- **THEN** the last result stays selected

### Requirement: Enter acts on the selection
Pressing Enter SHALL perform the selected result's primary action and hide the panel. With no
results, Enter SHALL do nothing.

#### Scenario: Launch selected
- **WHEN** a result is selected and the user presses Enter
- **THEN** its action runs and the panel hides

#### Scenario: Nothing to act on
- **WHEN** the result list is empty and the user presses Enter
- **THEN** nothing happens and the panel stays visible

### Requirement: Escape clears then hides
Pressing Esc SHALL clear a non-empty query; pressing Esc with an empty query SHALL hide the panel.

#### Scenario: Clear query
- **WHEN** the query is "saf" and the user presses Esc
- **THEN** the query becomes empty and the panel stays visible

#### Scenario: Hide on empty query
- **WHEN** the query is empty and the user presses Esc
- **THEN** the panel hides

### Requirement: Quick open by number
Cmd+1 … Cmd+9 SHALL perform the primary action of the 1st … 9th result currently visible in the list
(counting from the topmost visible row) and hide the panel. A number with no corresponding visible
row SHALL do nothing.

#### Scenario: Open the third visible result
- **WHEN** results are listed and the list is scrolled to the top
- **AND** the user presses Cmd+3
- **THEN** the third result's action runs and the panel hides

#### Scenario: Numbers follow scrolling
- **WHEN** the list is scrolled so that the 5th result is the topmost visible row
- **AND** the user presses Cmd+1
- **THEN** the 5th result's action runs

#### Scenario: Number beyond the list
- **WHEN** two results are listed and the user presses Cmd+5
- **THEN** nothing happens and the panel stays visible

### Requirement: Number hints while holding Cmd
When Cmd has been held for 100 ms, each of the first nine visible rows SHALL show its number in a small
square on its right edge. Hints SHALL disappear as soon as Cmd is released or the panel loses focus.

#### Scenario: Hints after a short hold
- **WHEN** the user presses and holds Cmd for at least 100 ms
- **THEN** visible rows show 1, 2, 3, … on their right

#### Scenario: Quick Cmd shortcut shows no hints
- **WHEN** the user presses Cmd+A and releases within 100 ms
- **THEN** no number hints appear

#### Scenario: Release hides hints
- **WHEN** hints are shown and the user releases Cmd
- **THEN** the hints disappear

### Requirement: Cmd+W hides the panel
Pressing Cmd+W while the panel is visible SHALL hide it, like closing a window.

#### Scenario: Close with Cmd+W
- **WHEN** the panel is visible and the user presses Cmd+W
- **THEN** the panel hides and keyflow keeps running
