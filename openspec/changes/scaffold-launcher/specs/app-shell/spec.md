# Spec Delta

## Purpose

The app shell defines how keyflow lives on macOS: a lightweight background utility that stays out
of the Dock and the app switcher, is reachable from the menu bar, and runs as a single instance.

## ADDED Requirements

### Requirement: Runs as a menu bar utility
keyflow SHALL NOT show a Dock icon or appear in the Cmd+Tab switcher. It SHALL show a menu bar item
whose menu contains "Show keyflow" (with the hotkey shown) and "Quit keyflow".

#### Scenario: No Dock icon
- **WHEN** keyflow is running
- **THEN** it has no Dock icon and is absent from Cmd+Tab

#### Scenario: Show from the menu
- **WHEN** the user picks "Show keyflow" from the menu bar menu
- **THEN** the launcher panel appears

#### Scenario: Quit from the menu
- **WHEN** the user picks "Quit keyflow"
- **THEN** the process exits and the global hotkey is released

### Requirement: Starts hidden
On launch keyflow SHALL start with the panel hidden and the hotkey registered.

#### Scenario: Fresh launch
- **WHEN** the user opens keyflow
- **THEN** no window appears, the menu bar item is present, and the hotkey shows the panel

### Requirement: Single instance
Only one keyflow process SHALL run at a time. Launching keyflow again SHALL show the panel of the
running instance instead of starting a second one.

#### Scenario: Second launch
- **WHEN** keyflow is running and the user opens it again from Finder
- **THEN** no second process stays running and the existing panel is shown

### Requirement: Cmd+Q does not quit from the panel
Cmd+Q pressed while the panel is visible SHALL hide the panel rather than terminate keyflow, so the
launcher is not killed by accident.

#### Scenario: Cmd+Q in the panel
- **WHEN** the panel is visible and the user presses Cmd+Q
- **THEN** the panel hides and keyflow keeps running
