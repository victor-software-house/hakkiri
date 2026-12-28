//! Rule files into rules: the patterns each check assembles from its fields,
//! compiled once.
//!
//! The assembly follows Vale 3.26.0: a word template or a plain one, the
//! `raw` text before or after it, and one flag for case.

use std::{
    cmp::Reverse,
    path::{Path, PathBuf},
};

use super::{
    Action, Capitalization, Case, Check, Conditional, Consistency, Exceptions, Existence, Form,
    Header, LoadError, LoadProblem, Metric, Occurrence, Readability, Recipe, Repetition, Rule,
    Score, Sequence, Spelling, Substitution, Swap, TestCase, Token, affix,
    field::Flag,
    level_of, package,
    schema::{
        CapitalizationFields, ConditionalFields, ConsistencyFields, ExistenceFields, MetricFields,
        OccurrenceFields, ReadabilityFields, RepetitionFields, SequenceFields, SpellingFields,
        SubstitutionFields, TokenFields,
    },
};
use crate::{
    formula::Formula,
    metric::{self, TokenCount},
    pattern::{Pattern, PatternError},
    scope::Selector,
    sequence::{sentence_scope, upos},
    strcase::{Sentence, Style, Title, WORD},
    term::lowercase_literals,
};

/// Where a rule came from, for the errors that name it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Source<'a> {
    /// The rule's name, such as `Team.Filler`.
    pub(super) name: &'a str,
    /// The rule's file.
    pub(super) file: &'a str,
    /// The package that contains the rule, when it was read in one.
    pub(super) package: Option<&'a Path>,
    /// The package folders of the project, which the built-in rule
    /// `Vale.Spelling` reads its dictionaries and word lists from.
    pub(super) folders: &'a [PathBuf],
    /// The accepted terms of the project's vocabularies, which a rule that
    /// reads them takes as exceptions.
    pub(super) accepted: &'a [String],
}

