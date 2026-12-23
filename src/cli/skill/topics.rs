//! Non-config topic documents served by `hakkiri skill <topic>`.

use ctl_core::prelude::*;

/// Walks, gitignore, `@generated` files, language readers, source comments, and
/// code-span size.
pub(super) fn check() -> SkillTopic {
    topic! {
        slug: "check",
        summary: "Walks, gitignore, @generated files, language readers, source comments, and code-span size",
        aliases: ["readers", "walks"],
        keywords: ["comments", "generated", "gitignore"],

        section("Paths, walks, and @generated") {
            ul {
                li {
                    "Directories walk in sorted order (CWD when no path is given), skipping "
                    code(["node_modules", ".git"])
                    ", configured package folders, and gitignored files (disable with "
                    code("--no-gitignore") " or " code("gitignore: false")
                    "). Explicit CLI paths bypass gitignore, never " code("ignore") "."
                }
                li {
                    "Files with " code("@generated")
                    " in leading language comments (first 12 lines, skipping " code("#!")
                    ") are skipped unless " code("--generated") " or "
                    code("generated: true") " is set."
                }
                li {
                    "Explicit CLI files skipped for no matching glob, " code("ignore")
                    ", or " code("@generated") " follow " code("--on-unmatched") " ("
                    code(["warn", "error"]) " -> exit 2, or " code("ignore") ")."
                }
            }
        }
        section("Languages, readers, source comments, and code spans") {
            ul {
                li {
                    "Readers resolve by " code("formats")
                    ", then filename, extension, or shebang: Markdown, MDX, Rust, TypeScript, TSX, JavaScript, Go, Swift, YAML, TOML, Shell, and Text. Unrecognized glob matches follow "
                    code("--on-unknown") " (" code(["text", "warn", "error"])
                    ", or " code("ignore") ")."
                }
                li {
                    "Source, YAML, TOML, and Shell files lint comments only as Markdown (strings, keys, heredocs, shebangs, and tool directives such as "
                    code(["//go:", "eslint-disable", "@ts-ignore", "shellcheck", "#MISE", "#USAGE"])
                    " are excluded). Indented Go/YAML/TOML/Shell comment examples stay code."
                }
                li {
                    code("--code-span-size") " (" code("HAKKIRI_CODE_SPAN_SIZE")
                    ", default 1; 0 matches Vale) sets how many words a code span contributes to word, sentence, syllable, and readability metrics."
                }
                li {
                    "Binary files (NUL in first 8192 bytes) are skipped silently. Files lint in parallel and sort deterministically by path, line, and byte column."
                }
            }
        }
    }
}

/// Rule test cases, `*.test.yml` files, rule names, `--coverage`, and test
/// output.
pub(super) fn testing() -> SkillTopic {
    topic! {
        slug: "testing",
        summary: "Rule test cases, *.test.yml files, rule names, --coverage, and test output",
        aliases: ["test"],
        keywords: ["coverage", "cases"],

        ul {
            li {
                "Cases live under " code("tests") " inside a rule file or as lists in "
                code("*.test.yml") " (" code("check")
                " ignores them). Each case has unique " code("name") ", optional "
                code(["about", "input", "format"]) " (default "
                code("md") "), optional " code("rule") ", and at least one of "
                code(["want", "contains"]) ", or " code("absent") "."
            }
            li {
                "Alerts compare as " code("line:column:Rule:message")
                " (empty " code("want")
                " expects no alerts). Inline rule cases and cases with " code("rule")
                " run that rule alone at every level; other cases run "
                code("input.<format>") " through the project config."
            }
            li {
                "A rule's name joins its style folder, subfolders, and filename up to the first dot ("
                code("Team/Sub/Bar.yml") " becomes " code("Team.Sub.Bar") ")."
            }
            li {
                code("--coverage")
                " fails (exit 1) when any rule under the paths triggers in zero cases. "
                code("--format json") " emits "
                code(["passed", "failed", "files", "results", "uncovered"])
                ", and " code("failures")
                ". Exit 0 passes, exit 1 means failure or uncovered rule, exit 2 means config/file/empty error."
            }
        }
    }
}

