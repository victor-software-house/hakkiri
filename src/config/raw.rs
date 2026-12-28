//! Zero-buffering serde deserializers for untyped YAML values in
//! `.config/hakkiri.yaml`.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize,
    de::{
        self, Deserializer, Error as DeError, MapAccess, SeqAccess, Visitor,
        value::MapAccessDeserializer,
    },
};

use super::{Raw, options::RunOptions};

const RAW_FIELDS: &[&str] = &[
    "level",
    "packages",
    "vocab",
    "files",
    "code_span_size",
    "fail_level",
    "gitignore",
    "generated",
    "on_unmatched",
    "on_unknown",
    "on_unused_ignore",
    "on_missing_reason",
    "ignore",
    "formats",
];

#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "snake_case")]
enum RawField {
    Level,
    Packages,
    Vocab,
    Files,
    CodeSpanSize,
    FailLevel,
    Gitignore,
    Generated,
    OnUnmatched,
    OnUnknown,
    OnUnusedIgnore,
    OnMissingReason,
    Ignore,
    Formats,
}

fn set_once<'de, T: Deserialize<'de>, A: MapAccess<'de>>(
    slot: &mut Option<T>,
    name: &'static str,
    map: &mut A,
) -> Result<(), A::Error> {
    if slot.is_some() {
        return Err(DeError::duplicate_field(name));
    }
    *slot = Some(map.next_value()?);
    Ok(())
}

impl<'de> Deserialize<'de> for Raw {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RawVisitor;

        impl<'de> Visitor<'de> for RawVisitor {
            type Value = Raw;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("struct Raw")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Raw, A::Error> {
                let mut level = None;
                let mut packages = None;
                let mut vocab = None;
                let mut files = None;
                let mut code_span_size = None;
                let mut fail_level = None;
                let mut gitignore = None;
                let mut generated = None;
                let mut on_unmatched = None;
                let mut on_unknown = None;
                let mut on_unused_ignore = None;
                let mut on_missing_reason = None;
                let mut ignore = None;
                let mut formats = None;
                while let Some(key) = map.next_key::<RawField>()? {
                    match key {
                        RawField::Level => set_once(&mut level, "level", &mut map)?,
                        RawField::Packages => set_once(&mut packages, "packages", &mut map)?,
                        RawField::Vocab => set_once(&mut vocab, "vocab", &mut map)?,
                        RawField::Files => set_once(&mut files, "files", &mut map)?,
                        RawField::CodeSpanSize => {
                            set_once(&mut code_span_size, "code_span_size", &mut map)?;
                        }
                        RawField::FailLevel => set_once(&mut fail_level, "fail_level", &mut map)?,
                        RawField::Gitignore => set_once(&mut gitignore, "gitignore", &mut map)?,
                        RawField::Generated => set_once(&mut generated, "generated", &mut map)?,
                        RawField::OnUnmatched => {
                            set_once(&mut on_unmatched, "on_unmatched", &mut map)?;
                        }
                        RawField::OnUnknown => set_once(&mut on_unknown, "on_unknown", &mut map)?,
                        RawField::OnUnusedIgnore => {
                            set_once(&mut on_unused_ignore, "on_unused_ignore", &mut map)?;
                        }
                        RawField::OnMissingReason => {
                            set_once(&mut on_missing_reason, "on_missing_reason", &mut map)?;
                        }
                        RawField::Ignore => set_once(&mut ignore, "ignore", &mut map)?,
                        RawField::Formats => set_once(&mut formats, "formats", &mut map)?,
                    }
                }
                Ok(Raw {
                    level: level.flatten(),
                    packages: packages.unwrap_or_default(),
                    vocab: vocab.flatten(),
                    files: files.unwrap_or_default(),
                    code_span_size: code_span_size.flatten(),
                    options: RunOptions {
                        fail_level: fail_level.flatten(),
                        gitignore: gitignore.flatten(),
                        generated: generated.flatten(),
                        on_unmatched: on_unmatched.flatten(),
                        on_unknown: on_unknown.flatten(),
                        on_unused_ignore: on_unused_ignore.flatten(),
                        on_missing_reason: on_missing_reason.flatten(),
                    },
                    ignore: ignore.flatten(),
                    formats: formats.unwrap_or_default(),
                })
            }
        }

        deserializer.deserialize_struct("Raw", RAW_FIELDS, RawVisitor)
    }
}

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
