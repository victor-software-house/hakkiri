---
name: hakkiri
description: >-
  Run the hakkiri prose linter on Markdown, MDX
  and source comments: hakkiri check, hakkiri test, the project config
  .config/hakkiri.yaml, rule packages, rule test cases, alert levels and exit
  codes; use it when a repository has .config/hakkiri.yaml, when a lint:prose
  task or a pre-commit hook runs hakkiri, or when the user mentions hakkiri,
  prose lint alerts or ProseStyle.
license: AGPL-3.0-or-later
version: 0.2.2
compatibility: Requires a hakkiri binary on the path.
---

# hakkiri

`hakkiri check` lints Markdown, MDX and source comments under `.config/hakkiri.yaml`.
It reads the comments of Rust, TypeScript, JavaScript, Go, Swift, YAML, TOML and Shell files.
`hakkiri test` runs the test cases of rule files.
`hakkiri instructions` and `--help` are the contract of the installed version, and this skill is the workflow, without the whole grammar.

## Run a check

```sh
hakkiri check
hakkiri check docs README.md
hakkiri check --fail-level warning
hakkiri check --no-gitignore
hakkiri check --generated
hakkiri check --on-unmatched error README.md
hakkiri check --on-unused-ignore error --on-missing-reason error
hakkiri check --on-unknown warn
hakkiri check --code-span-size 0
hakkiri check --format json
```

### Walks

With no path, `check` walks the current directory.
A walk skips `node_modules`, `.git` and package folders, and what git ignores in a git repository.
`--no-gitignore` reads the ignored files.
A file given on the command line is read whether git ignores it or not.

When no glob selects that file, or the config's `ignore` list matches it, it is not linted and draws a warning.
`--on-unmatched error` fails the run for it.

### Ignored and generated files

To skip files, list gitignore patterns under `ignore` in the project config, never under `files`:

```yaml
ignore:
  - CHANGELOG.md
  - paths: [vendor/**, NOTICE.md]
    reason: Third-party text, quoted as written.
```

The last pattern that matches wins, and a quoted `'!vendor/README.md'` takes a file back.
Give a `reason` that a reader can check.
Ignore a file only when nobody writes its text, and turn off one rule for anything else.

A file whose header comment contains `@generated` is skipped with no entry.
`--generated` reads those files.

A run over the whole project warns about a pattern that decided no file.
Remove that pattern, or fix its path.

### Readers

A file has the language of its path, or of the interpreter on its first line.
It is read by the reader of its language.
The readers are Markdown, MDX, Rust, TypeScript, TSX (TypeScript with markup), JavaScript, Go, Swift, YAML, TOML, Shell and Text.
So `.yml`, `.bash` and a `#!/bin/sh` script have a reader.

A file that a glob selects and that no reader reads is linted as plain text, and a binary file is skipped.
In a Latin-1 file, for example, a byte that is not UTF-8 reads as one `?`, so a column still counts bytes.

`formats` in the config maps an extension, a file name or a glob to a reader, given by any name of its language.
`--on-unknown` turns the plain-text default into a warning, a failure or nothing.

### Comments in source files

A source, YAML, TOML or Shell file gives only its comments, read as Markdown.
hakkiri leaves out a comment addressed to a tool, such as `eslint-disable` or `swiftlint:`.

A scope may end in a language, such as `text.comment.rs`.
In a fenced code block of Rust, TypeScript, TSX, JavaScript, Go, Swift, YAML, TOML or Shell, the comments are linted as comments of that language.

## Run the test cases

```sh
hakkiri test
hakkiri test --coverage
hakkiri test styles/Team/Filler.yml
```

In a rule file, cases go under `tests`, and a `*.test.yml` file is a list of cases.
Each case has a `name`, an `input`, and one of `want`, `contains` and `absent`.
A failed case prints as `failed <file>: <name>` with its reason and the alerts it got.
`--coverage` also fails for a rule that no case makes flag anything.

`test` exits 0 when every case passes.
It exits 1 when a case fails or a rule is uncovered.
It exits 2 when a case could not run or no case was found.

## Read the result

Each alert is `path:line:column: level Rule: message`, and the last line counts the alerts and the files.
Failures print as `failed <path>: <message>`.
Use `--format json` or `--json` (`HAKKIRI_JSON`) to read the same result as one object with `alerts`, `failures` and `files`.
Use `--stream` (`HAKKIRI_STREAM`) for newline-delimited JSON.
JSON never contains an escape byte.

