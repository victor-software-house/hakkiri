//! Zero-buffering serde deserializers for untyped YAML values in
//! `.config/hakkiri.yaml`.

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};

/// A mapping read in the order it was written, which the plain map types lose.
#[derive(Debug)]
pub(super) struct Ordered<V>(pub(super) Vec<(String, V)>);

impl<V> Default for Ordered<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<V>(PhantomData<V>);

        impl<'de, V: Deserialize<'de>> Visitor<'de> for Entries<V> {
            type Value = Ordered<V>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a mapping")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered<V>, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, V>()? {
                    entries.push(entry);
                }
                Ok(Ordered(entries))
            }
        }

        deserializer.deserialize_map(Entries(PhantomData))
    }
}

/// One setting under a glob: the list of `styles`, the word that sets a
/// rule's level, the mapping of `params`, or the number of words of
/// `code_span_size`.
#[derive(Debug)]
pub(super) enum Setting {
    /// A list of style names.
    List(Vec<String>),
    /// A level, `on` or `off`.
    Word(String),
    /// The parameters of some rules, by rule name.
    Map(Ordered<RawParam>),
    /// A number of words.
    Number(u64),
}

impl<'de> Deserialize<'de> for Setting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct SettingVisitor;

        impl<'de> Visitor<'de> for SettingVisitor {
            type Value = Setting;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a list, word, mapping, or whole number")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Setting, E> {
                Ok(Setting::Word(v.to_owned()))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Setting, E> {
                Ok(Setting::Number(v))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Setting, E> {
                u64::try_from(v)
                    .map(Setting::Number)
                    .map_err(|err| E::custom(format!("negative setting value `{v}`: {err}")))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Setting, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<String>()? {
                    items.push(item);
                }
                Ok(Setting::List(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Setting, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, RawParam>()? {
                    entries.push(entry);
                }
                Ok(Setting::Map(Ordered(entries)))
            }
        }

        deserializer.deserialize_any(SettingVisitor)
    }
}

/// One entry of `ignore`: its patterns, and why they are there.
#[derive(Debug)]
pub(super) struct Ignored {
    pub(super) paths: Vec<String>,
    pub(super) reason: Option<String>,
}

/// An entry of `ignore` written as a mapping.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IgnoredMap {
    paths: Patterns,
    reason: Option<String>,
}

impl<'de> Deserialize<'de> for Ignored {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EntryVisitor;

        impl<'de> Visitor<'de> for EntryVisitor {
            type Value = Ignored;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a pattern, or a mapping with `paths` and `reason`")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Ignored, E> {
                Ok(Ignored {
                    paths: vec![v.to_owned()],
                    reason: None,
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Ignored, A::Error> {
                let IgnoredMap { paths, reason } =
                    IgnoredMap::deserialize(MapAccessDeserializer::new(map))?;
                Ok(Ignored {
                    paths: paths.0,
                    reason,
                })
            }
        }

        deserializer.deserialize_any(EntryVisitor)
    }
}

/// The patterns of an entry of `ignore`, written as one or as a list.
#[derive(Debug)]
struct Patterns(Vec<String>);

impl<'de> Deserialize<'de> for Patterns {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PatternsVisitor;

        impl<'de> Visitor<'de> for PatternsVisitor {
            type Value = Patterns;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a pattern or a list of patterns")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Patterns, E> {
                Ok(Patterns(vec![v.to_owned()]))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Patterns, A::Error> {
                let mut patterns = Vec::new();
                while let Some(pattern) = seq.next_element::<String>()? {
                    patterns.push(pattern);
                }
                Ok(Patterns(patterns))
            }
        }

        deserializer.deserialize_any(PatternsVisitor)
    }
}

/// A value under `params`, read as written so a fault names its place.
#[derive(Debug)]
pub(super) enum RawParam {
    Null(()),
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    #[expect(
        dead_code,
        reason = "A list is read only to be refused, with its place."
    )]
    List(Vec<Self>),
    Map(Ordered<Self>),
}

impl<'de> Deserialize<'de> for RawParam {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RawParamVisitor;

        impl<'de> Visitor<'de> for RawParamVisitor {
            type Value = RawParam;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a YAML value")
            }

            fn visit_unit<E: de::Error>(self) -> Result<RawParam, E> {
                Ok(RawParam::Null(()))
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<RawParam, E> {
                Ok(RawParam::Bool(v))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<RawParam, E> {
                Ok(RawParam::Int(v))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<RawParam, E> {
                i64::try_from(v)
                    .map(RawParam::Int)
                    .map_err(|err| E::custom(format!("integer `{v}` out of range: {err}")))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<RawParam, E> {
                Ok(RawParam::Float(v))
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<RawParam, E> {
                Ok(RawParam::Text(v.to_owned()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<RawParam, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<RawParam>()? {
                    items.push(item);
                }
                Ok(RawParam::List(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawParam, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, RawParam>()? {
                    entries.push(entry);
                }
                Ok(RawParam::Map(Ordered(entries)))
            }
        }

        deserializer.deserialize_any(RawParamVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::{Ordered, RawParam, Setting};

    #[test]
    fn raw_visitors_handle_edge_scalars_and_errors() {
        let neg_setting = serde_json::from_str::<Setting>("-1").unwrap_err();
        assert_ne!(neg_setting.to_string(), "");
        let bad_setting = serde_json::from_str::<Setting>("true").unwrap_err();
        assert_ne!(bad_setting.to_string(), "");
        let bad_map = serde_json::from_str::<Ordered<RawParam>>("1").unwrap_err();
        assert_ne!(bad_map.to_string(), "");
        let big = serde_json::from_str::<RawParam>("18446744073709551615").unwrap_err();
        assert_ne!(big.to_string(), "");
        let valid =
            serde_json::from_str::<RawParam>(r#"{"a": [null, true, -1, 1.5, "x"]}"#).unwrap();
        assert!(matches!(valid, RawParam::Map(_)));
    }
}
