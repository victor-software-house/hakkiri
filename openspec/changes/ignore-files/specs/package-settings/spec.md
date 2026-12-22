## MODIFIED Requirements

### Requirement: A package's settings do not set the run options

A package's settings file SHALL NOT contain `fail_level`, `gitignore`, `on_unmatched`, `ignore`, `on_unused_ignore`, `on_missing_reason` or `generated`.
A file that does SHALL be an error that gives the key, its line and the package.

#### Scenario: A package sets all three

- **WHEN** a package's `.config/hakkiri.yaml` contains `gitignore: false` on line 2, `fail_level: warning` on line 3 and `on_unmatched: error` on line 4
- **THEN** hakkiri reports an error for each, such as `pkg/.config/hakkiri.yaml: line 2: gitignore: belongs to the project's config`, and exits 2

#### Scenario: A package ignores a file

- **WHEN** a package's file contains `ignore: [CHANGELOG.md]` on line 2
- **THEN** hakkiri reports `pkg/.config/hakkiri.yaml: line 2: ignore: belongs to the project's config` and exits 2