impl Source<'_> {
    pub(super) fn problem(&self, field: &str, message: String) -> LoadError {
        LoadError {
            problems: vec![LoadProblem::at(self.file, None, None, field, message)],
        }
    }

    /// Parses the formula `text` of `field`, whose variables are those that
    /// `known` accepts.
    fn formula(
        &self,
        field: &str,
        text: &str,
        known: impl Fn(&str) -> bool,
    ) -> Result<Formula, LoadError> {
        Formula::parse(text, &known)
            .map_err(|error| self.problem(field, format!("rule `{}`: {error}", self.name)))
    }

    /// Compiles `pattern`, assembled from the `parts` of `field`.
    ///
    /// When it does not compile, the first part that does not compile alone
    /// is the one the error reports. When every part does, the fault is in how
    /// they combine, and the error reports the whole pattern.
    fn compile(&self, field: &str, pattern: &str, parts: &[&str]) -> Result<Pattern, LoadError> {
        Pattern::new(pattern).map_err(|combined| {
            let blamed = parts
                .iter()
                .filter(|part| !part.trim().is_empty())
                .find_map(|part| Pattern::new(part).err())
                .unwrap_or(combined);
            self.problem(field, format!("rule `{}`: {blamed}", self.name))
        })
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Boundaries {
    Word,
    Free,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum CaseFold {
    Sensitive,
    Insensitive,
}

fn template_for(nonword: &Flag, ignorecase: &Flag, body: &str) -> String {
    let boundaries = if nonword.is_on() { Boundaries::Free } else { Boundaries::Word };
    let case_fold = if ignorecase.is_on() { CaseFold::Insensitive } else { CaseFold::Sensitive };
    template(boundaries, case_fold, body)
}

/// The text a flag-and-word template wraps its alternatives in.
fn template(boundaries: Boundaries, case_fold: CaseFold, body: &str) -> String {
    let prefix = if case_fold == CaseFold::Insensitive { "(?i)" } else { "" };
    if boundaries == Boundaries::Word {
        format!(r"{prefix}(?m)\b(?:{body})\b")
    } else {
        format!("{prefix}(?m)(?:{body})")
    }
}

/// `pattern`, where each run of spaces between words also matches a line wrap.
///
/// A space keeps its meaning inside a character class, after a backslash or
/// before a quantifier.
/// So does every space in a free-spacing pattern.
fn wrap_spaces(pattern: &str) -> String {
    if !pattern.contains([' ', '\t']) || pattern.contains("(?x") {
        return pattern.to_owned();
    }
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                out.push(c);
                out.extend(chars.next());
            }
            _ if in_class => {
                in_class = c != ']';
                out.push(c);
            }
            '[' => {
                in_class = true;
                out.push(c);
            }
            ' ' | '\t' => {
                let mut run = String::from(c);
                while let Some(next) = chars.next_if(|next| matches!(next, ' ' | '\t')) {
                    run.push(next);
                }
                if chars
                    .peek()
                    .is_some_and(|next| matches!(next, '*' | '+' | '?' | '{'))
                {
                    out.push_str(&run);
                } else {
                    out.push_str(r"\s+");
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Whether `term` has no regular expression syntax, a period apart.
fn literal_term(term: &str) -> bool {
    !term.chars().any(|c| {
        matches!(
            c,
            '\\' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$'
        )
    })
}

/// An exception as a pattern: a plain term has its periods escaped, and the
/// space between its words matches a line wrap too.
pub(crate) fn term_pattern(term: &str) -> String {
    let term = if literal_term(term) { term.replace('.', r"\.") } else { term.to_owned() };
    wrap_runs(&term)
}

/// `text` with each run of spaces and tabs as `\s+`.
fn wrap_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t') {
            if !in_run {
                out.push_str(r"\s+");
            }
            in_run = true;
        } else {
            in_run = false;
            out.push(c);
        }
    }
    out
}

/// The patterns of a rule's `exceptions`.
///
/// The words come longest first, so an alternation prefers the longer term,
/// and each keeps its own case.
/// The phrases are the terms of more than one word, matched without regard to
/// case, so a match inside one is held back too.
fn exceptions(source: &Source<'_>, terms: &[String]) -> Result<Exceptions, LoadError> {
    exceptions_with(terms, |pattern, parts| {
        source.compile("exceptions", pattern, parts)
    })
}

/// The exceptions of `terms`, with no rule to name in an error.
pub(super) fn exceptions_of(terms: &[String]) -> Result<Exceptions, PatternError> {
    exceptions_with(terms, |pattern, _| Pattern::new(pattern))
}

/// The exceptions of `terms`, each pattern compiled by `compile` from the
/// pattern and the terms it is made of.
fn exceptions_with<E>(
    terms: &[String],
    compile: impl Fn(&str, &[&str]) -> Result<Pattern, E>,
) -> Result<Exceptions, E> {
    if terms.is_empty() {
        return Ok(Exceptions::default());
    }
    let alternatives = kept_words(terms);
    let parts: Vec<&str> = terms.iter().map(String::as_str).collect();
    let words = compile(
        &template(
            Boundaries::Word,
            CaseFold::Sensitive,
            &alternatives.join("|"),
        ),
        &parts,
    )?;
    let phrases = terms
        .iter()
        .filter(|term| term.contains([' ', '\t']) || term.contains(r"\s"))
        .map(|term| {
            let pattern = format!(r"(?i)\b(?:{})\b", term_pattern(term));
            compile(&pattern, &[term.as_str()])
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Exceptions {
        words: Some(words),
        phrases,
    })
}

/// A rule's own `exceptions`, then the accepted terms when the rule reads
/// them, before either is rewritten and sorted.
fn with_accepted(source: &Source<'_>, own: &[String], vocab: &Flag) -> Vec<String> {
    let mut terms = own.to_vec();
    if vocab.is_on() {
        terms.extend(source.accepted.iter().cloned());
    }
    terms
}

/// The pattern an `existence` rule, or the tokens of a `metric` rule, match
/// with.
fn tokens_pattern(
    source: &Source<'_>,
    raw: &[String],
    tokens: &[String],
    append: &Flag,
    nonword: &Flag,
    ignorecase: &Flag,
) -> Result<Pattern, LoadError> {
    let parsed: Vec<String> = tokens
        .iter()
        .filter(|token| !token.trim().is_empty())
        .map(|token| wrap_spaces(token))
        .collect();
    let raw_text = raw.concat();
    let effective = if nonword.is_on() || tokens.is_empty() {
        Boundaries::Free
    } else {
        Boundaries::Word
    };
    let body = template(effective, CaseFold::Sensitive, &parsed.join("|"));
    let joined = if append.is_on() {
        format!("{body}{raw_text}")
    } else {
        format!("{raw_text}{body}")
    };
    let pattern = if ignorecase.is_on() { format!("(?i){joined}") } else { joined };
    let parts: Vec<&str> = parsed
        .iter()
        .map(String::as_str)
        .chain(raw.iter().map(String::as_str))
        .collect();
    source.compile("tokens", &pattern, &parts)
}

fn existence(source: &Source<'_>, fields: &ExistenceFields) -> Result<Existence, LoadError> {
    let tokens = affix::expand(
        source,
        "tokens",
        fields.affix.as_str(),
        fields.tokens.as_slice(),
    )?;
    let own = fields.exceptions.as_slice();
    let terms = if fields.nonword.is_on() {
        own.to_vec()
    } else {
        with_accepted(source, own, &fields.vocab)
    };
    Ok(Existence {
        pattern: tokens_pattern(
            source,
            fields.raw.as_slice(),
            &tokens,
            &fields.append,
            &fields.nonword,
            &fields.ignorecase,
        )?,
        exceptions: exceptions(source, &terms)?,
    })
}

/// Whether `value` has a `$` and a digit, a reference to a group of the key.
fn has_group_reference(value: &str) -> bool {
    value.match_indices('$').any(|(index, _)| {
        value
            .get(index + 1..)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_digit())
    })
}

fn substitution(
    source: &Source<'_>,
    fields: &SubstitutionFields,
) -> Result<Substitution, LoadError> {
    let written: Vec<String> = fields
        .swap
        .entries()
        .iter()
        .map(|(key, _)| key.clone())
        .collect();
    let keys = affix::expand(source, "swap", fields.affix.as_str(), &written)?;
    let mut swaps: Vec<Swap> = fields
        .swap
        .entries()
        .iter()
        .zip(keys)
        .map(|((_, value), key)| Swap {
            key,
            replacement: value.clone(),
        })
        .collect();
    swaps.sort_by_key(|swap| Reverse(swap.key.len()));
    let alternatives: Vec<String> = swaps
        .iter()
        .enumerate()
        .map(|(index, swap)| format!("(?P<{}{index}>{})", Swap::GROUP, wrap_spaces(&swap.key)))
        .collect();
    let pattern = template_for(&fields.nonword, &fields.ignorecase, &alternatives.join("|"));
    let keys: Vec<&str> = swaps.iter().map(|swap| swap.key.as_str()).collect();
    let expanders = swaps
        .iter()
        .map(|swap| {
            if !has_group_reference(&swap.replacement) {
                return Ok(None);
            }
            // The key as the main pattern reads it, spaces matching a line
            // wrap included, and held to the whole match.
            let flags = if fields.ignorecase.is_on() { "(?m)(?i)" } else { "(?m)" };
            let key = format!(r"{flags}\A(?:{})\z", wrap_spaces(&swap.key));
            source.compile("swap", &key, &[&swap.key]).map(Some)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Substitution {
        pattern: source.compile("swap", &pattern, &keys)?,
        swaps,
        expanders,
        exceptions: exceptions(
            source,
            &with_accepted(source, fields.exceptions.as_slice(), &fields.vocab),
        )?,
        capitalize: fields.capitalize.is_on(),
        ignorecase: fields.ignorecase.is_on(),
        terms: false,
    })
}

fn occurrence(source: &Source<'_>, fields: &OccurrenceFields) -> Result<Occurrence, LoadError> {
    let token = fields.token.as_str();
    let pattern = if fields.ignorecase.is_on() {
        format!("(?i)(?:{token})")
    } else {
        format!("(?:{token})")
    };
    Ok(Occurrence {
        pattern: source.compile("token", &pattern, &[token])?,
        max: fields.max.get(),
        min: fields.min.get(),
    })
}

fn metric(source: &Source<'_>, fields: &MetricFields) -> Result<Metric, LoadError> {
    let empty = fields.tokens.as_slice().is_empty() && fields.raw.as_slice().is_empty();
    let counted = if empty { TokenCount::Absent } else { TokenCount::Present };
    let tokens = if counted == TokenCount::Present {
        Some(Existence {
            pattern: tokens_pattern(
                source,
                fields.raw.as_slice(),
                fields.tokens.as_slice(),
                &fields.append,
                &fields.nonword,
                &fields.ignorecase,
            )?,
            exceptions: exceptions(source, fields.exceptions.as_slice())?,
        })
    } else {
        None
    };
    let formula = source.formula("formula", &read_headings(fields.formula.as_str()), |name| {
        metric::is_variable(name, counted)
    })?;
    (!formula.is_truth()).then_some(()).ok_or_else(|| {
        source.problem(
            "formula",
            format!(
                "rule `{}`: the formula gives {}, and a metric needs a number",
                source.name,
                metric::describe(&formula)
            ),
        )
    })?;
    let condition = source.formula(
        "condition",
        &format!(
            "{} {}",
            metric::LEFT,
            read_headings(fields.condition.as_str())
        ),
        |name| metric::is_condition_variable(name, counted),
    )?;
    (!condition.is_number())
        .then_some(Metric {
            formula,
            condition,
            tokens,
        })
        .ok_or_else(|| {
            source.problem(
                "condition",
                format!(
                    "rule `{}`: the condition must compare the result, such as `> 4`",
                    source.name
                ),
            )
        })
}

/// Whether `pattern` has a capture group.
/// That is a `(` that is not escaped, not in a character class and not the
/// start of an extension such as `(?:`, or a named group.
fn has_capture_group(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut in_class = false;
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 1,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'(' if !in_class => {
                let rest = pattern.get(at + 2..).unwrap_or_default();
                let capturing = bytes.get(at + 1) != Some(&b'?')
                    || rest.starts_with("P<")
                    || (rest.starts_with('<')
                        && !rest.starts_with("<=")
                        && !rest.starts_with("<!"));
                if capturing {
                    return true;
                }
            }
            _ => {}
        }
        at += 1;
    }
    false
}

