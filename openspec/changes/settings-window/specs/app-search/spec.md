# Spec Delta

## ADDED Requirements

### Requirement: Hidden apps are excluded
Apps the user marked as hidden in settings SHALL NOT appear in results, for any query including the
empty one. Hiding SHALL NOT affect discovery: hidden apps still appear in the settings app list.

#### Scenario: Hidden app not found
- **WHEN** "Chess" is hidden in settings and the user types "chess"
- **THEN** the result list is empty and shows "No results"

#### Scenario: Hidden app absent from the empty query
- **WHEN** "Chess" is hidden and the panel shows the empty-query list
- **THEN** "Chess" is not in it
