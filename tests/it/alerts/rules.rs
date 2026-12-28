//! Split integration tests for `alerts`.

use rstest::rstest;

use super::*;

#[test]
fn two_rules_at_one_place_keep_their_order() -> TestResult {
    let flag = |token: &str| {
        formatdoc!(
            "
        extends: existence
        message: m
        tokens: [{token}]
    "
        )
    };
    let (b, a) = (flag("very"), flag("very"));
    let found = alerts(
        &[("Team.B", &b), ("Team.A", &a)],
        "a.md",
        "It is very good.",
    )?;
    assert_eq!(
        found
            .iter()
            .map(|alert| alert.header.name.as_str())
            .collect::<Vec<_>>(),
        ["Team.B", "Team.A"]
    );
    Ok(())
}

#[test]
fn a_list_item_inside_a_quote() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            scope: [list, blockquote]
            tokens: [marker]
        "},
        "> - A marker\n",
    )?;
    assert_eq!(found.len(), 1, "{found:?}");
    Ok(())
}

#[test]
fn a_limit_of_one() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            ignorecase: true
            tokens: [very]
            limit: 1
        "},
        "Very good, very fast.",
    )?;
    assert_eq!(found.iter().map(place).collect::<Vec<_>>(), [(1, 1, 4)]);
    Ok(())
}

#[test]
fn nested_repeats_with_a_lookahead() -> TestResult {
    let slow = indoc! {"
        extends: existence
        message: m
        nonword: true
        tokens: ['(a+)+(?=b)c']
    "};
    let other = indoc! {"
        extends: existence
        message: other
        tokens: [marker]
    "};
    let source = formatdoc!(
        "
        {}

        A marker.
    ",
        "a".repeat(50_000)
    );
    let found = alerts(
        &[("Team.Slow", slow), ("Team.Other", other)],
        "a.md",
        &source,
    )?;
    let [slow, other] = found.as_slice() else {
        return Err(format!("expected two alerts: {found:?}").into());
    };
    assert_eq!(slow.header.name, "Team.Slow");
    assert_eq!(slow.header.level, Level::Error);
    assert!(slow.message.contains("backtrack limit"), "{}", slow.message);
    assert_eq!(place(slow), (1, 1, 1));
    assert_eq!((other.header.name.as_str(), other.line), ("Team.Other", 3));
    Ok(())
}

#[test]
fn a_word_and_a_longer_word() -> TestResult {
    let found = markdown(
        indoc! {r#"
            extends: existence
            message: "'%s'"
            tokens: [cat]
        "#},
        "A cat and a category.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.matched.as_str()).collect::<Vec<_>>(),
        ["cat"]
    );
    Ok(())
}

#[test]
fn punctuation_with_nonword() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            nonword: true
            tokens: ['!']
        "},
        "Wow! Great!",
    )?;
    assert_eq!(found.len(), 2, "{found:?}");
    Ok(())
}

#[test]
fn a_word_before_a_token() -> TestResult {
    let found = markdown(
        indoc! {r"
            extends: existence
            message: m
            raw: ['\bvery\s+']
            tokens: [good]
        "},
        "It is very good.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.matched.as_str()).collect::<Vec<_>>(),
        ["very good"]
    );
    Ok(())
}

#[test]
fn an_adverb_list_with_an_exception() -> TestResult {
    let found = markdown(
        indoc! {r"
            extends: existence
            message: m
            tokens: ['\w+ly']
            exceptions: [only]
        "},
        "It only barely works.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.matched.as_str()).collect::<Vec<_>>(),
        ["barely"]
    );
    Ok(())
}

#[test]
fn a_word_inside_an_accepted_phrase() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: [culpa]
            exceptions: ['mea culpa']
        "},
        "A mea culpa and a culpa.",
    )?;
    assert_eq!(found.iter().map(place).collect::<Vec<_>>(), [(1, 19, 23)]);
    Ok(())
}

#[test]
fn a_word_inside_overlapping_phrases() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: [c]
            exceptions: ['a b', 'b c']
        "},
        "a b c",
    )?;
    assert_eq!(found, Vec::<Alert>::new());
    Ok(())
}

#[test]
fn a_word_inside_nested_phrases() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: [c]
            exceptions: ['a b', 'a b c']
        "},
        "a b c",
    )?;
    assert_eq!(found, Vec::<Alert>::new());
    Ok(())
}

