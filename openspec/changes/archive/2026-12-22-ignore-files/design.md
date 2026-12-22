# Design

## Context

`files` maps a glob to settings, and the settings of every glob that matches a file merge in the order of the settings cascade.
An empty `styles` list is one of those settings.
It drops the styles and the rule settings of a lower rank, so a glob of a higher rank turns the file on again.

The `ignore` crate is a dependency since [the walk of git's rules][gitignore-walk].
Its `gitignore` module matches one list of patterns, and gives back the pattern that decided.

## Goals / Non-Goals

Goals:

- One list contains the files that no rule reads, apart from the rule settings.
- An entry can give its reason, and a project can require one.
- A pattern that no longer does anything is reported.
- A generated file is known by its own marker, with no entry in the list.

Non-goals, each with its own queue row:

- Comments that turn rules off with a reason, as ESLint writes them.
- Exact terms allowed for one rule.
- An ignore file in each folder.
- A task in place of a reason.

## Decisions

### 1. One list under `ignore`

`ignore` is a key of the project config, beside `files`.
ESLint keeps [`globalIgnores`][eslint-ignore] apart from its rule settings, and oxlint does the same with [`ignorePatterns`][oxlint-ignore].
A file the list ignores is not linted, whatever glob or rule level reaches it.

Alternative: a skip reason for each glob, such as `{skip: Generated.}`.
It lost because the entry would still be a setting with a rank, and a more specific glob would turn the file on again.

Alternative: the key `exclude`.
It lost because ESLint, oxlint and git all say ignore, and a reader who knows them looks for that word.

Alternative: a separate ignore file first.
It lost because the oxlint docs [advise against one][oxlint-ignore].
A list in the config reaches every editor and command, and keeps the settings together.
A file in each folder is a later row.

### 2. Matching is the `ignore` crate's

Each pattern goes to the crate's gitignore matcher, in the order written.
So the syntax, the order and the `!` patterns are those of the crate.
It returns the pattern that decided, which the unused check needs.

hakkiri matches each folder above the file, from the top, and then the file.
The first folder the list ignores decides, as in git.
So `docs/` and then `!docs/a.md` leaves `docs/a.md` ignored, and `docs/*` and then `!docs/a.md` takes it back.
ESLint and oxlint [document the same limit][eslint-ignore].

Alternative: the crate's one call that tries the file first and then its parents.
It lost because a `!` pattern for a file would win over a later pattern for its folder, so the order would not decide.

A pattern with no text, or a comment that starts with `#`, would match nothing or everything.
It is a fault on its line.

### 3. A given file that is ignored

ESLint [warns about a given file][eslint-ignore] that its list ignores.
hakkiri has `on_unmatched` for a given file that no glob selects, and the two cases need the same answer.
So an ignored file follows `on_unmatched`, and the message shows the pattern.

A given file with the generated marker follows it too, since a skip with no message looks like a clean file.

Alternative: a given file is always linted, as one that git ignores is.
It lost because a pre-commit hook passes every staged file, and the list would then hold only for a walk.

### 4. An unused pattern

A pattern is unused when it decided no file in a walk of the whole project root.
So is a pattern that a later one always overrules.
A run on given paths sees only a part of the files, so it reports none.

Git's rules act before the list, so a pattern for files that git ignores decides nothing.
For an unused pattern, hakkiri walks the path it spells out from the root, without git's rules.
When it decides a file there, the message shows that git already ignores its files.

A pattern that opens with a wildcard spells out no path, and one such as `dist` also matches in deeper folders.
Files that only such a match reaches get the plain message.
A second walk of the whole root would read every build folder to improve one message.

The default is `warn`.
ESLint reports an unused disable comment [as a warning by default][eslint-rules], and [Biome reports an unused suppression][biome-suppressions].

Alternative: an error by default.
It lost because a pattern can be right on one machine and unused on another, such as one for build output.

### 5. A missing reason

Biome [requires a reason][biome-suppressions] in each suppression.
hakkiri reads one from `reason`, and `on_missing_reason` is `ignore` by default.
So a project adds reasons first and then requires them.
A `!` pattern needs none, since it adds a file to the lint.

Alternative: a reason required from the start.
It lost because a short list, such as one changelog, explains itself.

### 6. The generated marker

A tool that writes a file marks it with `@generated` in a comment at the top.
hakkiri reads the comment lines that open a file, at most 12, up to the first other content.
A file with the marker there is not linted.

The marker counts only in a comment of the file's language.
So a string, a heading or a paragraph that contains the word does nothing.
In Markdown the comment is an HTML comment, and in MDX it is a braces comment.
A plain-text file has no comment.

`generated: true` reads these files, and it resolves as `gitignore` does: flag, variable, config, default.
There is no `--no-generated`, because leaving the files out is the default.

Alternative: a list entry for each generated file.
It lost because a glob for generated files also reaches a hand-written file beside them.

### 7. The empty list goes away

`styles: []` is an error in every config file, with or without `!override`.
The message gives the replacement, which is an entry of `ignore`.

The cascade does not need the empty list.
A rule turns `off` by name, and a forced list already replaces every other list.
A package cannot ignore a file, so its message is to list a style or to remove the key.

Alternative: keep it in a package and with `!override`.
It lost because it would leave two ways to skip a file, and code that resets settings for a case no package uses.

### 8. Where the keys may be

`ignore`, `on_unused_ignore`, `on_missing_reason` and `generated` belong to the project config.
A package that sets one is an error, as for `gitignore` ([decision 5 of that change][gitignore-walk]).

## Risks

A project that upgrades must rewrite its skips, because the old form stops the run.
The error gives the line and the new form of each one.

[gitignore-walk]: ../2026-11-12-gitignore-walk/design.md
[eslint-ignore]: https://eslint.org/docs/latest/use/configure/ignore
[eslint-rules]: https://eslint.org/docs/latest/use/configure/rules#report-unused-eslint-disable-comments
[oxlint-ignore]: https://oxc.rs/docs/guide/usage/linter/ignore-files.html
[biome-suppressions]: https://biomejs.dev/analyzer/suppressions/
