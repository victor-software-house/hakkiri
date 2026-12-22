## MODIFIED Requirements

### Requirement: A parameter reaches the files of its glob

A parameter SHALL apply to the files that the glob setting it matches.
The globs that match a file SHALL apply in the order of the settings cascade of `project-config`.
For the same parameter of the same rule, a more specific glob SHALL win.

#### Scenario: A file outside the glob

- **WHEN** `'*.md'` lists `styles: [Vale]` and only `'a.md'` sets `max: 1` for `Vale.Repetition`
- **THEN** `a.md` reports the second repeat of `the the the` and `b.md` reports both

#### Scenario: A more specific glob

- **WHEN** `'a.md'` sets `max: 2` and then `'*.md'` sets `max: 1`
- **THEN** `a.md` reports no repeat of `the the the` and `b.md` reports the second

#### Scenario: An empty styles list

- **WHEN** `'*.md'` lists `styles: [Vale]` and sets `max: 2`, and `'a.md'` has `styles: []`
- **THEN** hakkiri reports an error on the line of the empty list, and drops no parameter

#### Scenario: A package and the project

- **WHEN** a package's settings set `max: 2` for `*.md` and the project sets `max: 1` for `b.md`
- **THEN** `b.md` runs with `max` 1 and `a.md` with `max` 2
