//! Zero-buffering serde deserializers for untyped YAML values in
//! `.config/hakkiri.yaml`.

use std::fmt;
use std::marker::PhantomData;

use serde::Deserialize;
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
    Map(Ordered<Value>),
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
                while let Some(entry) = map.next_entry::<String, Value>()? {
                    entries.push(entry);
                }
                Ok(Setting::Map(Ordered(entries)))
            }
        }

        deserializer.deserialize_any(SettingVisitor)
    }
}

/// A value under `params`, read as written so a fault names its place.
#[derive(Debug)]
pub(super) enum Value {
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

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ValueVisitor;

        impl<'de> Visitor<'de> for ValueVisitor {
            type Value = Value;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a YAML value")
            }

            fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
                Ok(Value::Null(()))
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
                Ok(Value::Bool(v))
            }

            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
                Ok(Value::Int(v))
            }

            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
                i64::try_from(v)
                    .map(Value::Int)
                    .map_err(|err| E::custom(format!("integer `{v}` out of range: {err}")))
            }

            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
                Ok(Value::Float(v))
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
                Ok(Value::Text(v.to_owned()))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element::<Value>()? {
                    items.push(item);
                }
                Ok(Value::List(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, Value>()? {
                    entries.push(entry);
                }
                Ok(Value::Map(Ordered(entries)))
            }
        }

        deserializer.deserialize_any(ValueVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::{Ordered, Setting, Value};

    #[test]
    fn raw_visitors_handle_edge_scalars_and_errors() {
        let neg_setting = serde_json::from_str::<Setting>("-1").unwrap_err();
        assert!(!neg_setting.to_string().is_empty());
        let bad_setting = serde_json::from_str::<Setting>("true").unwrap_err();
        assert!(!bad_setting.to_string().is_empty());
        let bad_map = serde_json::from_str::<Ordered<Value>>("1").unwrap_err();
        assert!(!bad_map.to_string().is_empty());
        let big = serde_json::from_str::<Value>("18446744073709551615").unwrap_err();
        assert!(!big.to_string().is_empty());
        let valid = serde_json::from_str::<Value>(r#"{"a": [null, true, -1, 1.5, "x"]}"#).unwrap();
        assert!(matches!(valid, Value::Map(_)));
    }
}