/// Vocabularies, `Vale.Terms`, `Vale.Avoid`, `Vale.Repetition`, and
/// `Vale.Spelling`.
pub(super) fn vocab() -> SkillTopic {
    topic! {
        slug: "vocab",
        summary: "Vocabularies (text and YAML), Vale.Terms, Vale.Avoid, Vale.Repetition, and Vale.Spelling",
        aliases: ["vocabulary"],
        keywords: ["spelling", "repetition", "dictionary"],

        section("Text and YAML vocabularies") {
            ul {
                li {
                    code("vocab") " loads " code("config/vocabularies/<name>/")
                    " from packages, reading " code(["accept.txt", "reject.txt", "vocab.yml"])
                    ", and " code("vocab.yaml") "."
                }
                li {
                    "YAML vocabularies support " code(["affix", "accept"])
                    ", and " code("reject")
                    " with literal entries or per-term options ("
                    code(["regex", "ignorecase", "flags"]) "; " code("regex") " and "
                    code("flags") " are mutually exclusive). Unknown keys and invalid entries all report with file and line; "
                    code("$DICPATH") " is never read."
                }
                li {
                    "Top-level accepted terms suppress alerts in "
                    code(["capitalization", "conditional", "existence", "repetition", "substitution"])
                    ", and " code("spelling") " rules (unless " code("vocab: false") " or "
                    code("nonword") "). Glob-scoped vocabularies apply to matching files."
                }
            }
        }
        section("Built-in Vale style rules") {
            ul {
                li {
                    code("Vale.Terms") " flags accepted terms written in the wrong case (preserving pattern escapes and flags); "
                    code("Vale.Avoid")
                    " flags rejected terms. Glob-scoped vocabularies synthesize "
                    code("Vale.<Name>.Terms") " and " code("Vale.<Name>.Avoid") "."
                }
                li {
                    code("Vale.Repetition") " flags repeated words (" code("the the")
                    ") across letters in the same sentence unless separated by a code span or covered by an accepted term."
                }
                li {
                    code("Vale.Spelling") " loads only when a glob references "
                    code("Vale") " or " code("Vale.*") ", merging each package's "
                    code("config/dictionaries") " and " code("config/ignore/*.txt")
                    " onto the built-in English dictionary. Configure via "
                    code("Vale.Spelling: off") " or " code("params") "."
                }
            }
        }
    }
}

/// Rule scopes, `title` and `image` scopes, Linguist languages, and fenced code
/// blocks.
pub(super) fn scopes() -> SkillTopic {
    topic! {
        slug: "scopes",
        summary: "Rule scopes, title and image scopes, Linguist languages in scopes, and fenced code blocks",
        aliases: ["fences"],
        keywords: ["title", "image"],

        ul {
            li {
                "Scopes use Vale dotted names (" code(["text", "heading.h1", "sentence"])
                ") composed with " code(["~", "&"]) ", and lists."
            }
            li {
                code("image") " selects image alt text. " code("title")
                " selects link/image/definition titles and HTML/JSX " code("title")
                " attributes; combine as " code(["title & link", "title & image"])
                ", or " code("title & ~link") "."
            }
            li {
                "A trailing segment may name any GitHub Linguist language, alias, or extension ("
                code(["raw.rs", "text.comment.js", "~heading.rs"])
                "; " code("text.comment.line") " remains the line-comment scope)."
            }
            li {
                "Fenced code blocks in Rust, TypeScript, TSX, or JavaScript parse their comments as Markdown tagged with the fence language ("
                code("text.comment.rs")
                "). Markdown/MDX/text/untagged/indented fences and fences inside source comments yield no prose."
            }
        }
    }
}

