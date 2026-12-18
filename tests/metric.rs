//! Metrics: the metric-check scenarios of the rule-engine change, and the
//! `metric` scenarios of its rule-files spec.
//!
//! Each test loads one `metric` rule, lints one Markdown input, and checks the
//! alerts.

#![expect(
    clippy::panic_in_result_fn,
    reason = "A test returns Result for `?` and fails through an assertion."
)]

use std::error::Error;

use ctl_core::{formatdoc, indoc};
use hakkiri::engine::{lint, lint_accepting};
use hakkiri::rule::Rule;
use hakkiri::{Language, parse};
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// The messages of the alerts that `rule` gives for the Markdown `source`.
fn messages(rule: &str, source: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let rule = Rule::from_text("Team.Rule", "Team/Rule.yml", rule)?;
    let tree = parse(Language::Markdown, source)?;
    Ok(
        lint(&[rule], &tree, source, tree.language.langdex().as_slice())?
            .into_iter()
            .map(|alert| alert.message)
            .collect(),
    )
}

/// A rule that prints the formula's result and holds for any text.
fn printing(formula: &str, source: &str) -> Result<Vec<String>, Box<dyn Error>> {
    messages(
        &formatdoc!(
            "
            extends: metric
            message: \"%s\"
            formula: {formula}
            condition: '> -1000000'
        "
        ),
        source,
    )
}

