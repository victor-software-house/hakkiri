# Tasks

Every compile, lint and test step runs in the pull request's CI, not on the authoring machine.

## 1. The list

- [x] 1.1 Read `ignore` as patterns and as mappings, and match it with the gitignore matcher of the `ignore` crate.
  Verify the tests for a pattern, a mapping, the order, a `!` pattern and a folder pass.
- [x] 1.2 Leave an ignored file out of a walk, a given path and a case of `hakkiri test`.
  Verify an ignored file with a more specific glob and a rule level draws no alert.
- [x] 1.3 Send a given file that is ignored through `on_unmatched`.
  Verify the warning and the failure show the pattern.

## 2. The reports

- [x] 2.1 Report each unused pattern with its line under `on_unused_ignore`.
  Verify a full walk reports it, a run on given paths does not, and a pattern for files git ignores gets its own message.
- [x] 2.2 Report each entry with no reason under `on_missing_reason`.
  Verify each of the three words, and that a `!` pattern needs none.

## 3. The marker

- [x] 3.1 Leave out a file whose header comment contains the generated marker.
  Verify it in a Rust, a YAML and a Markdown file, and not in a string or past the header.
- [x] 3.2 Read those files with `generated`, its flag and its variable.
  Verify the order flag, variable, config.

## 4. The old form

- [x] 4.1 Reject `styles: []` in every config file, and remove the code that reads it.
  Verify the error shows the line and the replacement.
- [x] 4.2 Reject the new keys in a package's settings file.
  Verify each key gives its line.

## 5. Documents

- [x] 5.1 Update the instructions, the skill, the README, `AGENTS.md` and the specs.
  Verify `operator_docs` passes and no document or test skips a file with an empty list.
- [x] 5.2 Add a changeset for a breaking patch.
  Verify the version check passes.
