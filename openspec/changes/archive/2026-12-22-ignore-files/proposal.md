# Proposal

Queue row: `HKR-083` in [tasks.yaml][ledger].

## Motivation

A project skips a file with an empty list, such as `CHANGELOG.md: {styles: []}` under `files`.
That entry is a setting with a rank, and no skip.
A more specific glob, or a rule level under another glob, turns the file back on.

The entry gives no reason, and nothing reports one that matches no file.
A glob written for generated files can also skip a hand-written file beside them, and nobody sees it.

Other linters keep the skipped files in one list, apart from the rule settings.
ESLint has [`globalIgnores`][eslint-ignore], and oxlint has [`ignorePatterns`][oxlint-ignore].
The operator decided on 2026-12-22 that hakkiri follows them, with the key `ignore` and no compatibility with the old form.

## Changes

- The project config takes `ignore`, one ordered list of gitignore patterns.
  An entry is a pattern, or a mapping with `paths` and `reason`.
- A file the list ignores is never linted, whatever `files` contains.
  A given file that is ignored follows `on_unmatched`, with a message that shows the pattern.
- `on_unused_ignore` reports each pattern that decided no file in a walk of the whole project.
- `on_missing_reason` reports each entry with no `reason`.
- A file whose header comment contains the marker `@generated` is not linted, unless `generated` is true.
- Each of the three options has a flag and a variable, as `on_unmatched` has.
- **Breaking**: `styles: []` is an error on its line, and the message gives the replacement.

## Capabilities

### Modified Capabilities

- `project-config`: the keys `ignore`, `on_unused_ignore`, `on_missing_reason` and `generated`, and the end of the empty `styles` list.
- `check-command`: what a run does with an ignored file, an unused pattern and a generated file.
- `package-settings`: a package may not set the new keys.
- `rule-parameters`: no list of styles drops a parameter.
- `vale-differences`: one list where Vale has a section with no styles, and the generated marker.

## Impact

- Changed: `src/config.rs`, `src/cli.rs`, `src/files.rs`, `src/run.rs`, `src/report.rs`, `src/suite.rs`.
- New: `src/config/ignored.rs`, `src/config/options.rs`, `src/files/header.rs`.
- No new dependency: the `ignore` crate already walks the folders.
- The config of this repository comes from the shared template, and its lint task runs a released hakkiri.
  So that file moves to `ignore` with the template release that pins the new version.

[ledger]: ../../../../tasks.yaml
[eslint-ignore]: https://eslint.org/docs/latest/use/configure/ignore
[oxlint-ignore]: https://oxc.rs/docs/guide/usage/linter/ignore-files.html
