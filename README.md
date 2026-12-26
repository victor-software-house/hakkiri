# hakkiri

A prose linter for documentation and source comments, written in Rust.
Its name is the Japanese はっきり, "clearly, plainly".

hakkiri checks Markdown, MDX, and source comments against rule packages, such as [ProseStyle].
It reads the comments of Rust, TypeScript, JavaScript, Go, Swift, YAML, TOML and Shell files.
It is built to replace [Vale] in projects that use ProseStyle.

## Status

`hakkiri check` lints Markdown, MDX and source comments under `.config/hakkiri.yaml`, in parallel, and exits 2, 1 or 0 as Vale does.
`hakkiri test` runs the test cases of rule files and `*.test.yml` files, and `--coverage` fails for a rule no case makes flag anything.

A package is a local folder of styles, or a zip pinned by `url` and `sha256`, which hakkiri downloads once and keeps in a cache folder.

The first release lints what Vale lints today with ProseStyle 0.0.7.
It adds rules that count a habit per sentence or per number of words.
An editor server follows in the second release.

## Approach

- A rule picks nodes in the document tree first, such as a heading, a sentence, prose outside code, or a doc comment.
  A pattern then narrows that pick, so a rule never rebuilds code fences or code spans out of regular expressions.
- Each source language has a profile that lists where its prose is and in what syntax: Markdown in every comment, plus TSDoc and JSDoc tags.
  String literals are never read as prose.
- A project pins rule packages by version and hash in `.config/hakkiri.yaml`; hakkiri fetches and caches them.
- A package may ship its own settings in `.config/hakkiri.yaml`, which apply before the project's and yield to them.
- A package's vocabularies list the words a project accepts, at the top level or for a glob.
  A match of an accepted word is not reported, and the vocabularies build the rules `Vale.Terms` and `Vale.Avoid`.
  A vocabulary is text lists or a YAML file with `regex`, `ignorecase` and `flags` options, as in Vale.
- The built-in style `Vale` runs two rules, as in Vale.
  `Vale.Repetition` reports a repeated word such as `the the`.
  `Vale.Spelling` reports a word that is not in the built-in dictionary.
- A glob's `params` set fields of rules by name, such as `Vale.Repetition: {max: 1}`, as Vale's `Style.Rule[param]` does, for the files of that glob.
- A glob can hide the text its block and token patterns match from the prose rules in Markdown and MDX, as Vale's `BlockIgnores` and `TokenIgnores` do.
- A comment turns rules off and on, with the same reach as in Vale.
  It acts on the text that follows it.
  In Markdown it is an HTML comment, such as `<!-- hakkiri Style.Rule: off -->`.
  In MDX it is `{/* hakkiri Style.Rule: off */}`.
  Vale's own `<!-- vale off -->` comments work too.
- The files no rule reads are in one list, `ignore`, of gitignore patterns, each with a reason.
  A pattern that decides no file is reported, and a generated file is skipped by its `@generated` header.
- A walk skips what git ignores, as ripgrep does.
  A file given on the command line draws a warning when no glob selects it.
  The config, a flag and a variable each set both.
- Inline `$…$` and display `$$…$$` math reads as code in Markdown and MDX, by Pandoc's delimiter rules, as in Vale.
- A file that no language reads is linted as plain text when a glob selects it.
  `formats` maps an extension, a file name or a glob to a reader.
- In a Markdown file's YAML, TOML and JSON front matter, the string values are linted as text, as in Vale.
  Each value gets the scope of its key.
- Files are checked in parallel.

## Install

A release is a GitHub Release with a tarball and a checksum for `linux-x64`, `linux-arm64` and `darwin-arm64`.
The Linux binaries are static, so they need no system loader, NixOS included.
mise installs it with the `github:` backend, pinned to the version:

```sh
mise use github:victor-software-house/hakkiri@0.2.5
```

## Use

```sh
hakkiri check
hakkiri check docs README.md
hakkiri check --format json
hakkiri test --coverage
hakkiri instructions
```

`hakkiri instructions` prints the operator contract: the config keys, the output, the exit status and the variables.

## Documentation

- [Research](openspec/changes/archive/2026-11-09-bootstrap-hakkiri/research.md): the field, the building blocks, and what ProseStyle needs.
- [Design](openspec/changes/archive/2026-11-09-bootstrap-hakkiri/design.md): what the design settled, the alternatives, and the release 1 plan.
- [Work queue](tasks.yaml): one row per slice, each planned as an OpenSpec change.

## License

Copyright (c) 2026 Victor Software House.
[AGPL-3.0-or-later](LICENSE): GNU Affero General Public License, version 3 or any later version.

The embedded part-of-speech model is under [Creative Commons Attribution-ShareAlike 4.0](data/tagger/NOTICE.md), and stays a separate data file.
It is trained on the English Web Treebank of Universal Dependencies.
A few rules correct its tags where it is wrong on our prose.

The embedded English dictionary is under the [terms of the English Speller Database](data/dictionary/NOTICE.md).
They allow any use if its copyright notice ships with every copy.

[ProseStyle]: https://github.com/victor-software-house/prose-style
[Vale]: https://vale.sh
