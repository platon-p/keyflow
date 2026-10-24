# Spec Delta

## Purpose

The settings capability lets the user adjust keyflow — currently its global hotkey and which apps
appear in results — in a dedicated window, with changes applied immediately and kept across restarts.

## ADDED Requirements

### Requirement: Settings window
keyflow SHALL provide a single Settings window, separate from the launcher panel, opened from the menu
bar item "Settings…" or with Cmd+, while the panel is visible. Opening it SHALL hide the panel, bring
the window to the front with keyboard focus and show the General section. If it is already open, it
SHALL be brought to the front instead of opening a second one. Cmd+W SHALL close it.

#### Scenario: Open from the menu bar
- **WHEN** the user picks "Settings…" in the menu bar menu
- **THEN** the Settings window appears in front, focused, showing General

#### Scenario: Open from the panel
- **WHEN** the panel is visible and the user presses Cmd+,
- **THEN** the panel hides and the Settings window appears in front

#### Scenario: Already open
- **WHEN** the Settings window is open behind other windows and the user opens settings again
- **THEN** the same window comes to the front and no second window appears

#### Scenario: Close
- **WHEN** the Settings window is focused and the user presses Cmd+W
- **THEN** it closes and keyflow keeps running in the menu bar

### Requirement: Sections
The Settings window SHALL have a sidebar with two sections, General and Apps, switchable by click and
by Cmd+1 / Cmd+2.

#### Scenario: Switch to Apps
- **WHEN** General is shown and the user presses Cmd+2
- **THEN** the Apps section is shown

### Requirement: Record a new hotkey
General SHALL show the current hotkey. Clicking it SHALL start recording: the next key combination with
at least one of Cmd, Option, Control (Shift alone is not enough), or a function key alone, SHALL become
the hotkey immediately, and the menu bar item SHALL show it. Esc SHALL cancel recording and keep the
previous hotkey. While recording, the current hotkey SHALL NOT toggle the panel.

#### Scenario: Record Control+Space
- **WHEN** the user clicks the hotkey field and presses Control+Space
- **THEN** the field shows ⌃Space, Control+Space toggles the panel from any app, and Option+Space no longer does

#### Scenario: Plain key rejected
- **WHEN** the user is recording and presses "K" without modifiers
- **THEN** recording continues and a hint says a modifier is required

#### Scenario: Cancel
- **WHEN** the user is recording and presses Esc
- **THEN** recording stops and the previous hotkey stays active

#### Scenario: Combination cannot be registered
- **WHEN** the recorded combination is rejected by the system
- **THEN** the previous hotkey stays active and the field shows that the combination is unavailable

### Requirement: Reset hotkey
General SHALL offer "Reset to ⌥Space", which restores the default hotkey.

#### Scenario: Reset
- **WHEN** the hotkey is ⌃Space and the user clicks "Reset to ⌥Space"
- **THEN** Option+Space toggles the panel again and the field shows ⌥Space

### Requirement: Choose which apps appear in results
The Apps section SHALL list every installed app alphabetically with its icon, name and a "show in
results" checkbox, and a field that filters the list by name. Toggling a checkbox SHALL take effect
for the next search without restarting. Newly installed apps SHALL be shown in results by default.

#### Scenario: Hide an app
- **WHEN** the user unchecks "Chess" in the Apps section
- **THEN** searching "chess" in the panel no longer returns it

#### Scenario: Show it again
- **WHEN** the user checks "Chess" again
- **THEN** it appears in results again

#### Scenario: Filter the list
- **WHEN** the user types "util" in the Apps filter field
- **THEN** only apps whose names match are listed, with their current checkbox state

### Requirement: Settings persist
The hotkey and the set of hidden apps SHALL be saved locally and restored when keyflow starts. A
missing or unreadable settings file SHALL mean defaults (Option+Space, nothing hidden), never a crash.

#### Scenario: Survives restart
- **WHEN** the user set ⌃Space and hid "Chess", then quit and restarted keyflow
- **THEN** ⌃Space toggles the panel and "Chess" is still hidden