fn conditional(source: &Source<'_>, fields: &ConditionalFields) -> Result<Conditional, LoadError> {
    if !fields.within.as_str().is_empty() {
        return Err(source.problem(
            "in",
            format!(
                "rule `{}`: `in` names a View scope, and hakkiri has no Views",
                source.name
            ),
        ));
    }
    for (field, pattern) in [("first", &fields.first), ("second", &fields.second)] {
        if pattern.as_str().is_empty() {
            return Err(source.problem(
                field,
                format!(
                    "rule `{}`: `{field}` has nothing to match, so the pattern would match at \
                     every position",
                    source.name
                ),
            ));
        }
    }
    let ignorecase = fields.ignorecase.is_on();
    let compile = |field: &str, pattern: &str| {
        let written = if ignorecase { format!("(?i){pattern}") } else { pattern.to_owned() };
        let compiled = source.compile(field, &written, &[pattern])?;
        if matches!(compiled.is_match(""), Ok(true)) {
            return Err(source.problem(
                field,
                format!(
                    "rule `{}`: `{field}` matches the empty string, so the pattern would match \
                     at every position",
                    source.name
                ),
            ));
        }
        Ok(compiled)
    };
    let second = fields.second.as_str();
    Ok(Conditional {
        first: compile("first", fields.first.as_str())?,
        second: compile("second", second)?,
        defines: has_capture_group(second),
        ignorecase,
        exceptions: exceptions(
            source,
            &with_accepted(source, fields.exceptions.as_slice(), &fields.vocab),
        )?,
    })
}

