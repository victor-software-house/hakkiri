//! Config topic for `hakkiri skill config`.

use ctl_core::prelude::*;
use indoc::indoc;

/// Config keys, globs, `!override`, `ignore`, `packages`, `params`, and
/// controls.
pub(super) fn config() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("config") },
        ".config/hakkiri.yaml keys, globs, specificity, !override, ignore, packages, params, and comment controls",
        doc! {
            code("yaml") {
                indoc! {"
                    level: suggestion
                    packages:
                      - path: styles
                    vocab: [ProseStyle]
                    ignore:
                      - CHANGELOG.md
                      - paths: [vendor/**, NOTICE.md]
                        reason: Third-party text, quoted as written.
                      - '!vendor/README.md'
                    files:
                      '*.{md,mdx,rs}': {styles: [ProseStyle]}
                      'docs/**': {vocab: [Docs]}
                      '*.rs': {ProseStyle.BareURL: off}
                "}
            }
            section("Config discovery, root, and top-level keys") {
                ul {
                    li {
                        "Discovered upward from CWD to " code { ".git" } " as "
                        code { ".config/hakkiri.yaml" } " or " code { ".config/hakkiri.yml" }
                        " (two files in one " code { ".config" } " fail with exit 2; override with "
                        code { "--config" } "). Every path and glob is relative to the project root."
                    }
                    li {
                        "Unknown keys fail with file and line. " code { "level" } " sets "
                        code { "suggestion" } ", " code { "warning" } ", or " code { "error" }
                        ". Project-only keys: " code { "fail_level" } ", " code { "gitignore" }
                        ", " code { "generated" } ", " code { "on_unmatched" } ", "
                        code { "on_unknown" } ", " code { "on_unused_ignore" } ", "
                        code { "on_missing_reason" } ", and " code { "ignore" } "."
                    }
                    li {
                        code { "code_span_size" } " (0 to 255) cascades from package top level to project top level to matching globs, overridable with "
                        code { "!override" } ", " code { "HAKKIRI_CODE_SPAN_SIZE" } ", and "
                        code { "--code-span-size" } "."
                    }
                    li {
                        code { "formats" } " maps an extension, filename, or glob to a reader (Markdown, MDX, Rust, TypeScript, TSX, JavaScript, Go, Swift, YAML, TOML, Shell, Text). Mapped files match both their own language and their reader's language in scopes."
                    }
                }
            }
            section("ignore, unused patterns, and reasons") {
                ul {
                    li {
                        code { "ignore" } " entries are gitignore patterns or "
                        code { "{paths, reason}" } " mappings. Quote patterns starting with "
                        code { "!" } " or " code { "*" } " in YAML. As in git, re-including a file requires ignoring children ("
                        code { "docs/*" } " then " code { "'!docs/a.md'" } "), not "
                        code { "docs/" } "."
                    }
                    li {
                        "Whole-project walks report unused ignore patterns according to "
                        code { "on_unused_ignore" } " (" code { "warn" } ", " code { "error" }
                        ", or " code { "ignore" } "), and missing reasons according to "
                        code { "on_missing_reason" } " (default " code { "ignore" }
                        "; negation-only entries need no reason)."
                    }
                }
            }
            section("packages and package settings") {
                ul {
                    li {
                        code { "packages" } " loads local " code { "path" }
                        " style folders or pinned zip downloads (" code { "url" } " + 64-hex "
                        code { "sha256" } ", max 32 MiB, cached under " code { "--cache-dir" }
                        " or the user cache dir). Folders named " code { "config" }
                        ", dot/underscore folders, and " code { "*.test.yml" }
                        " are skipped; a package's " code { "styles/Vale" }
                        " draws a warning because built-in " code { "Vale" } " wins."
                    }
                    li {
                        "A package may ship its own " code { ".config/hakkiri.yaml" } " with "
                        code { "level" } ", " code { "vocab" } ", " code { "files" } ", "
                        code { "formats" } ", and URL " code { "packages" }
                        " (max depth 10). Project settings beat package settings at equal specificity; "
                        code { "vocab: []" } " drops inherited vocabularies."
                    }
                }
            }
            section("files, specificity, !override, styles, rules, and params") {
                ol {
                    li { "Literal path segments (such as " code { "docs" } ")." }
                    li { "Segments with literal characters and wildcards (such as " code { "*.md" } ")." }
                    li { "Fewer " code { "**" } " segments." }
                    li { "More total literal characters (brace groups rank by best matching branch, max 256)." }
                }
                ul {
                    li {
                        "Ties break by origin (project over later package over earlier package), then file order. Project values tagged "
                        code { "!override" } " apply after all untagged values (banned in packages)."
                    }
                    li {
                        code { "styles" } " replaces lower-ranked lists (empty list is an error; use "
                        code { "ignore" } "). Rule keys take " code { "suggestion" } ", "
                        code { "warning" } ", " code { "error" } ", " code { "on" } ", or "
                        code { "off" } ". Unrunnable Vale " code { "script" } " or "
                        code { "doc()" } " rules fail with exit 2 when enabled until turned "
                        code { "off" } "."
                    }
                    li {
                        code { "params" } " sets scalar rule fields per matching glob (such as "
                        code { "Vale.Repetition: {max: 1}" }
                        "). List, mapping, identity, and prose fields are rejected with file and line."
                    }
                    li {
                        code { "block_ignores" } " and " code { "token_ignores" }
                        " mask regex matches in Markdown, MDX, and source comments (block first, then token; "
                        code { "!override" } " replaces inherited lists)."
                    }
                }
            }
            section("Comment controls, MDX, math, and front matter") {
                ul {
                    li {
                        "Markdown supports " code { "<!-- hakkiri off/on -->" } ", "
                        code { "<!-- hakkiri Style.Rule: off|on|suggestion|warning|error -->" }
                        ", and Vale comment forms (MDX uses " code { "{/* ... */}" }
                        "; source comments ignore comment controls)."
                    }
                    li {
                        "MDX " code { "{...}" } " expressions, self-closing JSX tags, inline "
                        code { "$...$" } " math, and " code { "$$" }
                        " display math read as code spans/blocks rather than prose."
                    }
                    li {
                        "Top-level string values of YAML (" code { "---" } "), TOML ("
                        code { "+++" } "), and JSON (" code { ";;;" }
                        ") front matter are read under " code { "frontmatter" } " / "
                        code { "frontmatter.<key>" } " scopes; malformed front matter fails that block with exit 2 while still linting the body."
                    }
                }
            }
        },
    )
    .alias("yaml")
    .keyword("ignore")
    .keyword("override")
    .keyword("params")
    .keyword("frontmatter")
}
