# Spec Delta

## MODIFIED Requirements

### Requirement: Runs as a menu bar utility
keyflow SHALL NOT show a Dock icon or appear in the Cmd+Tab switcher. It SHALL show a menu bar item
whose menu contains "Show keyflow" (with the current hotkey shown), "Settings…" and "Quit keyflow".

#### Scenario: No Dock icon
- **WHEN** keyflow is running
- **THEN** it has no Dock icon and is absent from Cmd+Tab

#### Scenario: Show from the menu
- **WHEN** the user picks "Show keyflow" from the menu bar menu
- **THEN** the launcher panel appears

#### Scenario: Settings from the menu
- **WHEN** the user picks "Settings…" from the menu bar menu
- **THEN** the Settings window appears in front

#### Scenario: Quit from the menu
- **WHEN** the user picks "Quit keyflow"
- **THEN** the process exits and the global hotkey is released