/// One pattern for each pair of a `consistency` rule, by key.
///
/// A pair matches as `existence` tokens do, its two forms as groups, and a
/// space in a form matches a line wrap too.
fn consistency(source: &Source<'_>, fields: &ConsistencyFields) -> Result<Consistency, LoadError> {
    let mut entries: Vec<&(String, String)> = fields.either.entries().iter().collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    let pairs = entries
        .into_iter()
        .map(|(first, second)| {
            let body = format!(
                "(?P<{form}0>{})|(?P<{form}1>{})",
                wrap_spaces(first),
                wrap_spaces(second),
                form = Consistency::FORM
            );
            let pattern = template_for(&fields.nonword, &fields.ignorecase, &body);
            source.compile("either", &pattern, &[first, second])
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Consistency { pairs })
}

/// The pattern of a `repetition` rule: its tokens in one group, with no word
/// template.
fn repetition(source: &Source<'_>, fields: &RepetitionFields) -> Result<Repetition, LoadError> {
    // A blank token is left out, as an `existence` rule leaves it out, since
    // it would match the empty string at every position.
    let tokens: Vec<&str> = fields
        .tokens
        .as_slice()
        .iter()
        .map(String::as_str)
        .filter(|token| !token.trim().is_empty())
        .collect();
    let group = format!("({})", tokens.join("|"));
    let pattern = if fields.ignorecase.is_on() { format!("(?i){group}") } else { group };
    Ok(Repetition {
        pattern: source.compile("tokens", &pattern, &tokens)?,
        max: fields.max.get(),
        ignorecase: fields.ignorecase.is_on(),
        letters: if fields.alpha.is_on() {
            Some(source.compile("alpha", r"\A\p{L}+\z", &[])?)
        } else {
            None
        },
        exceptions: exceptions(
            source,
            &with_accepted(source, fields.exceptions.as_slice(), &fields.vocab),
        )?,
    })
}

fn readability(source: &Source<'_>, fields: &ReadabilityFields) -> Result<Readability, LoadError> {
    let names = fields.metrics.as_slice();
    if names.is_empty() {
        return Err(source.problem(
            "metrics",
            format!(
                "rule `{}`: `metrics` lists no score: use one or more of {}",
                source.name,
                score_names()
            ),
        ));
    }
    let mut scores = Vec::new();
    for name in names {
        let score = Score::named(name).ok_or_else(|| {
            source.problem(
                "metrics",
                format!(
                    "rule `{}`: `{name}` is not a score hakkiri knows: use one of {}",
                    source.name,
                    score_names()
                ),
            )
        })?;
        if !scores.contains(&score) {
            scores.push(score);
        }
    }
    Ok(Readability {
        scores,
        grade: fields.grade.get(),
    })
}

/// The names a `metrics` list accepts, as a list for an error.
fn score_names() -> String {
    Score::ALL.map(Score::name).join(", ")
}

/// `formula` with `heading.h2` written as the variable `heading_h2`.
fn read_headings(formula: &str) -> String {
    (1..=6).fold(formula.to_owned(), |text, depth| {
        text.replace(&format!("heading.h{depth}"), &format!("heading_h{depth}"))
    })
}

/// The `exceptions` of a `capitalization` rule as the words its converters
/// keep as written: each as an `exceptions` pattern reads it, longest first.
fn kept_words(terms: &[String]) -> Vec<String> {
    let mut longest_first: Vec<&String> = terms.iter().collect();
    longest_first.sort_by_key(|term| Reverse(term.len()));
    longest_first
        .into_iter()
        .map(|term| {
            let pattern = term_pattern(term);
            if pattern.starts_with("(?i)") { pattern } else { format!("(?-i){pattern}") }
        })
        .collect()
}

/// The error of a pattern that a converter refused, for the field it reads.
fn refused(source: &Source<'_>, field: &str, error: &PatternError) -> LoadError {
    source.problem(field, format!("rule `{}`: {error}", source.name))
}

fn capitalization(
    source: &Source<'_>,
    fields: &CapitalizationFields,
) -> Result<Capitalization, LoadError> {
    let style = match fields.style.as_str() {
        "" | "AP" => Style::Ap,
        "Chicago" => Style::Chicago,
        other => {
            return Err(source.problem(
                "style",
                format!(
                    "rule `{}`: `{other}` is not a style: use AP or Chicago",
                    source.name
                ),
            ));
        }
    };
    let matching = fields.pattern.as_str();
    if matching.is_empty() {
        return Err(source.problem(
            "match",
            format!(
                "rule `{}`: `match` is empty, so every text would pass: use $title, $sentence, \
                 $lower, $upper or a pattern",
                source.name
            ),
        ));
    }
    let terms = with_accepted(source, fields.exceptions.as_slice(), &fields.vocab);
    let exceptions = exceptions(source, &terms)?;
    let kept = kept_words(&terms);
    let prefix = fields.prefix.as_str();
    if !prefix.is_empty() {
        source.compile("prefix", prefix, &[prefix])?;
    }
    let case = match matching {
        "$title" => Case::Title(
            Title::new(style, &kept, prefix).map_err(|error| refused(source, "prefix", &error))?,
        ),
        "$sentence" => Case::Sentence(
            Sentence::new(&kept, prefix, fields.indicators.as_slice())
                .map_err(|error| refused(source, "exceptions", &error))?,
        ),
        "$lower" => Case::Lower,
        "$upper" => Case::Upper,
        other => Case::Pattern(source.compile("match", other, &[other])?),
    };
    let threshold = fields.threshold.get();
    let words = match &exceptions.words {
        Some(words) => source.compile("exceptions", &format!("{}|{WORD}", words.source()), &[])?,
        None => source.compile("exceptions", WORD, &[])?,
    };
    Ok(Capitalization {
        case,
        // A threshold of 0 would disable the rule, so it reads as unset.
        threshold: if threshold == 0.0 { 0.8 } else { threshold },
        exceptions: exceptions.words,
        words,
    })
}

/// The fields every check type has, and the check built from the rest.
macro_rules! rule_of {
    ($source:expr, $fields:expr, $check:expr) => {
        rule_of!($source, $fields, $check, $fields.scope.as_slice())
    };
    ($source:expr, $fields:expr, $check:expr, $scope:expr) => {{
        let fields = $fields;
        let scope = Selector::parse($scope).map_err(|refused| {
            $source.problem("scope", format!("rule `{}`: {refused}", $source.name))
        })?;
        Rule {
            header: Header {
                name: $source.name.to_owned(),
                level: level_of(fields.level.as_str()),
                link: fields.link.as_str().to_owned(),
                action: fields.action.as_ref().map(|action| Action {
                    name: action.name.as_str().to_owned(),
                    params: action.params.as_slice().to_vec(),
                }),
            },
            message: fields.message.as_str().to_owned(),
            description: fields.description.as_str().to_owned(),
            limit: fields.limit.get(),
            scope,
            tests: fields.tests.iter().map(TestCase::from).collect(),
            check: $check,
            recipe: Recipe::Fixed,
        }
    }};
}

pub(super) fn existence_rule(
    source: &Source<'_>,
    fields: &ExistenceFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Existence(existence(source, fields)?)
    ))
}