#[test]
fn a_phrase_exception_ignores_case() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: [culpa]
            exceptions: ['Mea Culpa']
        "},
        "A mea culpa.",
    )?;
    assert_eq!(found, Vec::<Alert>::new());
    Ok(())
}

#[test]
fn a_phrase_search_that_gives_up_is_one_error() -> TestResult {
    let found = markdown(
        indoc! {r"
            extends: existence
            message: m
            nonword: true
            tokens: [a]
            exceptions: ['(a|aa)+(?=b)\s', '(a|aa)+(?=b)\s\s']
        "},
        &"a".repeat(50_000),
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(alert.header.level, Level::Error);
    assert!(
        alert.message.contains("backtrack limit"),
        "{}",
        alert.message
    );
    Ok(())
}

#[test]
fn many_matches_inside_many_phrase_spans() -> TestResult {
    let source = format!("{}\n", "a ".repeat(50_000));
    let start = Instant::now();
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            tokens: [a]
            exceptions: ['a a']
        "},
        &source,
    )?;
    let took = start.elapsed();
    eprintln!("50,000 matches in 50,000 phrase spans: {took:?}");
    assert_eq!(found, Vec::<Alert>::new());
    assert!(took < Duration::from_secs(5), "{took:?}");
    Ok(())
}

#[test]
fn a_phrase_that_holds_a_shorter_key() -> TestResult {
    let found = markdown(
        indoc! {r#"
            extends: substitution
            message: "Use '%s' instead of '%s'."
            ignorecase: true
            swap: {in order to: to, order: sequence}
        "#},
        "In order to win.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["Use 'to' instead of 'In order to'."]
    );
    Ok(())
}

#[test]
fn a_name_in_two_spellings() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: substitution
            message: m
            ignorecase: true
            swap: {github: GitHub}
        "},
        "Use GitHub and github.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.matched.as_str()).collect::<Vec<_>>(),
        ["github"]
    );
    Ok(())
}

#[test]
fn a_sentence_that_starts_with_the_key() -> TestResult {
    let found = markdown(
        indoc! {r#"
            extends: substitution
            message: "Use '%s' instead of '%s'."
            capitalize: true
            ignorecase: true
            swap: {utilize: use}
        "#},
        "Utilize it.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["Use 'Use' instead of 'Utilize'."]
    );
    Ok(())
}

#[test]
fn a_match_that_starts_with_a_digit_is_not_capitalized() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: substitution
            message: \"Use '%s' instead of '%s'.\"
            capitalize: true
            nonword: true
            swap: {'\\d+st': first}
        "},
        "Take 1st.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["Use 'first' instead of '1st'."]
    );
    Ok(())
}

#[test]
fn a_verb_kept_from_a_match_across_a_line_wrap() -> TestResult {
    let found = markdown(
        indoc! {r#"
            extends: substitution
            message: "Use '%s' instead of '%s'."
            swap: {'(\w+) out of': '$1 from'}
        "#},
        indoc! {"
            Jump
            out of it."},
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["Use 'Jump from' instead of 'Jump out of'."]
    );
    Ok(())
}

#[test]
fn a_verb_kept_from_the_match() -> TestResult {
    let found = markdown(
        indoc! {r#"
            extends: substitution
            message: "Use '%s' instead of '%s'."
            swap: {'(\w+) out of': '$1 from'}
        "#},
        "Jump out of it.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["Use 'Jump from' instead of 'Jump out of'."]
    );
    Ok(())
}

#[test]
fn matches_inside_words() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: occurrence
            message: \"%d endings\"
            max: 1
            token: 'ing\\b'
        "},
        "Going and coming.",
    )?;
    assert_eq!(
        found.iter().map(|a| a.message.as_str()).collect::<Vec<_>>(),
        ["2 endings"]
    );
    Ok(())
}

#[test]
fn too_few_matches() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: occurrence
            message: \"%d uses\"
            scope: paragraph
            min: 2
            token: '\\bthe\\b'
        "},
        "A cat sat.",
    )?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(
        (alert.message.as_str(), alert.matched.as_str()),
        ("0 uses", "A")
    );
    assert_eq!(alert.first_column, 1);
    Ok(())
}

