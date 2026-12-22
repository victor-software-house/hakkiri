---
hakkiri: patch!
---

List the files no rule reads under `ignore`, as gitignore patterns that can each give a `reason`.
An empty list, `styles: []`, is now an error: move its glob from `files` to `ignore`.

A run over the whole project reports a pattern that decided no file (`on_unused_ignore`), and can report an entry with no reason (`on_missing_reason`).
A file whose header comment contains `@generated` is skipped, unless `--generated` or `generated: true` is set.
