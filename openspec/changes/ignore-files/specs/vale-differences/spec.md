## ADDED Requirements

### Requirement: Files are ignored by one list

hakkiri SHALL read the files that no rule reads from `ignore`, one list apart from the settings of `files`.
Vale 3.26.0 has no such list.
There a section with an empty `BasedOnStyles` turns the styles off, and a later section can turn them on again.

#### Scenario: A changelog

- **WHEN** a project lints every Markdown file but `CHANGELOG.md`
- **THEN** hakkiri takes `ignore: [CHANGELOG.md]` and rejects `styles: []`, and Vale takes `BasedOnStyles =` under `[CHANGELOG.md]` ([ignore-files 1][ignore-files-1])

#### Scenario: A list that no longer matches

- **WHEN** a pattern of the list decides no file
- **THEN** hakkiri warns with its line, and Vale reports no section that matches nothing ([ignore-files 4][ignore-files-4])

### Requirement: A generated file is left out by its marker

hakkiri SHALL leave out a file whose header comment contains the marker `@generated`, unless `generated` is true.
Vale 3.26.0 reads the file as any other.

#### Scenario: A generated Rust file

- **WHEN** `a.rs` starts with `// @generated` and a later comment contains a match
- **THEN** hakkiri reports nothing, and Vale reports the match ([ignore-files 6][ignore-files-6])

[ignore-files-1]: ../../design.md#1-one-list-under-ignore
[ignore-files-4]: ../../design.md#4-an-unused-pattern
[ignore-files-6]: ../../design.md#6-the-generated-marker
[ignore-files-7]: ../../design.md#7-the-empty-list-goes-away

## MODIFIED Requirements

### Requirement: Rule parameters differ from Vale's in these ways

hakkiri SHALL read a rule's parameters as Vale 3.26.0 does, apart from the scenarios below.

#### Scenario: A parameter in one section

- **WHEN** a section for `*.md` sets `Vale.Repetition[max] = 1` and a `.rs` file runs the rule
- **THEN** hakkiri applies the parameter to the files of the glob that sets it, and Vale applies it to the `.rs` file too ([rule-parameters 2][rule-parameters-2])

#### Scenario: A parameter in two sections

- **WHEN** one section sets `max = 1` and another sets `max = 5` for the same rule
- **THEN** hakkiri gives each glob its own value, and Vale gives `max = 5` to the files of both ([rule-parameters 2][rule-parameters-2])

#### Scenario: An empty styles list

- **WHEN** an empty list of styles follows a glob that set a parameter
- **THEN** hakkiri rejects the config on the line of the empty list, and Vale keeps the parameter for every file ([ignore-files 7][ignore-files-7])

#### Scenario: A parameter Vale takes without a word

- **WHEN** a parameter is for a rule that does not exist, contains no value, sets a negative `max`, or sets a `scope` that is none
- **THEN** hakkiri rejects it with the config file and the line, and Vale takes it with no error ([rule-parameters 4][rule-parameters-4])

#### Scenario: A parameter Vale rejects without a place

- **WHEN** a parameter has a value of the wrong kind, a name the check does not define, or a list
- **THEN** hakkiri rejects it with the config file and the line
- **AND** Vale reports `[internal]`, or its rule file at line 0 or 1, and for a wrong kind cuts the message off after `1 error(s) decoding:` ([rule-parameters 4][rule-parameters-4])

#### Scenario: A flag and a name Vale accepts

- **WHEN** a flag parameter is spelled `YES` or `1`, or a parameter name is written `IGNORECASE`
- **THEN** hakkiri rejects it, since a YAML config writes `true` and `false` and spells a field as the rule file does
- **AND** Vale reads the ini spelling and ignores the case of a name ([rule-parameters 4][rule-parameters-4])

#### Scenario: A rule built from a vocabulary

- **WHEN** a parameter is for `Vale.Terms` or `Vale.Avoid`
- **THEN** hakkiri rejects it, and Vale ignores it ([rule-parameters 5][rule-parameters-5])

[rule-parameters-2]: ../../../archive/2026-11-14-rule-parameters/design.md#2-parameters-apply-per-glob
[rule-parameters-4]: ../../../archive/2026-11-14-rule-parameters/design.md#4-the-parameters-are-laid-over-the-rules-fields-and-the-rules-reader-refuses-them
[rule-parameters-5]: ../../../archive/2026-11-14-rule-parameters/design.md#5-a-rule-built-from-a-vocabulary-takes-no-parameter
