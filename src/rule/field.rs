//! The value types a rule file's fields read into.
//!
//! A field that has the wrong kind of value does not fail the parse.
//! It reads with a problem, and validation rejects it under the field's name
//! and line, which a parse error does not carry.

use std::fmt;

use garde::Error;
use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

/// A value that can read with a problem.
pub(super) trait Checked {
    /// What is wrong with the value, if anything.
    fn problem(&self) -> Option<&str>;
}

/// The garde rule every field of this module takes: a value that read with a
/// problem is refused.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "garde calls a custom rule with a reference to its context."
)]
pub(super) fn valid<T: Checked>(value: &T, _: &()) -> garde::Result {
    value
        .problem()
        .map_or(Ok(()), |problem| Err(Error::new(problem)))
}

/// The text of a scalar, as a rule file wrote it.
///
/// A number or a boolean reads as its text, so `message: 5` is `5`.
#[derive(Debug, Default)]
pub(super) struct Text {
    text: String,
    problem: Option<String>,
}

impl Text {
    /// The text, empty when the field read with a problem.
    pub(super) fn as_str(&self) -> &str {
        &self.text
    }

    fn found(found: &str) -> Self {
        Self {
            text: String::new(),
            problem: Some(format!("must be text, found {found}")),
        }
    }
}

impl Checked for Text {
    fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TextVisitor;

        impl<'de> Visitor<'de> for TextVisitor {
            type Value = Text;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("text")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Text, E> {
                Ok(Text {
                    text: v.to_owned(),
                    problem: None,
                })
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Text, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Text, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Text, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Text, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_unit<E: de::Error>(self) -> Result<Text, E> {
                Ok(Text::default())
            }

            fn visit_none<E: de::Error>(self) -> Result<Text, E> {
                Ok(Text::default())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Text, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Text::found("a list"))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Text, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Text::found("a mapping"))
            }
        }

        deserializer.deserialize_any(TextVisitor)
    }
}

/// A list of texts. One text reads as a list of one, as Vale reads it.
#[derive(Debug, Default)]
pub(super) struct Texts {
    entries: Vec<String>,
    problem: Option<String>,
}

impl Texts {
    /// The texts, empty when the field read with a problem.
    pub(super) fn as_slice(&self) -> &[String] {
        &self.entries
    }
}

impl Checked for Texts {
    fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

impl<'de> Deserialize<'de> for Texts {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TextsVisitor;

        impl<'de> Visitor<'de> for TextsVisitor {
            type Value = Texts;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a list of text")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Texts, A::Error> {
                let mut entries = Vec::new();
                let mut problem = None;
                while let Some(text) = seq.next_element::<Text>()? {
                    match text.problem {
                        Some(found) => problem = problem.or(Some(found)),
                        None => entries.push(text.text),
                    }
                }
                Ok(if problem.is_some() {
                    Texts {
                        entries: Vec::new(),
                        problem,
                    }
                } else {
                    Texts {
                        entries,
                        problem: None,
                    }
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Texts, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Texts {
                    entries: Vec::new(),
                    problem: Some("must be a list of text, found a mapping".to_owned()),
                })
            }

            fn visit_unit<E: de::Error>(self) -> Result<Texts, E> {
                Ok(Texts::default())
            }

            fn visit_none<E: de::Error>(self) -> Result<Texts, E> {
                Ok(Texts::default())
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Texts, E> {
                Ok(Texts {
                    entries: vec![v.to_owned()],
                    problem: None,
                })
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Texts, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Texts, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Texts, E> {
                self.visit_str(&v.to_string())
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Texts, E> {
                self.visit_str(&v.to_string())
            }
        }

        deserializer.deserialize_any(TextsVisitor)
    }
}

/// A whole number of 0 or more. A number in quotes reads as the number.
#[derive(Debug, Default)]
pub(super) struct Count {
    count: usize,
    problem: Option<String>,
}

impl Count {
    /// The number, 0 when the field read with a problem.
    pub(super) const fn get(&self) -> usize {
        self.count
    }

    fn found(found: &str) -> Self {
        Self {
            count: 0,
            problem: Some(format!(
                "must be a whole number of 0 or more, found {found}"
            )),
        }
    }
}

impl Checked for Count {
    fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

impl<'de> Deserialize<'de> for Count {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CountVisitor;

        impl<'de> Visitor<'de> for CountVisitor {
            type Value = Count;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a whole number")
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Count, E> {
                Ok(usize::try_from(v).map_or_else(
                    |_| Count::found(&format!("`{v}`")),
                    |count| Count {
                        count,
                        problem: None,
                    },
                ))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Count, E> {
                Ok(u64::try_from(v).map_or_else(
                    |_| Count::found(&format!("`{v}`")),
                    |value| self.visit_u64::<E>(value).unwrap_or_default(),
                ))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Count, E> {
                Ok(Count::found(&format!("`{v}`")))
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Count, E> {
                Ok(Count::found(&format!("`{v}`")))
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Count, E> {
                Ok(v.trim().parse::<usize>().map_or_else(
                    |_| Count::found(&format!("`{v}`")),
                    |count| Count {
                        count,
                        problem: None,
                    },
                ))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Count, E> {
                Ok(Count::default())
            }

            fn visit_none<E: de::Error>(self) -> Result<Count, E> {
                Ok(Count::default())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Count, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Count::found("a list"))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Count, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Count::found("a mapping"))
            }
        }

        deserializer.deserialize_any(CountVisitor)
    }
}

/// A number, whole or with decimals, and negative when it starts with a minus.
/// A number in quotes reads as the number.
#[derive(Debug, Default)]
pub(super) struct Number {
    number: f64,
    problem: Option<String>,
}

impl Number {
    /// The number, 0 when the field read with a problem.
    pub(super) const fn get(&self) -> f64 {
        self.number
    }