pub(super) fn substitution_rule(
    source: &Source<'_>,
    fields: &SubstitutionFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Substitution(substitution(source, fields)?)
    ))
}

pub(super) fn occurrence_rule(
    source: &Source<'_>,
    fields: &OccurrenceFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Occurrence(occurrence(source, fields)?)
    ))
}

pub(super) fn metric_rule(source: &Source<'_>, fields: &MetricFields) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Metric(metric(source, fields)?)
    ))
}

pub(super) fn readability_rule(
    source: &Source<'_>,
    fields: &ReadabilityFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Readability(readability(source, fields)?)
    ))
}

pub(super) fn repetition_rule(
    source: &Source<'_>,
    fields: &RepetitionFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Repetition(repetition(source, fields)?)
    ))
}

pub(super) fn consistency_rule(
    source: &Source<'_>,
    fields: &ConsistencyFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Consistency(consistency(source, fields)?)
    ))
}

pub(super) fn conditional_rule(
    source: &Source<'_>,
    fields: &ConditionalFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Conditional(conditional(source, fields)?)
    ))
}

pub(super) fn capitalization_rule(
    source: &Source<'_>,
    fields: &CapitalizationFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Capitalization(capitalization(source, fields)?)
    ))
}

/// One token of a `sequence` rule with its patterns compiled.
/// It also records whether the token matches a word, a tag or a universal
/// tag, which makes a step that must match.
fn sequence_token(
    source: &Source<'_>,
    place: &str,
    written: &TokenFields,
    flag: &str,
) -> Result<Token, LoadError> {
    let name = source.name;
    let at = |part: &str| format!("{place}.{part}");
    let pattern = written.pattern.as_str();
    let universal = written.upos.as_str();
    let mut tag = written.tag.as_str().to_owned();
    let mut words = None;
    if !universal.is_empty() {
        if !tag.is_empty() {
            return Err(source.problem(
                &at("upos"),
                format!("rule `{name}`: a token cannot set both `tag` and `upos`"),
            ));
        }
        tag = upos::tag_pattern(universal).map_err(|unknown| {
            source.problem(
                &at("upos"),
                format!(
                    "rule `{name}`: `{unknown}` is not a universal part-of-speech tag: \
                     use one of {}",
                    upos::names()
                ),
            )
        })?;
        // A tag Penn cannot tell apart also limits the words, unless the rule
        // sets a pattern, which is the more specific request.
        if pattern.is_empty()
            && let Some(listed) = upos::word_pattern(universal)
        {
            words = Some(source.compile(&at("upos"), &listed, &[])?);
        }
    }
    let word = if pattern.is_empty() {
        None
    } else {
        Some(source.compile(
            &at("pattern"),
            &format!("{flag}^(?:{pattern})$"),
            &[pattern],
        )?)
    };
    let tag = if tag.is_empty() { None } else { Some(source.compile(&at("tag"), &tag, &[])?) };
    let required = word.is_some() || tag.is_some();
    Ok(Token {
        word,
        tag,
        words,
        negate: written.negate.is_on(),
        target: written.target.is_on(),
        skip: written.skip.get(),
        copies: written.min.get().max(1),
        required,
    })
}

