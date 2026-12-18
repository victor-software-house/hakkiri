//! Tests for the specificity of a glob, which ranks the globs of a config.

use std::cmp::Reverse;

use rstest::rstest;

use super::{MAX_ALTERNATIVES, alternatives, specificity, standard_glob};

/// A glob and its specificity, which has four counts:
///
/// - the parts of literal characters only
/// - the parts of a literal character and something else
/// - the parts that are `**`
/// - the literal characters of the whole glob
#[rstest]
#[case::docs_glob("docs/*", (1, 0, 0, 4))]
#[case::mdx_ext("*.mdx", (0, 1, 0, 4))]
#[case::docs_recursive("docs/**/*.md", (1, 1, 1, 7))]
#[case::md_ext("*.md", (0, 1, 0, 3))]
#[case::literal_file("CHANGELOG.md", (1, 0, 0, 12))]
#[case::deep_proposal("openspec/changes/**/proposal.md", (3, 0, 1, 26))]
#[case::leading_recursive("**/openspec/changes/**/*.md", (2, 1, 2, 18))]
#[case::short_literal("a.md", (1, 0, 0, 4))]
#[case::single_wildcard("a?md", (0, 1, 0, 3))]
#[case::escaped_star("a\\*.md", (1, 0, 0, 5))]
#[case::double_star("**", (0, 0, 1, 0))]
#[case::single_star("*", (0, 0, 0, 0))]
#[case::char_class("[ab].md", (0, 1, 0, 3))]
#[case::closing_bracket_class("[]a].md", (0, 1, 0, 3))]
#[case::negated_class("[!a].md", (0, 1, 0, 3))]
fn a_glob_counts_its_parts_and_its_literal_characters(
    #[case] pattern: &str,
    #[case] counts: (usize, usize, usize, usize),
) {
    let (only, mixed, recursive, literals) = counts;
    assert_eq!(
        specificity(pattern),
        (only, mixed, Reverse(recursive), literals),
        "{pattern}"
    );
}

/// Each row of the table of the design: a file, and two globs that match it,
/// the more specific first.
#[rstest]
#[case::docs_over_mdx("docs/*", "*.mdx")]
#[case::recursive_over_ext("docs/**/*.md", "*.md")]
#[case::literal_over_ext("CHANGELOG.md", "*.md")]
#[case::prefix_over_ext("a*.md", "*.md")]
#[case::deep_proposal_over_leading_recursive(
    "openspec/changes/**/proposal.md",
    "**/openspec/changes/**/*.md"
)]
#[case::literal_over_question("a.md", "a?md")]
#[case::literal_over_ext("a.md", "*.md")]
#[case::star_over_double_star("*", "**")]
fn the_more_specific_glob_ranks_above_the_other(#[case] winner: &str, #[case] loser: &str) {
    assert!(
        specificity(winner) > specificity(loser),
        "{winner} over {loser}"
    );
}

#[test]
fn equal_specificity_globs_tie() {
    assert_eq!(specificity("a?md"), specificity("*.md"));
}

/// A glob with `{…}` groups expands to one glob per choice, and a brace in a
/// class or after a backslash is no group.
#[rstest]
#[case::exts("*.{md,mdx,rs}", &["*.md", "*.mdx", "*.rs"])]
#[case::pair("{CHANGELOG.md,docs/**}", &["CHANGELOG.md", "docs/**"])]
#[case::cartesian("{a,b}/{c,d}.md", &["a/c.md", "a/d.md", "b/c.md", "b/d.md"])]
#[case::nested("{a,{b,c}}.md", &["a.md", "b.md", "c.md"])]
#[case::empty_branch("{,x}.md", &[".md", "x.md"])]
#[case::escaped("\\{a,b\\}.md", &["\\{a,b\\}.md"])]
#[case::bracketed("[{]a,b}.md", &["[{]a,b}.md"])]
#[case::plain("docs/*.md", &["docs/*.md"])]
fn a_glob_expands_to_its_alternatives(#[case] pattern: &str, #[case] expected: &[&str]) {
    let mut got = alternatives(pattern).unwrap_or_default();
    got.sort_unstable();
    let mut want: Vec<String> = expected.iter().copied().map(String::from).collect();
    want.sort_unstable();
    assert_eq!(got, want, "{pattern}");
}

/// A glob that expands past the limit has no alternatives: eight groups of two
/// give 256, the limit, and nine give 512.
#[test]
fn a_glob_over_the_limit_of_alternatives_is_refused() {
    assert_eq!(
        alternatives(&"{a,b}".repeat(8)).map(|all| all.len()),
        Some(MAX_ALTERNATIVES)
    );
    assert_eq!(alternatives(&"{a,b}".repeat(9)), None);
}

/// Whether the glob `pattern` matches `path`.
fn matches(pattern: &str, path: &str) -> bool {
    standard_glob(pattern).is_ok_and(|glob| glob.compile_matcher().is_match(path))
}

#[test]
fn a_star_stays_inside_one_folder() {
    assert!(matches("docs/*.md", "docs/a.md"));
    assert!(!matches("docs/*.md", "docs/x/a.md"));
}

#[test]
fn a_pattern_with_no_slash_matches_the_file_name_in_any_folder() {
    assert!(matches("*.md", "a.md"));
    assert!(matches("*.md", "docs/x/a.md"));
    assert!(matches("README.md", "docs/README.md"));
}

#[test]
fn a_trailing_double_star_matches_below_the_folder_only() {
    assert!(matches("tests/oracle/*/**", "tests/oracle/x/a.md"));
    assert!(!matches("tests/oracle/*/**", "tests/oracle/a.md"));
}

#[test]
fn a_leading_slash_ties_the_pattern_to_the_root() {
    assert!(matches("/a.md", "a.md"));
    assert!(!matches("/a.md", "docs/a.md"));
}

#[test]
fn a_trailing_slash_matches_what_the_folder_holds() {
    assert!(matches("docs/", "docs/a.md"));
    assert!(matches("docs/", "docs/x/a.md"));
    assert!(!matches("docs/", "docs.md"));
}

#[test]
fn a_double_star_spans_folders() {
    assert!(matches("**/*.md", "a.md"));
    assert!(matches("docs/**/a.md", "docs/a.md"));
    assert!(matches("docs/**/a.md", "docs/x/y/a.md"));
}