/// Differences from Vale: commands, packages, sequence forms, part-of-speech
/// tags, code spans, and sentences.
pub(super) fn vale() -> SkillTopic {
    topic! {
        slug: "vale",
        summary: "Differences from Vale: commands, packages, sequence forms, POS tags, code spans, and sentence splits",
        aliases: ["differences"],
        keywords: ["sequence", "tags", "sentences"],

        ul {
            li {
                strong("Commands and packages") ": no "
                code(["--glob", "--filter", "--ext", "--no-exit"]) " (use "
                code("--fail-level") "), stdin, or " code(".vale.ini")
                ". URL packages verify " code("sha256") " automatically without "
                code("vale sync") "."
            }
            li {
                strong("Settings and strictness") ": uses " code(["on", "off"], "/")
                " (not " code(["YES", "NO"], "/") "), "
                code("ignore") ", and " code("@generated")
                "; unknown rule names, bad values, invalid YAML vocab keys, and invalid "
                code("params") " are hard errors with file and line. No " code("script")
                " rules, " code("doc()") " scopes, or Views."
            }
            li {
                strong("Sequence forms") ": supports " code("forms") " (list of "
                code("tokens") " mappings) under one rule name; never mix "
                code("tokens") " and " code("forms") " in one rule."
            }
            li {
                strong("Tags and code spans") ": uses prose model " code("b33e60d")
                " with noun/verb corrections, treats code spans as " code("NN")
                " nouns in sequences (and " code("*") " in existence rules, including Rust "
                code("[`Name`]") " brackets), and skips code spans inside comments and "
                code("@param") " names for spelling."
            }
            li {
                strong("Sentence splitting")
                ": splits after code spans followed by a period, after numeric units ("
                code("92 ms. Tests") "), and after version/date endings, while keeping "
                code("vs.") " inside one sentence."
            }
        }
    }
}

/// Diagnosing failing runs, exit codes, Vale alerts, and rule overrides.
pub(super) fn troubleshooting() -> SkillTopic {
    topic! {
        slug: "troubleshooting",
        summary: "Fixing exit 2 config/file faults, Vale alerts, failed tests, and false positives",
        aliases: ["errors", "fix"],
        keywords: ["exit"],

        ol {
            li {
                strong("Exit 2 config error")
                ": fix the reported file, line, and key first (move empty " code("styles")
                " to " code("ignore") ", verify package " code(["url", "sha256"], "/")
                " or " code("--cache-dir") ", fix regexes in "
                code(["block_ignores", "token_ignores"], "/") ", check "
                code("vocab") " and " code("params") ", keep " code("!override")
                " in project config only, and delete stale " code(".unpacking-*")
                " cache dirs if a prior run was killed)."
            }
            li {
                strong("Exit 2 file, ignore, or rule error")
                ": resolve unused ignore patterns or missing reasons, verify paths lie under the project root ("
                code(["--config", "HAKKIRI_CONFIG"], " / ")
                "), and disable unrunnable Vale " code(["script", "doc()"], "/")
                " rules with " code("Rule: off") " under " code("files") "."
            }
            li {
                strong("Vale style alerts") ": adjust " code("Vale.Repetition")
                " via text, vocab, or " code("params: {Vale.Repetition: {max: 1}}") "; fix "
                code("Vale.Spelling") " via vocab, " code("config/ignore/*.txt")
                ", or dictionaries; edit " code(["accept.txt", "reject.txt", "vocab.yml"], "/")
                " for " code("Vale.Terms") " and " code("Vale.Avoid") "."
            }
            li {
                strong("Failed or uncovered test (exit 1)")
                ": inspect the " code(["-", "+"], "/") " diff on "
                code("failed <file>: <name>") ", or add a positive test case for "
                code("uncovered <Rule>") "."
            }
            li {
                strong("Alert or false positive (exit 1)")
                ": fix the prose, lower or disable the rule under a specific glob in "
                code(".config/hakkiri.yaml") " with a reason, or bracket one Markdown span with "
                code("<!-- hakkiri Style.Rule: off -->") " and "
                code("<!-- hakkiri Style.Rule: on -->") "."
            }
        }
    }
}
