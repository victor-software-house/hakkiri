## ADDED Requirements

### Requirement: ignore lists the files no rule reads

`ignore` SHALL be one ordered list of the project's config.
An entry SHALL be a pattern, or a mapping with `paths` and an optional `reason`.
`paths` SHALL be one pattern or a list of them, and `reason` SHALL be text.
Any other key or value SHALL be an error that shows its line.

A file the list ignores SHALL NOT be linted, whatever the globs of `files` set for it.

#### Scenario: A pattern and a mapping

- **WHEN** `ignore` contains `CHANGELOG.md` and then `{paths: [vendor/**, NOTICE.md], reason: Third-party text.}`
- **THEN** hakkiri lints none of `CHANGELOG.md`, `vendor/a.md` and `NOTICE.md`, and lints `README.md`

#### Scenario: A more specific glob and a rule level

- **WHEN** `ignore` contains `docs/**`, and `files` contains `'*.md': {styles: [Team]}` and `'docs/a.md': {Team.Filler: error}`
- **THEN** hakkiri does not lint `docs/a.md`

#### Scenario: An unknown key

- **WHEN** an entry contains `why: Generated.`
- **THEN** hakkiri reports an error that shows `why` and its line, and exits 2

### Requirement: An ignore pattern follows gitignore

A pattern SHALL match as a line of a `.gitignore` file in the project root matches.
The last pattern that matches a path SHALL decide, and a pattern that starts with `!` SHALL take the path back.
A file in an ignored folder SHALL be ignored, whatever pattern matches the file.

A pattern with no text and a pattern that starts with `#` SHALL each be an error on its line.

#### Scenario: A file taken back

- **WHEN** `ignore` contains `docs/*` and then `"!docs/a.md"`
- **THEN** hakkiri lints `docs/a.md` and not `docs/b.md`

#### Scenario: The order decides

- **WHEN** `ignore` contains `"!docs/a.md"` and then `docs/*`
- **THEN** hakkiri does not lint `docs/a.md`

#### Scenario: A file in an ignored folder

- **WHEN** `ignore` contains `docs/` and then `"!docs/a.md"`
- **THEN** hakkiri does not lint `docs/a.md`

#### Scenario: A name with no slash

- **WHEN** `ignore` contains `CHANGELOG.md`
- **THEN** hakkiri does not lint `CHANGELOG.md` or `pkg/CHANGELOG.md`

### Requirement: The ignore options are config keys

`on_unused_ignore`, `on_missing_reason` and `generated` SHALL be keys of the project's config, with the values of `--on-unused-ignore`, `--on-missing-reason` and `--generated`.
Each SHALL be resolved as the flag, then its variable, then the config, then the default: `warn`, `ignore` and `false`.

#### Scenario: The order

- **WHEN** `on_missing_reason: error` is set, then `HAKKIRI_ON_MISSING_REASON=ignore`, then `--on-missing-reason warn`
- **THEN** an entry with no reason fails the run, then draws nothing, then draws a warning

#### Scenario: An unknown word

- **WHEN** the config contains `on_unused_ignore: loud`
- **THEN** hakkiri reports an error that shows `loud`, and exits 2

### Requirement: An entry with no reason can be reported

`on_missing_reason` SHALL set what a run does for each entry of `ignore` with no `reason`.
`warn` SHALL draw a warning and `error` a failure with exit 2, each with the line of the entry.
An entry whose patterns all start with `!` SHALL need no reason.

#### Scenario: An entry with no reason

- **WHEN** `on_missing_reason` is `error`, and `ignore` contains `CHANGELOG.md` on line 3
- **THEN** hakkiri prints `failed .config/hakkiri.yaml: line 3: ignore: the entry for \`CHANGELOG.md\` has no \`reason\`` and exits 2

#### Scenario: A pattern that takes a file back

- **WHEN** `on_missing_reason` is `error`, and the only entry with no reason is `"!docs/a.md"`
- **THEN** hakkiri reports nothing for it

## MODIFIED Requirements

### Requirement: styles lists the styles a glob runs

`styles` SHALL list the style names whose rules run on the files a glob matches.
An empty list SHALL be an error on its line in every config file, with the tag `!override` or without it.
In the project's config the error SHALL give the replacement, which lists the glob under `ignore`.

#### Scenario: Generated files are skipped

- **WHEN** `files` contains `'*.md': {styles: [ProseStyle]}` and `ignore` contains `CHANGELOG.md`
- **THEN** hakkiri lints `README.md` and does not lint `CHANGELOG.md`

#### Scenario: An empty list in the project

- **WHEN** the project's config contains `CHANGELOG.md: {styles: []}` on line 5
- **THEN** hakkiri reports an error that shows line 5 and the replacement, `CHANGELOG.md` under `ignore`, and exits 2

#### Scenario: An empty list in a package

- **WHEN** a package's settings file contains `'*.md': {styles: []}`
- **THEN** hakkiri reports an error that shows the package's file and the line, and exits 2

### Requirement: A project's styles join those of a package under one glob

A project's `styles` list under the same glob text as a package's SHALL add to the package's list.
A `styles` list under another glob SHALL compete in the settings cascade, the list of the higher rank replacing the other.

#### Scenario: The same glob

- **WHEN** a package sets `'*.md': {styles: [Team]}` and the project sets `'*.md': {styles: [Other]}`
- **THEN** a Markdown file runs `Team` and `Other`

#### Scenario: Another glob

- **WHEN** a package sets `'*.md': {styles: [Team]}` and the project sets `'docs/*.md': {styles: [Other]}`
- **THEN** `docs/a.md` runs `Other`, the rule settings of the package still apply to it, and `a.md` runs `Team`

#### Scenario: An empty list

- **WHEN** the project sets `'*.md': {styles: []}` after a package's `'*.md': {styles: [Team]}`
- **THEN** hakkiri reports an error on the line of the empty list, and exits 2

### Requirement: A glob with alternatives ranks as the alternative that matches

A glob with `{…}` groups SHALL be read as its alternatives, one for each choice in each group, each with its own specificity.
For one file, the glob SHALL rank as the most specific of its alternatives that match that file.
A glob with more than 256 alternatives SHALL be a fault that asks to split it into several globs.

#### Scenario: The alternative that matches

- **WHEN** `files` contains `'{*.md,docs/a.md}': {Team.Filler: error}` and then `'docs/*.md': {Team.Filler: warning}`
- **THEN** `a.md` and `docs/a.md` report `Team.Filler` as an error, and `docs/b.md` as a warning

#### Scenario: A skip list beats a package's file types

- **WHEN** a package sets `'*.{md,mdx,rs}': {styles: [Team]}` and the project sets `'{CHANGELOG.md,notes/**}': {Team.Filler: off}`
- **THEN** `a.md` runs `Team.Filler`, and `CHANGELOG.md` and `notes/b.md` do not

### Requirement: Style lists combine in rank order

A `styles` list SHALL replace the list of a lower rank and keep the rule settings of the lower ranks.

#### Scenario: A list of styles of a higher rank

- **WHEN** `files` contains `'*.md': {Team.Filler: warning}` and then `'a.md': {styles: [Other]}`
- **THEN** `a.md` runs `Other` and `Team.Filler`

#### Scenario: An empty list of styles

- **WHEN** `files` contains `'*.md': {styles: [Other], Team.Filler: warning}` and then `'a.md': {styles: []}`
- **THEN** hakkiri reports an error on the line of the empty list, and exits 2