/// The tokens of one list of a `sequence` rule as steps, and the patterns they
/// match with. `place` is where the list sits in the rule file, as `tokens` or
/// `forms[1].tokens`.
fn form(
    source: &Source<'_>,
    place: &str,
    written: &[TokenFields],
    flag: &str,
) -> Result<Form, LoadError> {
    let name = source.name;
    let mut tokens = Vec::new();
    let mut patterns: Vec<&str> = Vec::new();
    let mut ends: Vec<usize> = Vec::new();
    for (number, token_fields) in written.iter().enumerate() {
        let at = format!("{place}[{number}]");
        let token = sequence_token(source, &at, token_fields, flag)?;
        // The steps are counted, never stored, so a large `skip` or `min` is
        // cheap. Only a count that does not fit a number is refused.
        let end = token
            .skip
            .checked_add(usize::from(token.required))
            .and_then(|width| width.checked_mul(token.copies))
            .and_then(|made| made.checked_add(ends.last().copied().unwrap_or(0)))
            .ok_or_else(|| {
                source.problem(
                    &format!("{at}.skip"),
                    format!("rule `{name}`: `skip` and `min` make more steps than a count holds"),
                )
            })?;
        ends.push(end);
        patterns.push(token_fields.pattern.as_str());
        tokens.push(token);
    }
    let mut form = Form {
        tokens,
        ends,
        anchor: 0,
        candidates: None,
    };
    let first = |has: fn(&Token) -> bool| {
        form.tokens.iter().enumerate().find_map(|(index, token)| {
            (!token.negate && has(token) && !form.block(index).is_empty()).then_some(index)
        })
    };
    let anchor_token = first(|token| token.word.is_some())
        .or_else(|| first(|token| token.tag.is_some()))
        .ok_or_else(|| {
            source.problem(
                place,
                format!(
                    "rule `{name}`: no token has a `pattern`, `tag` or `upos` without `negate`, \
                     so the rule would never match: add one"
                ),
            )
        })?;
    let anchor = form.block(anchor_token).start;
    let candidates = if form
        .tokens
        .get(anchor_token)
        .is_some_and(|token| token.word.is_some())
        && let Some(&pattern) = patterns.get(anchor_token)
    {
        Some(source.compile(
            &format!("{place}[{anchor_token}].pattern"),
            &format!("{flag}(?m)(?:{pattern})"),
            &[pattern],
        )?)
    } else {
        None
    };
    form.anchor = anchor;
    form.candidates = candidates;
    Ok(form)
}

