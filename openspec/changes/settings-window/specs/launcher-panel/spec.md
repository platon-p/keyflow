# Spec Delta

## MODIFIED Requirements

### Requirement: Global hotkey toggles the panel
The system SHALL register the hotkey configured in settings (default Option+Space) as a system-wide
hotkey. Pressing it SHALL show the panel when hidden and hide it when visible, regardless of which
application is frontmost.

#### Scenario: Show from another app
- **WHEN** the panel is hidden and another application is frontmost
- **AND** the user presses the configured hotkey
- **THEN** the panel appears centered horizontally in the upper third of the screen that holds the mouse cursor
- **AND** the search field has keyboard focus

#### Scenario: Hide when visible
- **WHEN** the panel is visible
- **AND** the user presses the configured hotkey
- **THEN** the panel hides

#### Scenario: Hotkey already taken
- **WHEN** the configured hotkey cannot be registered because another app owns it
- **THEN** keyflow keeps running, the panel stays reachable from the menu bar item, and the menu bar menu shows that the hotkey is unavailable

## ADDED Requirements

### Requirement: Cmd+comma opens settings
Pressing Cmd+, while the panel is visible SHALL hide the panel and open the Settings window.

#### Scenario: Open settings from the panel
- **WHEN** the panel is visible and the user presses Cmd+,
- **THEN** the panel hides and the Settings window is in front
