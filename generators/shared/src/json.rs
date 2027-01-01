//! The types that WoofWare.Myriad's JSON plugins know.
//!
//! The plugins read a type by how it is written, and so does this: `int` is a number, and
//! `System.Int32` is a type that has a function of its own.

use borzoi_print::names::LongIdent;
use borzoi_syntax_wire::v11;

use crate::read::{long_ident, whole, words};

/// The type of a field, or of the values of a dictionary.
pub struct Json<'t> {
    /// How JSON's `null`, or no value at all, is read, if either is.
    pub absent: Option<Absent>,
    pub value: Value<'t>,
    /// How the source writes the type of `value`.
    pub ty: v11::Type<'t>,
}

/// A type that has a value for `null`.
#[derive(Clone, Copy)]
pub enum Absent {
    /// `t option`
    Option,
    /// `Nullable<t>`
    Nullable,
}

/// A type that has no value for `null`.
pub enum Value<'t> {
    DateOnly,
    /// With what is written.
    DateTime(String),
    DateTimeOffset,
    Guid,
    Uri,
    /// A number or a `bool`.
    Number(Number),
    /// A number with a unit of measure, and that unit.
    Measure(Number, String),
    /// `char` or `string`.
    Text(Text),
    List(Box<Json<'t>>),
    Array(Box<Json<'t>>),
    Dictionary(Keyed, Key, Box<Json<'t>>),
    BigInteger,
    /// With what is written.
    JsonNode(String),
    Unit,
    /// Any other name, which is taken to have the function that is generated.
    Named(LongIdent),
}

/// A type of .NET's, for one of the names that F# has for it.
#[derive(Clone, Copy)]
pub struct Number {
    /// Its name in `System`.
    pub system: &'static str,
    /// What the plugin calls it in a message.
    pub called: &'static str,
    /// The function that gives a value a unit, if it may have one.
    pub with_measure: Option<&'static str>,
}

#[derive(Clone, Copy)]
pub enum Text {
    Char,
    String,
}

/// Which dictionary a type is.
#[derive(Clone, Copy)]
pub enum Keyed {
    IDictionary,
    Dictionary,
    IReadOnlyDictionary,
    Map,
}

/// What a key of a JSON object, which is a string, is read as.
#[derive(Clone, Copy)]
pub enum Key {
    String,
    Uri,
}

const NESTED: &str = "a nullable type in a nullable type";

/// The number that F# calls `name`.
fn number(name: &str) -> Option<Number> {
    let (system, called, with_measure) = match name {
        "float32" | "single" => ("Single", "single", Some("Float32WithMeasure")),
        "float" | "double" => ("Double", "double", Some("FloatWithMeasure")),
        "byte" | "uint8" => ("Byte", "byte", Some("ByteWithMeasure")),
        "sbyte" | "int8" => ("SByte", "signed byte", Some("SByteWithMeasure")),
        "int16" => ("Int16", "int16", Some("Int16WithMeasure")),
        "int" | "int32" => ("Int32", "int32", Some("Int32WithMeasure")),
        "int64" => ("Int64", "int64", Some("Int64WithMeasure")),
        "uint16" => ("UInt16", "uint16", Some("UInt16WithMeasure")),
        "uint" | "uint32" => ("UInt32", "uint32", Some("UInt32WithMeasure")),
        "uint64" => ("UInt64", "uint64", Some("UInt64WithMeasure")),
        "decimal" => ("Decimal", "decimal", None),
        "bool" => ("Boolean", "bool", None),
        _ => return None,
    };
    Some(Number {
        system,
        called,
        with_measure,
    })
}

/// Whether `words` are the last of `full`'s, one or more.
fn ends(full: &str, words: &[&str]) -> bool {
    let full = full.split('.').collect::<Vec<_>>();
    !words.is_empty() && full.ends_with(words)
}

/// Whether `words` are the one word `word`, in letters of any case.
fn is_word(words: &[&str], word: &str) -> bool {
    matches!(words, [only] if only.eq_ignore_ascii_case(word))
}

/// The type `ty`, or why the plugin has nothing for it or nothing that compiles.
pub fn json(ty: v11::Type<'_>) -> Result<Json<'_>, String> {
    Ok(match nullable(ty) {
        None => Json {
            absent: None,
            value: value(ty)?,
            ty,
        },
        Some((absent, inner)) => {
            if nullable(inner).is_some() {
                return Err(NESTED.to_owned());
            }
            Json {
                absent: Some(absent),
                value: value(inner)?,
                ty: inner,
            }
        }
    })
}

/// The generic type `ty`: what it is called, and its arguments.
fn applied(ty: v11::Type<'_>) -> Option<(Vec<&str>, Vec<v11::Type<'_>>)> {
    let v11::Type::App(app) = ty else {
        return None;
    };
    let v11::Type::LongIdent(head) = app.type_name()? else {
        return None;
    };
    Some((words(head.long_ident()?), app.type_args()))
}

/// The type in `ty`, if `ty` has a value for `null`.
fn nullable(ty: v11::Type<'_>) -> Option<(Absent, v11::Type<'_>)> {
    let (head, args) = applied(ty)?;
    let [inner] = args[..] else {
        return None;
    };
    if is_word(&head, "option") {
        Some((Absent::Option, inner))
    } else if ends("System.Nullable", &head) {
        Some((Absent::Nullable, inner))
    } else {
        None
    }
}

/// The type `ty`, which is to have no value for `null`.
fn value(ty: v11::Type<'_>) -> Result<Value<'_>, String> {
    let boxed = |ty| json(ty).map(Box::new);
    match ty {
        v11::Type::LongIdent(name) => named(whole(name.long_ident(), "a type")?),
        v11::Type::Array(array) if array.rank() == 1 => {
            boxed(whole(array.element_type(), "an array")?).map(Value::Array)
        }
        _ => {
            let unknown = || "a type that the plugin does not know".to_owned();
            let (head, args) = applied(ty).ok_or_else(unknown)?;
            match args[..] {
                [inner] if is_word(&head, "list") => boxed(inner).map(Value::List),
                [inner] if is_word(&head, "array") => boxed(inner).map(Value::Array),
                [measure] => measured(&head, measure).ok_or_else(unknown)?,
                [key, value] => {
                    let kind = dictionary(&head).ok_or_else(unknown)?;
                    let key = self::key(key)
                        .ok_or("a dictionary whose key is neither `string` nor `Uri`")?;
                    Ok(Value::Dictionary(kind, key, Box::new(json(value)?)))
                }
                _ => Err(unknown()),
            }
        }
    }
}

/// The type that is only a name.
fn named(path: v11::LongIdent<'_>) -> Result<Value<'_>, String> {
    let words = words(path);
    let is = |full| ends(full, &words);
    if let [only] = words[..] {
        match only {
            "char" => return Ok(Value::Text(Text::Char)),
            "string" => return Ok(Value::Text(Text::String)),
            "bigint" => return Ok(Value::BigInteger),
            _ => {}
        }
        if let Some(number) = number(only) {
            return Ok(Value::Number(number));
        }
    }
    Ok(if is("System.DateOnly") {
        Value::DateOnly
    } else if is("System.DateTime") {
        Value::DateTime(words.join("."))
    } else if is("System.DateTimeOffset") {
        Value::DateTimeOffset
    } else if is("System.Guid") {
        Value::Guid
    } else if is("System.Uri") {
        Value::Uri
    } else if is("System.Numerics.BigInteger") {
        Value::BigInteger
    } else if is("System.Text.Json.Nodes.JsonNode") {
        Value::JsonNode(words.join("."))
    } else if is_unit(&words) {
        Value::Unit
    } else {
        Value::Named(long_ident(path)?)
    })
}

/// Whether `words` are `unit`, or a path to it, in letters of any case.
fn is_unit(words: &[&str]) -> bool {
    let full = ["microsoft", "fsharp", "core", "unit"];
    let last = full.len().checked_sub(words.len());
    let full = last.map_or(&[][..], |first| &full[first..]);
    let mut pairs = full.iter().zip(words);
    !full.is_empty() && pairs.all(|(full, word)| full.eq_ignore_ascii_case(word))
}

/// The number `head` with the unit `measure`, if that is one name, or why it may have none.
fn measured<'t>(head: &[&str], measure: v11::Type<'t>) -> Option<Result<Value<'t>, String>> {
    let [head] = head else {
        return None;
    };
    let number = number(head)?;
    let v11::Type::LongIdent(measure) = measure else {
        return None;
    };
    let measure = words(measure.long_ident()?);
    let [measure] = measure[..] else {
        return None;
    };
    Some(match number.with_measure {
        Some(_) => Ok(Value::Measure(number, called(&[measure]))),
        None => Err(format!(
            "a unit of measure on `{head}`, for which the plugin has none"
        )),
    })
}

fn dictionary(head: &[&str]) -> Option<Keyed> {
    if ends("System.Collections.Generic.IDictionary", head) {
        Some(Keyed::IDictionary)
    } else if ends("System.Collections.Generic.Dictionary", head) {
        Some(Keyed::Dictionary)
    } else if ends("System.Collections.Generic.IReadOnlyDictionary", head) {
        Some(Keyed::IReadOnlyDictionary)
    } else if head == ["Map"] {
        Some(Keyed::Map)
    } else {
        None
    }
}

fn key(ty: v11::Type<'_>) -> Option<Key> {
    let v11::Type::LongIdent(name) = ty else {
        return None;
    };
    match named(name.long_ident()?) {
        Ok(Value::Text(Text::String)) => Some(Key::String),
        Ok(Value::Uri) => Some(Key::Uri),
        _ => None,
    }
}

/// The type of the values of `ty`, a `Dictionary<string, _>`, if it is that.
pub fn extension_data(ty: v11::Type<'_>) -> Option<v11::Type<'_>> {
    let (head, args) = applied(ty)?;
    let [key, value] = args[..] else {
        return None;
    };
    match (dictionary(&head)?, self::key(key)?) {
        (Keyed::Dictionary, Key::String) => Some(value),
        _ => None,
    }
}

/// What the plugin calls a unit of measure, or a type that it does not know, in a message.
fn called(words: &[&str]) -> String {
    if let [only] = words
        && let Some(number) = number(only)
    {
        return number.called.to_owned();
    }
    let known = [
        ("System.IO.FileInfo", "FileInfo"),
        ("System.IO.DirectoryInfo", "DirectoryInfo"),
        ("System.IO.Stream", "Stream"),
        ("System.TimeSpan", "TimeSpan"),
        ("System.Uri", "URI"),
        ("System.Guid", "GUID"),
        ("System.Numerics.BigInteger", "bigint"),
    ];
    let known = known.iter().find(|(full, _)| ends(full, words));
    known.map_or_else(|| words.join("."), |(_, called)| (*called).to_owned())
}

impl Json<'_> {
    /// What the plugin calls the type in a message.
    pub fn called(&self) -> String {
        let value = self.value.called();
        match self.absent {
            None => value,
            Some(Absent::Option) => format!("{value} option"),
            Some(Absent::Nullable) => format!("{value} Nullable"),
        }
    }
}

impl Value<'_> {
    /// What the plugin calls the type in a message.
    pub fn called(&self) -> String {
        match self {
            Value::DateOnly => "DateOnly".to_owned(),
            Value::DateTime(written) | Value::JsonNode(written) => written.clone(),
            Value::DateTimeOffset => "DateTimeOffset".to_owned(),
            Value::Guid => "GUID".to_owned(),
            Value::Uri => "URI".to_owned(),
            Value::Number(number) => number.called.to_owned(),
            Value::Measure(number, measure) => format!("{}<{measure}>", number.called),
            Value::Text(Text::Char) => "char".to_owned(),
            Value::Text(Text::String) => "string".to_owned(),
            Value::List(of) => format!("{} list", of.called()),
            Value::Array(of) => format!("{} array", of.called()),
            Value::Dictionary(_, key, value) => {
                let key = match key {
                    Key::String => "string",
                    Key::Uri => "URI",
                };
                format!("map<{key}, {}>", value.called())
            }
            Value::BigInteger => "bigint".to_owned(),
            Value::Unit => "unit".to_owned(),
            Value::Named(name) => {
                let words = name.segments().iter().map(|name| name.as_str());
                called(&words.collect::<Vec<_>>())
            }
        }
    }

    /// The type whose own function is called for this, if there is one.
    pub fn named_mut(&mut self) -> Option<&mut LongIdent> {
        match self {
            Value::Named(name) => Some(name),
            Value::List(of) | Value::Array(of) => of.value.named_mut(),
            Value::Dictionary(_, _, of) => of.value.named_mut(),
            _ => None,
        }
    }
}

/// The types that the plugins know by a name that needs an `open`.
const OPENED: &[&str] = &[
    "System.DateOnly",
    "System.DateTime",
    "System.DateTimeOffset",
    "System.Guid",
    "System.Uri",
    "System.Numerics.BigInteger",
    "System.Text.Json.Nodes.JsonNode",
];

/// The full name of the type that `path` is, if it is one that the plugins know by its name. If the name is
/// some other type's, then F# finds that the full name isn't of the type that a value has.
pub fn full_name(path: &LongIdent) -> Option<LongIdent> {
    let words = path.segments().iter().map(|name| name.as_str());
    let words = words.collect::<Vec<_>>();
    if let [only] = words[..]
        && (number(only).is_some() || matches!(only, "char" | "string" | "bigint"))
    {
        return Some(crate::build::path(&format!("Microsoft.FSharp.Core.{only}")));
    }
    let full = OPENED.iter().find(|full| ends(full, &words))?;
    Some(crate::build::path(full))
}