| Exit | Meaning |
|:--|:--|
| 0 | No reported alert reaches `--fail-level` |
| 1 | A reported alert reaches `--fail-level`, which defaults to `error` |
| 2 | The config or a rule is wrong, a file failed, no path lies under the project root, or the command line is wrong |

## Read the tags of a sequence rule

A `sequence` rule reads part-of-speech tags, and hakkiri's are not Vale's.
For tags, hakkiri uses the model of prose at `b33e60d`.
On top of the model, it corrects these tags:

- a possessive `'s`, a modal or a name in capitals, and a semicolon;
- a verb after a noun phrase;
- the verbs of saying and asking after a noun.

It also reads `check`, `prompt`, `thinking` and `fade` as nouns after a determiner.
In `the load split pull request`, the words `prompt`, `round` and `split` read as nouns.
`check` reads as a noun that ends a compound, as in `the peer user id check`.
So a `sequence` rule can flag other words than in Vale.

A code span is a noun in a `sequence` run.
So a rule of a noun and a verb flags `` `flag` says `` as it flags `the flag says`.
A pattern for a lowercase word never takes the span.

An `existence` rule reads a code span as one `*`, as Vale masks it.
So a match that runs across a span is a match, and one that starts or ends on a span is not.
`hakkiri instructions` lists the difference.

A `sentence` rule reads sentences that differ from Vale's in a few places:

- a code span begins or ends a sentence next to a full stop;
- `vs.` ends no sentence;
- a unit after a number ends a sentence before a capital;
- a numbered heading is one sentence.

`hakkiri instructions` lists them.

## Write a sequence rule with several forms

A `sequence` rule takes `forms`, a list of mappings that each contain `tokens`.
Vale takes one `tokens` list instead.
The rule matches where any form does, and gives every alert the one rule name.
So a check with three shapes is one rule.

Forms that match overlapping words give the match that starts first.
A rule has `tokens` or `forms`, never both.
Vale stops with a panic when a rule has `forms`.
`hakkiri instructions` lists the difference.

## Flags and variables

Every long flag reads `HAKKIRI_<LONG>`.
A flag wins over its variable, and an empty variable counts as unset.
`--fail-level`, `--gitignore`, `--generated`, `--on-unmatched`, `--on-unknown`, `--on-unused-ignore` and `--on-missing-reason` are also keys of the project config.
A key is the flag's name with underscores, such as `on_unmatched`, and the variable wins over it.

`--code-span-size` is also the key `code_span_size`, in words.
It is a key of the project config, a package's settings file and a glob under `files`.
A glob beats the top level, and the variable and the flag beat both.
The project may force it with `!override`.

| Flag | Variable | Meaning |
|:--|:--|:--|
| `--cache-dir` | `HAKKIRI_CACHE_DIR` | The folder that keeps fetched packages, the per-user cache folder `hakkiri` by default |
| `--config` | `HAKKIRI_CONFIG` | The config file, `.config/hakkiri.yaml` by default |
| `--coverage` | `HAKKIRI_COVERAGE` | With `test`, fail when a rule flags nothing in any case |
| `--fail-level` | `HAKKIRI_FAIL_LEVEL` | The lowest level that exits 1: `suggestion`, `warning` or `error` |
| `--gitignore` | `HAKKIRI_GITIGNORE` | `true`, the default, or `false` to read what git ignores; `--no-gitignore` is the same as `--gitignore=false` and has no variable |
| `--generated` | `HAKKIRI_GENERATED` | `true` to read the files with the generated marker, or `false`, the default |
| `--on-unmatched` | `HAKKIRI_ON_UNMATCHED` | What to do with a file given by path that is not linted: `warn`, the default, `error` or `ignore` |
| `--on-unused-ignore` | `HAKKIRI_ON_UNUSED_IGNORE` | What to do with an `ignore` pattern that decided no file: `warn`, the default, `error` or `ignore` |
| `--on-missing-reason` | `HAKKIRI_ON_MISSING_REASON` | What to do with an `ignore` entry that has no `reason`: `ignore`, the default, `warn` or `error` |
| `--on-unknown` | `HAKKIRI_ON_UNKNOWN` | What to do with a selected file no reader reads: `text`, the default, `warn`, `error` or `ignore` |
| `--code-span-size` | `HAKKIRI_CODE_SPAN_SIZE` | The words a code span counts as, in word counts and word metrics: 1 by default, 0 as in Vale, up to 255 |
| `--format` | `HAKKIRI_FORMAT` | `pretty` or `json` |
| `--color` | `HAKKIRI_COLOR` | `auto`, `always` or `never`; pretty output has no colour |
| `--quiet` | `HAKKIRI_QUIET` | Hide successful pretty output |
| `--no-color` | none | The same as `--color never`, and it wins over `--color` |