/// The forms of a `sequence` rule and its exceptions: the one list of `tokens`,
/// or each list of `forms`.
fn sequence(source: &Source<'_>, fields: &SequenceFields) -> Result<Sequence, LoadError> {
    let name = source.name;
    if !fields.model.as_str().is_empty() {
        return Err(source.problem(
            "model",
            format!(
                "rule `{name}`: `model` is not supported: hakkiri reads no other tagger's model"
            ),
        ));
    }
    let flag = if fields.ignorecase.is_on() { "(?i)" } else { "" };
    let forms = match (fields.tokens.is_empty(), fields.forms.is_empty()) {
        (false, false) => {
            return Err(source.problem(
                "forms",
                format!(
                    "rule `{name}`: `tokens` and `forms` are both set: write one list as \
                     `tokens`, or each list as a form under `forms`"
                ),
            ));
        }
        (true, true) => {
            return Err(source.problem(
                "tokens",
                format!(
                    "rule `{name}`: no `tokens` or `forms` to match: write a list of tokens, \
                     or a list of forms that each hold `tokens`"
                ),
            ));
        }
        (false, true) => vec![form(source, "tokens", &fields.tokens, flag)?],
        (true, false) => fields
            .forms
            .iter()
            .enumerate()
            .map(|(number, written)| {
                form(
                    source,
                    &format!("forms[{number}].tokens"),
                    &written.tokens,
                    flag,
                )
            })
            .collect::<Result<Vec<_>, _>>()?,
    };
    let exceptions = fields
        .exceptions
        .as_slice()
        .iter()
        .map(|exception| source.compile("exceptions", exception, &[]))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Sequence { forms, exceptions })
}

pub(super) fn sequence_rule(
    source: &Source<'_>,
    fields: &SequenceFields,
) -> Result<Rule, LoadError> {
    // A scope that names no scope is refused under the name it was written
    // with, before it is joined to `sentence`.
    Selector::parse(fields.scope.as_slice())
        .map_err(|refused| source.problem("scope", format!("rule `{}`: {refused}", source.name)))?;
    Ok(rule_of!(
        source,
        fields,
        Check::Sequence(sequence(source, fields)?),
        &sentence_scope(fields.scope.as_slice())
    ))
}

/// The check of a `spelling` rule: its dictionaries, word lists and filters.
///
/// Vale reads `exceptions` and `threshold` in a `spelling` rule and uses
/// neither, so each is refused here rather than accepted and ignored. A
/// `threshold` of 0 reads as unset, as it does in a `capitalization` rule.
fn spelling(source: &Source<'_>, fields: &SpellingFields) -> Result<Spelling, LoadError> {
    let name = source.name;
    match (
        !fields.exceptions.as_slice().is_empty(),
        fields.threshold.get() != 0.0,
    ) {
        (true, _) => Err(source.problem(
            "exceptions",
            format!(
                "rule `{name}`: `exceptions` has no effect on a spelling rule; to accept a word, list it in a dictionary, or match it with `filters`"
            ),
        )),
        (false, true) => Err(source.problem(
            "threshold",
            format!("rule `{name}`: `threshold` has no effect on a spelling rule; remove it"),
        )),
        (false, false) => {
            let filters = fields
                .filters
                .as_slice()
                .iter()
                .map(|filter| source.compile("filters", filter, &[]))
                .collect::<Result<Vec<_>, _>>()?;
            let (accepted, masks) = accepted_words(source)?;
            Ok(Spelling {
                speller: package::speller(source, fields)?,
                filters,
                accepted,
                masks,
                standard: !fields.custom.is_on(),
                split: fields.split.is_on(),
            })
        }
    }
}

