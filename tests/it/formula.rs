//! Formulas: the expression syntax of a `metric` rule.

use std::error::Error;

use hakkiri::formula::{EvalError, Formula, Scalar};
use rstest::rstest;

type TestResult = Result<(), Box<dyn Error>>;

/// Evaluates `source`, where `x` is 7 and `y` is 2.
fn eval(source: &str) -> Result<Scalar, Box<dyn Error>> {
    let known = |name: &str| name == "x" || name == "y";
    let formula = Formula::parse(source, &known)?;
    Ok(formula.eval(&|name| match name {
        "x" => Some(7.0),
        "y" => Some(2.0),
        _ => None,
    })?)
}

#[test]
fn operators_bind_as_in_tengo() -> TestResult {
    assert_eq!(eval("1 + 2 * 3")?, Scalar::Int(7));
    assert_eq!(eval("(1 + 2) * 3")?, Scalar::Int(9));
    assert_eq!(eval("-2 * -3")?, Scalar::Int(6));
    assert_eq!(eval("x / y")?, Scalar::Float(3.5));
    assert_eq!(eval("1 < 2 && 2 < 3 || 0 > 1")?, Scalar::Bool(true));
    assert_eq!(eval("!(x > y)")?, Scalar::Bool(false));
    Ok(())
}

#[test]
fn integers_divide_as_integers() -> TestResult {
    assert_eq!(eval("7 / 2")?, Scalar::Int(3));
    assert_eq!(eval("7 % 4")?, Scalar::Int(3));
    assert_eq!(eval("7.0 / 2")?, Scalar::Float(3.5));
    Ok(())
}

#[test]
fn an_integer_cannot_divide_by_zero() {
    let error = eval("1 / 0").unwrap_err();
    insta::assert_snapshot!(error.to_string(), @"an integer overflows or divides by zero");
}

#[test]
fn functions_read_as_in_tengo() -> TestResult {
    assert_eq!(eval("math.sqrt(16)")?, Scalar::Float(4.0));
    assert_eq!(eval("math.max(x, y)")?, Scalar::Float(7.0));
    assert_eq!(eval("round(2.5)")?, Scalar::Float(3.0));
    assert_eq!(eval("round(x / 3, 1)")?, Scalar::Float(2.3));
    Ok(())
}

#[test]
fn a_logical_operator_gives_an_operand() -> TestResult {
    assert_eq!(eval("0 || 5")?, Scalar::Int(5));
    assert_eq!(eval("3 && 5")?, Scalar::Int(5));
    Ok(())
}

#[rstest]
#[case::trailing_op("x +")]
#[case::unclosed_paren("(x")]
#[case::two_idents("x x")]
#[case::unknown_var("y")]
#[case::unknown_fn("frobnicate(x)")]
#[case::missing_arg("math.sqrt()")]
#[case::unknown_method("math.nothing(x)")]
#[case::extra_arg("round(1, 2, 3)")]
#[case::unexpected_char("x $ 2")]
fn what_cannot_parse_is_refused(#[case] source: &str) {
    let known = |name: &str| name == "x";
    assert!(Formula::parse(source, &known).is_err(), "`{source}` parsed");
}

#[test]
fn a_variable_with_no_value_is_unavailable() -> TestResult {
    let formula = Formula::parse("x", &|name| name == "x")?;
    assert_eq!(
        formula.eval(&|_| None),
        Err(EvalError::Unavailable("x".to_owned()))
    );
    Ok(())
}
