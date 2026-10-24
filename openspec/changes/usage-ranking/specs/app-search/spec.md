# Spec Delta

## MODIFIED Requirements

### Requirement: Fuzzy matching
Results SHALL include every app whose name matches the query as a case-insensitive subsequence. They
SHALL be ordered by match quality boosted by the app's frecency; the boost SHALL be bounded so that it
reorders comparable matches but never lifts a scattered match above a prefix or word-start match of
another app. Ties SHALL be broken by shorter name, then alphabetically. At most 50 results SHALL be
shown.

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

#### Scenario: Frequently used app wins among similar matches
- **WHEN** "Notes" and "Notion" are installed and the user has opened Notion from keyflow many times and Notes never
- **AND** the user types "no"
- **THEN** "Notion" is ranked above "Notes"

#### Scenario: Usage does not beat a clearly better match
- **WHEN** the user has opened "Alternative Remote" from keyflow many times and "Terminal" never
- **AND** the user types "term"
- **THEN** "Terminal" is still ranked above "Alternative Remote"

### Requirement: Empty query shows all apps
With an empty query the system SHALL list apps with usage history first, most frecent first, followed
by all other installed apps alphabetically.

#### Scenario: Panel just opened
- **WHEN** the panel is shown and nothing has been typed
- **AND** the user has opened Safari and Terminal from keyflow, Terminal more often and more recently
- **THEN** Terminal is first, Safari second, and the remaining apps follow in alphabetical order

#### Scenario: No history yet
- **WHEN** keyflow has never launched an app
- **THEN** the empty-query list is alphabetical

## ADDED Requirements

### Requirement: Usage is recorded locally
Each successful launch from keyflow SHALL update that app's usage (count and last-use time) and persist
it on the device, so the ordering survives restarts. Usage SHALL decay over time, and entries for apps
that no longer exist or were not used for 90 days SHALL be discarded. Usage data SHALL NOT be sent
anywhere.

#### Scenario: Ordering survives restart
- **WHEN** the user opened Terminal from keyflow several times, quit keyflow and started it again
- **THEN** Terminal still ranks first for an empty query

#### Scenario: Failed launch is not counted
- **WHEN** the selected app no longer exists and the launch fails
- **THEN** its usage is not increased

#### Scenario: Recent use outweighs old use
- **WHEN** app A was opened 20 times two months ago and app B 5 times today
- **THEN** B ranks above A for an empty query

#### Scenario: Stale entries dropped
- **WHEN** an app with usage history was uninstalled or not opened for more than 90 days
- **THEN** it no longer has usage history