/// The accepted terms as a `spelling` rule reads them, whatever the rule sets.
/// Single words are matched whole and without regard to case.
/// Multi-word terms are phrases to mask before the words are read.
fn accepted_words(source: &Source<'_>) -> Result<(Option<Pattern>, Option<Pattern>), LoadError> {
    if source.accepted.is_empty() {
        return Ok((None, None));
    }
    let words: Vec<String> = source
        .accepted
        .iter()
        .map(|term| {
            // Each term is a group of its own, so a flag or a `|` in one
            // does not reach the others.
            let group = format!("(?:{})", term_pattern(term));
            if group.starts_with(r"(?:\b") || group.ends_with(r"\b)") {
                group
            } else {
                format!(r"\b{group}\b")
            }
        })
        .collect();
    let parts: Vec<&str> = source.accepted.iter().map(String::as_str).collect();
    let accepted = source.compile("exceptions", &format!("(?i){}", words.join("|")), &parts)?;
    let phrases: Vec<String> = source
        .accepted
        .iter()
        .filter(|term| term.contains([' ', '\t']) || term.contains(r"\s"))
        .map(|term| format!("(?:{})", term_pattern(term)))
        .collect();
    let masks = (!phrases.is_empty())
        .then(|| {
            source.compile(
                "exceptions",
                &format!(r"(?i)\b(?:{})\b", phrases.join("|")),
                &parts,
            )
        })
        .transpose()?;
    Ok((Some(accepted), masks))
}

pub(super) fn spelling_rule(
    source: &Source<'_>,
    fields: &SpellingFields,
) -> Result<Rule, LoadError> {
    Ok(rule_of!(
        source,
        fields,
        Check::Spelling(spelling(source, fields)?)
    ))
}

/// The rule of `name` that Vale builds from a vocabulary, with the level
/// `error`, the scope `text` and no fix.
fn vocabulary_rule(name: &str, message: &str, check: Check) -> Result<Rule, LoadError> {
    let scope = Selector::parse(&["text".to_owned()]).map_err(|e| LoadError {
        problems: vec![LoadProblem::at(name, None, None, "scope", e.to_string())],
    })?;
    Ok(Rule {
        header: Header {
            name: name.to_owned(),
            level: level_of("error"),
            link: String::new(),
            action: None,
        },
        message: message.to_owned(),
        description: String::new(),
        limit: 0,
        scope,
        tests: Vec::new(),
        check,
        recipe: Recipe::Fixed,
    })
}

/// Where the rules of a vocabulary come from, for the errors that name them.
fn vocabulary_source(name: &str) -> Source<'_> {
    Source {
        name,
        file: "a vocabulary",
        package: None,
        folders: &[],
        accepted: &[],
    }
}

/// `Terms`: the rule `name` that reports an accepted term written in another
/// case. Each term lowercased is a swap key between the boundaries `(?<!\w)`
/// and `(?!\w)`, matched without regard to case, with the term as its value.
/// A later term with the same key replaces an earlier one.
pub(super) fn terms_rule(name: &str, terms: &[String]) -> Result<Rule, LoadError> {
    let source = vocabulary_source(name);
    let mut swaps: Vec<Swap> = Vec::new();
    for term in terms {
        let key = format!(r"(?<!\w){}(?!\w)", term_pattern(&lowercase_literals(term)));
        match swaps.iter_mut().find(|swap| swap.key == key) {
            Some(swap) => swap.replacement.clone_from(term),
            None => swaps.push(Swap {
                key,
                replacement: term.clone(),
            }),
        }
    }
    swaps.sort_by_key(|swap| Reverse(swap.key.len()));
    let alternatives: Vec<String> = swaps
        .iter()
        .enumerate()
        .map(|(index, swap)| format!("(?P<{}{index}>{})", Swap::GROUP, wrap_spaces(&swap.key)))
        .collect();
    let keys: Vec<&str> = swaps.iter().map(|swap| swap.key.as_str()).collect();
    let pattern = template(
        Boundaries::Free,
        CaseFold::Insensitive,
        &alternatives.join("|"),
    );
    let expanders = swaps.iter().map(|_| None).collect();
    let check = Check::Substitution(Substitution {
        pattern: source.compile("swap", &pattern, &keys)?,
        swaps,
        expanders,
        exceptions: Exceptions::default(),
        capitalize: false,
        ignorecase: true,
        terms: true,
    });
    vocabulary_rule(name, "Use '%s' instead of '%s'.", check)
}

/// `Avoid`: the rule `name` that reports a rejected term, matched with case
/// between word boundaries. The `accepted` terms of the project hold a match
/// back.
pub(super) fn avoid_rule(
    name: &str,
    rejected: &[String],
    accepted: &[String],
) -> Result<Rule, LoadError> {
    let source = vocabulary_source(name);
    let tokens: Vec<String> = rejected.iter().map(|term| term_pattern(term)).collect();
    let off = Flag::default();
    let check = Check::Existence(Existence {
        pattern: tokens_pattern(&source, &[], &tokens, &off, &off, &off)?,
        exceptions: exceptions(&source, accepted)?,
    });
    vocabulary_rule(name, "Avoid using '%s'.", check)
}