    fn found(found: &str) -> Self {
        Self {
            number: 0.0,
            problem: Some(format!("must be a number, found {found}")),
        }
    }

    fn of(number: f64) -> Self {
        if number.is_finite() {
            Self {
                number,
                problem: None,
            }
        } else {
            Self::found(&format!("`{number}`"))
        }
    }
}

impl Checked for Number {
    fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct NumberVisitor;

        impl<'de> Visitor<'de> for NumberVisitor {
            type Value = Number;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a number")
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Number, E> {
                Ok(Number::of(v))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Number, E> {
                Ok(i32::try_from(v).map_or_else(
                    |_| Number::found(&format!("`{v}`")),
                    |value| Number::of(f64::from(value)),
                ))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Number, E> {
                Ok(u32::try_from(v).map_or_else(
                    |_| Number::found(&format!("`{v}`")),
                    |value| Number::of(f64::from(value)),
                ))
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Number, E> {
                Ok(Number::found(&format!("`{v}`")))
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Number, E> {
                Ok(v.trim()
                    .parse::<f64>()
                    .map_or_else(|_| Number::found(&format!("`{v}`")), Number::of))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Number, E> {
                Ok(Number::default())
            }

            fn visit_none<E: de::Error>(self) -> Result<Number, E> {
                Ok(Number::default())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Number, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Number::found("a list"))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Number, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Number::found("a mapping"))
            }
        }

        deserializer.deserialize_any(NumberVisitor)
    }
}

/// `true` or `false`. The words in quotes read the same.
#[derive(Debug, Default)]
pub(super) struct Flag {
    enabled: bool,
    problem: Option<String>,
}

impl Flag {
    /// The flag, `false` when the field read with a problem.
    pub(super) const fn is_on(&self) -> bool {
        self.enabled
    }

    /// A flag that is `true`, for a field that defaults to it when absent.
    pub(super) const fn on() -> Self {
        Self {
            enabled: true,
            problem: None,
        }
    }

    fn found(found: &str) -> Self {
        Self {
            enabled: false,
            problem: Some(format!("must be true or false, found {found}")),
        }
    }
}

impl Checked for Flag {
    fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

impl<'de> Deserialize<'de> for Flag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FlagVisitor;

        impl<'de> Visitor<'de> for FlagVisitor {
            type Value = Flag;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("true or false")
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Flag, E> {
                Ok(Flag {
                    enabled: v,
                    problem: None,
                })
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Flag, E> {
                Ok(match v.trim().to_ascii_lowercase().as_str() {
                    "true" => Flag {
                        enabled: true,
                        problem: None,
                    },
                    "false" => Flag::default(),
                    _ => Flag::found(&format!("`{v}`")),
                })
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Flag, E> {
                Ok(Flag::found(&format!("`{v}`")))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Flag, E> {
                Ok(Flag::found(&format!("`{v}`")))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Flag, E> {
                Ok(Flag::found(&format!("`{v}`")))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Flag, E> {
                Ok(Flag::default())
            }

            fn visit_none<E: de::Error>(self) -> Result<Flag, E> {
                Ok(Flag::default())
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Flag, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Flag::found("a list"))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Flag, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Flag::found("a mapping"))
            }
        }

        deserializer.deserialize_any(FlagVisitor)
    }
}

/// A mapping of text to text, in the order the file wrote it.
#[derive(Debug, Default)]
pub(super) struct Pairs {
    entries: Vec<(String, String)>,
    problem: Option<String>,
}

impl Pairs {
    /// The entries, empty when the field read with a problem.
    pub(super) fn entries(&self) -> &[(String, String)] {
        &self.entries
    }
}

impl Checked for Pairs {
    fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }
}

impl<'de> Deserialize<'de> for Pairs {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PairsVisitor;

        impl PairsVisitor {
            fn found(found: &str) -> Pairs {
                Pairs {
                    entries: Vec::new(),
                    problem: Some(format!("must be a mapping of text to text, found {found}")),
                }
            }
        }

        impl<'de> Visitor<'de> for PairsVisitor {
            type Value = Pairs;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping of text to text")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Pairs, A::Error> {
                let mut entries = Vec::new();
                let mut problem = None;
                while let Some((key, value)) = map.next_entry::<Text, Text>()? {
                    match key.problem.or(value.problem) {
                        Some(found) => problem = problem.or(Some(found)),
                        None => entries.push((key.text, value.text)),
                    }
                }
                Ok(problem.map_or_else(
                    || Pairs {
                        entries,
                        problem: None,
                    },
                    |found| Pairs {
                        entries: Vec::new(),
                        problem: Some(found),
                    },
                ))
            }

            fn visit_unit<E: de::Error>(self) -> Result<Pairs, E> {
                Ok(Pairs::default())
            }

            fn visit_none<E: de::Error>(self) -> Result<Pairs, E> {
                Ok(Pairs::default())
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Pairs, E> {
                Ok(Self::found(&format!("`{v}`")))
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Pairs, E> {
                Ok(Self::found(&format!("`{v}`")))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Pairs, E> {
                Ok(Self::found(&format!("`{v}`")))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Pairs, E> {
                Ok(Self::found(&format!("`{v}`")))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Pairs, E> {
                Ok(Self::found(&format!("`{v}`")))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Pairs, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Self::found("a list"))
            }
        }

        deserializer.deserialize_any(PairsVisitor)
    }
}
