# Spec Delta

## Purpose

App search lets the user find any installed macOS application by typing a few characters of its
name and launch it, which is the first and most common action a launcher performs.

## ADDED Requirements

### Requirement: Discover installed applications
The system SHALL index `.app` bundles found in `/Applications`, `/System/Applications`,
`/System/Applications/Utilities` and `~/Applications`, including one level of subfolders. Each entry
SHALL use the app's display name and icon.

#### Scenario: System and user apps indexed
- **WHEN** keyflow has started
- **THEN** searching finds apps from `/System/Applications` (e.g. Safari or Notes), from `/Applications`, and from `~/Applications`

#### Scenario: Apps in subfolders
- **WHEN** an app is located at `/Applications/Utilities/Foo.app` or `/Applications/Vendor/Foo.app`
- **THEN** it appears in search results

#### Scenario: Display name over file name
- **WHEN** an app bundle's display name differs from its file name
- **THEN** the result shows the display name

### Requirement: Index stays current
The system SHALL reflect apps installed or removed while it is running, no later than the next time
the panel is shown after the change.

#### Scenario: App installed while running
- **WHEN** a new app is copied into `/Applications` while keyflow is running
- **AND** the user shows the panel and types its name
- **THEN** the new app appears in results

#### Scenario: App removed while running
- **WHEN** an indexed app is deleted
- **AND** the user shows the panel and searches for it
- **THEN** it no longer appears

### Requirement: Fuzzy matching
Results SHALL include every app whose name matches the query as a case-insensitive subsequence,
ordered best match first. Prefix and word-start matches SHALL rank above scattered matches. Ties
SHALL be broken by shorter name, then alphabetically. At most 50 results SHALL be shown.

#### Scenario: Subsequence match
- **WHEN** the user types "vsc"
- **AND** "Visual Studio Code" is installed
- **THEN** "Visual Studio Code" is in the results

#### Scenario: Prefix ranks first
- **WHEN** the user types "term"
- **AND** both "Terminal" and an app named "Alternative Remote" are installed
- **THEN** "Terminal" is ranked above "Alternative Remote"

#### Scenario: No match
- **WHEN** the query matches no app
- **THEN** the result list is empty and the panel shows a "No results" message

### Requirement: Empty query shows all apps
With an empty query the system SHALL list installed apps alphabetically.

#### Scenario: Panel just opened
- **WHEN** the panel is shown and nothing has been typed
- **THEN** apps are listed in alphabetical order

### Requirement: Search is responsive
Results for a keystroke SHALL be displayed within 16 ms of input for an index of up to 1,000 apps,
and typing SHALL never be blocked by search or indexing.

#### Scenario: Typing during indexing
- **WHEN** the index is still being built
- **AND** the user types
- **THEN** the characters appear immediately and results update once available

### Requirement: Launch an application
The primary action of an app result SHALL open that app; if it is already running, the system SHALL
bring it to the front.

#### Scenario: Launch a closed app
- **WHEN** the user selects "Calculator" (not running) and presses Enter
- **THEN** Calculator launches and becomes frontmost

#### Scenario: Focus a running app
- **WHEN** the user selects an app that is already running and presses Enter
- **THEN** that app becomes frontmost and no second instance starts

#### Scenario: App no longer exists
- **WHEN** the selected app was deleted after the index was built and the user presses Enter
- **THEN** the panel stays visible and shows an error that the app could not be opened