## Fix a failing run

### 1. Exit 2 with a config error

The message gives the file, the line and the key.
Fix the config first, because no file was linted.

- A message that `styles` is empty means an old skip.
  Move the glob to `ignore`, as the message shows.
- A message about a package `url` means the download failed a check.
  The server did not answer, the zip does not match its `sha256`, or it is not a package.
  Check the `url` and the `sha256`, and set `--cache-dir` when the default cache folder is read-only.
- A message about `block_ignores` or `token_ignores` means a pattern does not compile, or the value is not a list of patterns.
- A message about a `vocab` entry means one of three faults.
  No package has that vocabulary, two packages have it, or a term in its lists is not a pattern.
- A message about a `vocab.yml` or `vocab.yaml` file and a line means an entry there is wrong.
  The entry has more than one key, an option that does not exist, or a pattern that does not compile.
  Or it gives an `affix` file that no package has.
- A message about a line under `params` means a rule's parameter is wrong.
  The field is not one a parameter sets, or the rule's check does not define it.
  Or its value is of the wrong kind, a flag is not `true` or `false`, or the rule does not exist.
- A message about `<package>/.config/hakkiri.yaml` means a package ships settings with that fault.
  Ask the package's owner, or pin another version of it.
- A message about `!override` or another tag means the tag is in a package's file, or is not `!override`.
  Only the project's config forces a value.
- A `warning` that a package's `styles/Vale` is skipped means the package has a style called after the built-in one.
  Its rules never run, as in Vale, and the other styles of the package lint.
- A folder called `.unpacking-` and a suffix in the cache is left by a killed run.
  Delete it when no hakkiri run is using the cache.

Globs that match one file all apply.
For the same key, the more specific glob wins, whatever the order written.
At equal specificity the project beats a package.
A value the project tags `!override` beats every value without the tag.

### Alerts from the style Vale

- Alerts from `Vale.Repetition` mean a word repeats, as in `the the`.
  Fix the text, accept the phrase in a vocabulary, or set `Vale.Repetition: off` under the glob.
  To let more repeats pass, set `params: {Vale.Repetition: {max: 1}}`.
- Alerts from `Vale.Spelling` mean a word is not in the built-in dictionary.
  Fix the word, or accept it in a vocabulary or in a `.txt` file under a package's `config/ignore` folder.
  You can also add a dictionary to its `config/dictionaries` folder, or set `Vale.Spelling: off` under the glob.
- A link under `config/ignore` that reaches outside the package is a fault.
  A fault in a dictionary stops a run only when a glob uses the style `Vale`.
  A glob uses it when it lists `Vale` in `styles`, lists a rule that starts with `Vale.`, or sets `params` for one.
- Alerts from `Vale.Terms` and `Vale.Avoid` come from a vocabulary.
  Fix the word, or move the term between the accepted and the rejected list.
  The lists are in `accept.txt` and `reject.txt`, or in `vocab.yml`.

### 2. Exit 2 with a failed file or rule

- Exit 2 with a `failed` line about the config and `ignore` means a pattern decided no file or an entry has no `reason`.
  Fix the entry on that line.
- Exit 2 with `failed <path>` means that file could not be read or parsed.
  The other files were linted.
- Exit 2 with `no path given lies under the project root` means the config is for another root than the files you gave.
  Check `--config` and `HAKKIRI_CONFIG`.
- Exit 2 with a `failed` line about a rule file and a rule means hakkiri cannot run that rule.
  The rule is a Vale script rule or a `doc()` scope.
  The rest of the style ran.
  Set the rule `off` under `files` to leave it out.

### 3. A failed test

`test` exits 1 with `failed <file>: <name>` when the rule or the case is wrong.
With `uncovered <Rule>`, add a case that makes the rule flag something.

### 4. Exit 1

Fix the alerts.
Or lower the rule's level under `files` when the rule is too strict for those files.

### 5. An alert that looks wrong

An alert that looks wrong is a rule fault.
Set the rule `off` for those files in the config, and give the reason in the pull request.

To skip one stretch of a Markdown file, put `<!-- hakkiri Style.Rule: off -->` before it.
Then put `<!-- hakkiri Style.Rule: on -->` after it.
`<!-- hakkiri off -->` and `<!-- hakkiri on -->` skip every rule.

The config keys are in `hakkiri instructions`.