/// A rule that reports the words of each sentence when there are more than two.
const WORDS_OVER_TWO: &str = indoc! {"
        extends: metric
        message: \"%s\"
        scope: sentence
        formula: words
        condition: '> 2'
    "};

#[test]
fn a_code_span_counts_one_word_in_a_metric() -> TestResult {
    assert_eq!(
        messages(
            WORDS_OVER_TWO,
            "Run `a`, `b`, `c` and `one two three` today.\n"
        )?,
        ["7.00"]
    );
    assert_eq!(
        messages(WORDS_OVER_TWO, "Two words `four word span` more.\n")?,
        ["4.00"]
    );
    Ok(())
}

/// The messages of the alerts that `rule` gives for `source` when a code span
/// counts as `size` words.
fn sized(rule: &str, source: &str, size: u8) -> Result<Vec<String>, Box<dyn Error>> {
    let rule = Rule::from_text("Team.Rule", "Team/Rule.yml", rule)?;
    let tree = parse(Language::Markdown, source)?;
    Ok(lint_accepting(
        &[rule],
        &tree,
        source,
        tree.language.langdex().as_slice(),
        &[],
        size,
    )?
    .into_iter()
    .map(|alert| alert.message)
    .collect())
}

#[rstest]
#[case::size_0(0, ["3.00", "3.00"])]
#[case::size_1(1, ["7.00", "4.00"])]
#[case::size_2(2, ["11.00", "5.00"])]
fn a_code_span_counts_as_many_words_as_its_size(
    #[case] size: u8,
    #[case] wanted: [&str; 2],
) -> TestResult {
    let first = "Run `a`, `b`, `c` and `one two three` today.\n";
    let second = "Two words `four word span` more.\n";
    // Vale counts no word for a code span: 3.00 and 3.00 at 66bbb85.
    assert_eq!(
        [
            sized(WORDS_OVER_TWO, first, size)?,
            sized(WORDS_OVER_TWO, second, size)?
        ]
        .concat(),
        wanted,
        "size {size}"
    );
    Ok(())
}

#[test]
fn a_link_whose_text_is_its_address_counts_no_word() -> TestResult {
    // Vale 66bbb85 counts 2 and 4 for the first two, and 2 for the third.
    assert_eq!(printing("words", "See [a.md](a.md) now.\n")?, ["2.00"]);
    assert_eq!(printing("words", "See [a.md](b.md) now.\n")?, ["4.00"]);
    assert_eq!(
        printing(
            "words",
            indoc! {"
            See [a.md][a] now.

            [a]: a.md
        "}
        )?,
        ["2.00"]
    );
    Ok(())
}

#[test]
fn a_link_is_its_address_only_when_its_text_is_the_href_vale_reads() -> TestResult {
    // goldmark writes the href percent-encoded, and Vale 66bbb85 drops the
    // text only when it equals that href. Vale counts the numbers below.
    assert_eq!(printing("words", "See [ä.md](ä.md) now.\n")?, ["4.00"]);
    assert_eq!(printing("words", "See [a b](<a b>) now.\n")?, ["4.00"]);
    assert_eq!(printing("words", "See [a%20b](a%20b) now.\n")?, ["2.00"]);
    assert_eq!(printing("words", "See [a&b](a&b) now.\n")?, ["2.00"]);
    assert_eq!(printing("words", "See [a|b](a|b) now.\n")?, ["4.00"]);
    assert_eq!(
        printing(
            "words",
            indoc! {"
            See [ä.md][a] now.

            [a]: ä.md
        "}
        )?,
        ["4.00"]
    );
    assert_eq!(
        printing("words", "Visit <https://b.example/ä> for special thanks.\n")?,
        ["8.00"]
    );
    // Vale counts 5: goldmark's linkify ends a bare address before `ä`.
    assert_eq!(
        printing("words", "Visit https://b.example/ä for special thanks.\n")?,
        ["8.00"]
    );
    Ok(())
}

/// A rule that reports the words of every block of one scope.
fn words_of(scope: &str) -> String {
    formatdoc!(
        "
        extends: metric
        message: \"%s\"
        scope: {scope}
        formula: words
        condition: '> -1'
    "
    )
}

#[test]
fn each_alert_keeps_its_place_where_vale_drops_it() -> TestResult {
    // Each case lists what Vale 66bbb85 gives.
    // That is the same alerts less the ones that share a line and a column with
    // an earlier alert of the rule.
    let table = indoc! {"
        | Head | Other |
        |:--|:--|
        | one | two words |
    "};
    // Vale: 1.00.
    assert_eq!(sized(&words_of("table.cell"), table, 0)?, ["1.00", "2.00"]);
    // Vale: 2.00 and 2.00.
    assert_eq!(
        sized(
            &words_of("sentence"),
            "First sentence. `Second` starts with code. Third one.\n",
            0
        )?,
        ["2.00", "3.00", "2.00"]
    );
    // Vale: 1.00, on the line of the definition.
    assert_eq!(
        sized(
            &words_of("paragraph"),
            indoc! {"
                See [`a/b`][r].

                Two words here.

                Three words go here.

                [r]: a/b
            "},
            0
        )?,
        ["1.00", "3.00", "4.00"]
    );
    // Vale: 4.00.
    assert_eq!(
        sized(
            &words_of("paragraph"),
            indoc! {"
                First a paragraph holds `&amp;lt; marker`

                Second paragraph here reads `&lt; marker`
            "},
            0
        )?,
        ["4.00", "4.00"]
    );
    Ok(())
}

#[test]
fn an_autolink_counts_the_words_that_vale_counts() -> TestResult {
    // Vale counts 8 for the first, since the address of an email autolink is
    // not its text, and 4 for the second.
    assert_eq!(
        printing(
            "words",
            "Alan Beale <a@b.example> deserves special thanks.\n"
        )?,
        ["8.00"]
    );
    assert_eq!(
        printing("words", "Visit <https://b.example/a> for special thanks.\n")?,
        ["4.00"]
    );
    Ok(())
}

#[test]
fn the_size_of_a_code_span_reaches_a_metric_of_the_whole_file() -> TestResult {
    let whole = indoc! {"
        extends: metric
        message: \"%s\"
        formula: words
        condition: '> 2'
    "};
    let text = "Run `a`, `b`, `c` and `one two three` today.\n";
    assert_eq!(sized(whole, text, 0)?, ["3.00"]);
    assert_eq!(sized(whole, text, 1)?, ["7.00"]);
    assert_eq!(sized(whole, text, 2)?, ["11.00"]);
    Ok(())
}

#[test]
fn the_size_of_a_code_span_reaches_a_readability_score() -> TestResult {
    let rule = indoc! {"
        extends: readability
        message: \"%s\"
        grade: -100
        metrics:
          - Flesch-Kincaid
    "};
    let text = "Run `a`, `b`, `c` and `one two three` today.\n";
    let none = sized(rule, text, 0)?;
    let one = sized(rule, text, 1)?;
    assert_ne!(none, one);
    Ok(())
}

#[test]
fn words_per_sentence() -> TestResult {
    let found = messages(
        indoc! {"
            extends: metric
            message: \"%s words per sentence\"
            formula: words / sentences
            condition: '>= 4'
        "},
        "One two three four five six. Seven eight.",
    )?;
    assert_eq!(found, ["4.00 words per sentence"]);
    Ok(())
}

#[test]
fn a_contraction_and_initials() -> TestResult {
    assert_eq!(printing("words", "Don't stop the U.S. team.")?, ["5.00"]);
    Ok(())
}

#[test]
fn characters_are_letters_and_digits() -> TestResult {
    assert_eq!(printing("characters", "Ab, 12 c.")?, ["5.00"]);
    Ok(())
}

#[test]
fn a_short_sentence() -> TestResult {
    let found = messages(
        indoc! {"
            extends: metric
            message: \"%s\"
            formula: flesch_kincaid
            condition: '< 0'
        "},
        "The cat sat on the mat.",
    )?;
    assert_eq!(found, ["-1.45"]);
    Ok(())
}

#[test]
fn second_level_headings() -> TestResult {
    let source = indoc! {"
        ## One

        A.

        ## Two

        B.

        ## Three

        C.
    "};
    let found = messages(
        indoc! {"
            extends: metric
            message: \"%s\"
            formula: heading.h2
            condition: '> 1'
        "},
        source,
    )?;
    assert_eq!(found, ["3.00"]);
    Ok(())
}

#[test]
fn a_heading_count_in_a_condition() -> TestResult {
    let source = indoc! {"
        ## One

        A.

        ## Two

        B.
    "};
    let rule = |condition: &str| {
        formatdoc!(
            "
            extends: metric
            message: \"%s\"
            formula: paragraphs
            condition: '{condition}'
        "
        )
    };
    assert_eq!(messages(&rule(">= heading.h2"), source)?, ["2.00"]);
    assert_eq!(
        messages(&rule("> heading.h2"), source)?,
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn the_comments_of_a_code_file_are_measured() -> TestResult {
    let rule = Rule::from_text(
        "Team.Rule",
        "Team/Rule.yml",
        indoc! {"
            extends: metric
            message: \"%s\"
            formula: words
            condition: '> 1'
        "},
    )?;
    let source = indoc! {"
        // One two three.
        // Four five.
        fn main() {}
    "};
    let tree = parse(Language::Rust, source)?;
    let found = lint(&[rule], &tree, source, tree.language.langdex().as_slice())?;
    assert_eq!(
        found
            .iter()
            .map(|a| (a.message.as_str(), a.line))
            .collect::<Vec<_>>(),
        [("5.00", 1)]
    );
    Ok(())
}

#[test]
fn an_element_count_is_zero_with_a_scope() -> TestResult {
    let found = messages(
        indoc! {"
            extends: metric
            message: \"%s\"
            scope: paragraph
            formula: heading.h2 + paragraphs
            condition: '>= 0'
        "},
        indoc! {"
            ## One

            A b.
        "},
    )?;
    assert_eq!(found, ["0.00"]);
    Ok(())
}

#[test]
fn a_heading_is_not_measured() -> TestResult {
    let rule = indoc! {"
        extends: metric
        message: \"%s\"
        formula: words
        condition: '>= 0'
    "};
    assert_eq!(
        messages(
            rule,
            indoc! {"
        # One two three

        Four five.
    "}
        )?,
        ["2.00"]
    );
    assert_eq!(messages(rule, "# One two three\n")?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_two_sided_condition() -> TestResult {
    let found = messages(
        indoc! {"
            extends: metric
            message: \"%s\"
            formula: round(words / 3, 1)
            condition: '> 0.5 && result < 1'
        "},
        "One two.",
    )?;
    assert_eq!(found, ["0.70"]);
    Ok(())
}

#[test]
fn a_scope_measures_each_block() -> TestResult {
    let found = messages(
        indoc! {"
            extends: metric
            message: \"%s\"
            scope: paragraph
            formula: words
            condition: '> 1'
        "},
        indoc! {"
            One two three.

            Four.

            Five six.
        "},
    )?;
    assert_eq!(found, ["3.00", "2.00"]);
    Ok(())
}

#[test]
fn a_formula_cut_short() {
    let error = Rule::from_text(
        "Team.Rate",
        "Team/Rate.yml",
        indoc! {"
            extends: metric
            message: m
            formula: words /
            condition: '> 1'
        "},
    )
    .err()
    .map_or_default(|error| error.to_string());
    insta::assert_snapshot!(error, @"Team/Rate.yml: formula: rule `Team.Rate`: expected a value, found the end, at byte 7");
}

#[test]
fn an_unknown_variable_is_refused() {
    let error = Rule::from_text(
        "Team.Rate",
        "Team/Rate.yml",
        indoc! {"
            extends: metric
            message: m
            formula: wordz
            condition: '> 1'
        "},
    )
    .err()
    .map_or_default(|error| error.to_string());
    insta::assert_snapshot!(error, @"Team/Rate.yml: formula: rule `Team.Rate`: `wordz` is not a variable, at byte 0");
}

#[test]
fn a_semicolon_rate() -> TestResult {
    let rule = indoc! {"
        extends: metric
        message: \"%s semicolons per 1,000 words, over 3: split the sentences.\"
        nonword: true
        tokens: [';']
        formula: occurrences / words * 1000
        condition: '> 3'
    "};
    let found = messages(rule, "One; two; three four five six seven eight nine ten.")?;
    assert_eq!(
        found,
        ["200.00 semicolons per 1,000 words, over 3: split the sentences."]
    );
    Ok(())
}

#[test]
fn a_semicolon_with_word_boundaries() -> TestResult {
    let rule = indoc! {"
        extends: metric
        message: m
        tokens: [';']
        formula: occurrences / words * 1000
        condition: '> 3'
    "};
    assert_eq!(
        messages(rule, "One; two; three four five six seven eight nine ten.")?,
        Vec::<String>::new()
    );
    Ok(())
}

/// Where a `metric` alert on a block points, for a paragraph and for list
/// items, a nested one among them.
///
/// hakkiri points at the first byte of the measured node, past its bullet.
/// Vale 66bbb85 points at column 1 of the block's last line, at lines 3, 6, 9
/// and 11 of this input. Both count the nested item as its own block, so the
/// item `Short.` stays under the limit.
#[test]
fn a_metric_alert_points_at_the_first_byte_of_its_node() -> TestResult {
    let source = indoc! {"
        One two three
        four five six
        seven eight.

        - Item one two
          three four five.
        - Short.
          - Nested one two
            three four five.
        - Last item one
          two three four.
    "};
    let rules = [
        Rule::from_text(
            "Team.Paragraph",
            "Team/Paragraph.yml",
            indoc! {"
                extends: metric
                message: \"%s\"
                scope: paragraph
                formula: words
                condition: '> 3'
            "},
        )?,
        Rule::from_text(
            "Team.ListItem",
            "Team/ListItem.yml",
            indoc! {"
                extends: metric
                message: \"%s\"
                scope: list
                formula: words
                condition: '> 3'
            "},
        )?,
    ];
    let tree = parse(Language::Markdown, source)?;
    let mut found: Vec<(String, usize, usize)> =
        lint(&rules, &tree, source, tree.language.langdex().as_slice())?
            .into_iter()
            .map(|alert| (alert.rule, alert.line, alert.first_column))
            .collect();
    found.sort_by_key(|(_, line, _)| *line);
    assert_eq!(
        found,
        [
            ("Team.Paragraph".to_owned(), 1, 1),
            ("Team.ListItem".to_owned(), 5, 3),
            ("Team.ListItem".to_owned(), 8, 5),
            ("Team.ListItem".to_owned(), 10, 3),
        ]
    );
    Ok(())
}