#[test]
fn a_code_span_is_no_match() -> TestResult {
    let found = markdown(
        indoc! {"
            extends: existence
            message: m
            nonword: true
            tokens: ['x']
        "},
        "Run `cargo` now.",
    )?;
    assert_eq!(found, Vec::<Alert>::new());
    Ok(())
}

#[test]
fn a_match_across_a_code_span_is_a_match() -> TestResult {
    let rule = indoc! {"
        extends: existence
        message: m
        nonword: true
        tokens: ['Run [^.]*now']
    "};
    let found = markdown(rule, "Run `cargo test` now.")?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(alert.matched, "Run x now");
    Ok(())
}

#[rstest]
#[case::starts_in_code(r"[^ ]+ now")]
#[case::ends_in_code(r"Run [^ ]+")]
fn a_match_that_starts_or_ends_on_a_code_span_is_no_match(#[case] token: &str) -> TestResult {
    let rule = formatdoc!(
        "
        extends: existence
        message: m
        nonword: true
        tokens: ['{token}']
    "
    );
    assert_eq!(markdown(&rule, "Run `cargo` now.")?, Vec::<Alert>::new());
    Ok(())
}

#[rstest]
#[case::three_spans("Run `a`, `b`, `c` and `one two three` today.\n")]
#[case::four_word_span("Two words `four word span` more.\n")]
fn an_occurrence_counts_no_code_span(#[case] source: &str) -> TestResult {
    let rule = |token: &str| {
        formatdoc!(
            r#"
            extends: occurrence
            message: "%d"
            scope: sentence
            max: 2
            token: '{token}'
        "#
        )
    };
    let count = |token: &str| -> Result<Vec<String>, Box<dyn Error>> {
        Ok(markdown(&rule(token), source)?
            .into_iter()
            .map(|alert| alert.message)
            .collect())
    };
    assert_eq!(count(r"(?:\b\w+\b|\*+)")?, ["3"]);
    assert_eq!(count(r"\b\w+\b")?, ["3"]);
    Ok(())
}

#[test]
fn a_match_in_code_is_not_counted() -> TestResult {
    let found = markdown(&occurrence("x", "max: 1"), "A box, `cargo` and `make`.")?;
    assert_eq!(found, Vec::<Alert>::new());
    Ok(())
}

#[test]
fn a_match_outside_code_is_counted_and_pointed_at() -> TestResult {
    let found = markdown(&occurrence("x", "max: 1"), "A box, `cargo` and an ox.")?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(
        (alert.message.as_str(), alert.matched.as_str()),
        ("2 found", "x")
    );
    assert_eq!(place(alert), (1, 5, 5));
    Ok(())
}

#[test]
fn matches_of_blanks_point_at_the_first_word() -> TestResult {
    let found = markdown(&occurrence("'[ ]'", "min: 3"), "One two three.")?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(
        (alert.message.as_str(), alert.matched.as_str()),
        ("2 found", "One")
    );
    Ok(())
}

#[test]
fn a_match_in_code_does_not_meet_a_minimum() -> TestResult {
    let found = markdown(&occurrence("x", "min: 1"), "Run `cargo` now.")?;
    let [alert] = found.as_slice() else {
        return Err(format!("expected one alert: {found:?}").into());
    };
    assert_eq!(
        (alert.message.as_str(), alert.matched.as_str()),
        ("0 found", "Run")
    );
    Ok(())
}

#[test]
fn a_match_at_the_end_of_a_long_line() -> TestResult {
    let source = format!("{}marker\n", "a ".repeat(24_997));
    let start = Instant::now();
    let found = alerts(&MARKER_RULES, "a.md", &source)?;
    eprintln!("a 50,000-character line: {:?}", start.elapsed());
    assert_eq!(
        per_rule(&found),
        [
            ("Team.Existence", 1),
            ("Team.Substitution", 1),
            ("Team.Metric", 1),
            ("Team.Occurrence", 1)
        ]
    );
    assert!(found.iter().all(|alert| {
        place(alert)
            == if alert.header.name == "Team.Metric" { (1, 1, 1) } else { (1, 49_995, 50_000) }
    }));
    Ok(())
}

#[test]
fn sixty_thousand_lines() -> TestResult {
    let source = "A marker.\n".repeat(60_000);
    let start = Instant::now();
    let found = alerts(&MARKER_RULES, "a.md", &source)?;
    eprintln!("a 60,000-line file: {:?}", start.elapsed());
    assert_eq!(
        per_rule(&found),
        [
            ("Team.Existence", 60_000),
            ("Team.Substitution", 60_000),
            ("Team.Metric", 1),
            ("Team.Occurrence", 1)
        ]
    );
    assert_eq!(found.last().map(|alert| alert.line), Some(60_000));
    Ok(())
}
