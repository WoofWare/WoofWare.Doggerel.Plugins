//! The types that the plugin knows, and the expression that reads a value of each from a node.
//!
//! The plugin reads a type by how it is written, and so does this: `int` is a number, and
//! `System.Int32` is a type that has a `jsonParse` of its own.

use borzoi_print::names::LongIdent;
use borzoi_print::tree::{Expr, MatchClause, Pat, Type};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;

use crate::FUNCTION;
use crate::build::{
    E, V, apply, call, call_generic, call_with, case, clause, if_else, infix, lambda, let_in,
    linear, match_with, name, path, pipe, string, unit, var,
};
use crate::read::{long_ident, whole, words};

/// The type of a field, or of the values of a dictionary.
pub struct Json {
    /// How JSON's `null`, or no value at all, is read, if either is.
    pub absent: Option<Absent>,
    pub value: Value,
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
pub enum Value {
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
    List(Box<Json>),
    Array(Box<Json>),
    Dictionary(Keyed, Key, Box<Json>),
    BigInteger,
    /// With what is written.
    JsonNode(String),
    Unit,
    /// Any other name, which is taken to have a `jsonParse`.
    Named(LongIdent),
}

/// A type of .NET's, for one of the names that F# has for it.
#[derive(Clone, Copy)]
pub struct Number {
    /// Its name in `System`.
    system: &'static str,
    /// What the plugin calls it in a message.
    called: &'static str,
    /// The function that gives a value a unit, if it may have one.
    with_measure: Option<&'static str>,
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
pub fn json(ty: v11::Type<'_>) -> Result<Json, String> {
    Ok(match nullable(ty) {
        None => Json {
            absent: None,
            value: value(ty)?,
        },
        Some((absent, inner)) => {
            if nullable(inner).is_some() {
                return Err(NESTED.to_owned());
            }
            Json {
                absent: Some(absent),
                value: value(inner)?,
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
fn value(ty: v11::Type<'_>) -> Result<Value, String> {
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
                    let key = self::key(key).ok_or(
                        "a dictionary whose key is neither `string` nor `Uri`, which are all that \
                         the plugin reads a key as",
                    )?;
                    Ok(Value::Dictionary(kind, key, Box::new(json(value)?)))
                }
                _ => Err(unknown()),
            }
        }
    }
}

/// The type that is only a name.
fn named(path: v11::LongIdent<'_>) -> Result<Value, String> {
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
fn measured(head: &[&str], measure: v11::Type<'_>) -> Option<Result<Value, String>> {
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

impl Json {
    /// What the plugin calls the type in a message.
    fn called(&self) -> String {
        let value = self.value.called();
        match self.absent {
            None => value,
            Some(Absent::Option) => format!("{value} option"),
            Some(Absent::Nullable) => format!("{value} Nullable"),
        }
    }
}

impl Value {
    /// What the plugin calls the type in a message.
    fn called(&self) -> String {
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

    /// The type whose `jsonParse` is called to read this.
    pub fn named_mut(&mut self) -> Option<&mut LongIdent> {
        match self {
            Value::Named(name) => Some(name),
            Value::List(of) | Value::Array(of) => of.value.named_mut(),
            Value::Dictionary(_, _, of) => of.value.named_mut(),
            _ => None,
        }
    }
}

/// `node.AsValue().GetValue<ty> ()`
fn get_value(node: &str, ty: &str) -> E {
    let value = call(var(&format!("{node}.AsValue")));
    call_generic(value, "GetValue", Type::Name(path(ty)))
}

/// `node.AsValue().GetValue<string> () |> parse`
fn from_string(node: &str, parse: &str) -> E {
    pipe(get_value(node, "string"), var(parse))
}

/// The number that `node` is. With `handling`, the argument of the field's
/// `JsonNumberHandling`, one that is written as a string is read too, if `handling` says that it
/// may be.
fn read_number(number: Number, handling: Option<&E>, node: &str) -> E {
    let system = format!("System.{}", number.system);
    let read = get_value(node, &system);
    let Some(handling) = handling else {
        return read;
    };
    let reraise = || call(var("reraise"));
    let is_the_error = apply(
        var("exc.Message.Contains"),
        string("cannot be converted to"),
    );
    let may_be_string = infix(handling.clone(), "=", var(ALLOW_READING_FROM_STRING));
    let parse = from_string(node, &format!("{system}.Parse"));
    let handler = if_else(
        is_the_error,
        if_else(may_be_string, parse, reraise()),
        reraise(),
    );
    let exception = Pat::As {
        pat: Box::new(Pat::IsInst(Type::Name(path(
            "System.InvalidOperationException",
        )))),
        alias: borzoi_print::tree::AsAlias::Var(
            borzoi_print::names::VarName::new(name("exc")).expect("a variable"),
        ),
    };
    Expr::TryWith {
        body: Box::new(read),
        clauses: Vec1::new(clause(exception, handler), Vec::new()),
    }
}

pub const ALLOW_READING_FROM_STRING: &str =
    "System.Text.Json.Serialization.JsonNumberHandling.AllowReadingFromString";

/// `match local with null -> raise (System.ArgumentNullException ("local", message)) | local -> body`
fn not_null(local: &str, message: String, body: E) -> E {
    let error = call_with(
        var("System.ArgumentNullException"),
        Vec2::new(string(local), string(message), Vec::new()),
    );
    match_with(
        var(local),
        clause(Pat::Null, apply(var("raise"), error)),
        vec![clause(Pat::Name(path(local)), body)],
    )
}

/// The value of type `value` that `node`, a name, is.
pub fn read(value: &Value, handling: Option<&E>, node: &str) -> E {
    let elements = |of: &Json, collect| {
        let element = match of.absent {
            None => {
                let message = format!(
                    "Expected element of array (element type {}) to be non-null, but found a null \
                     element",
                    of.value.called()
                );
                not_null("elt", message, read(&of.value, handling, "elt"))
            }
            Some(absent) => read_nullable(absent, &of.value, handling, or_none(var("elt"))),
        };
        let element = lambda("elt", element);
        let array = call(var(&format!("{node}.AsArray")));
        pipe(pipe(array, apply(var("Seq.map"), element)), var(collect))
    };
    match value {
        Value::DateOnly => from_string(node, "System.DateOnly.Parse"),
        Value::DateTime(_) => from_string(node, "System.DateTime.Parse"),
        Value::DateTimeOffset => from_string(node, "System.DateTimeOffset.Parse"),
        Value::Guid => from_string(node, "System.Guid.Parse"),
        Value::Uri => from_string(node, "System.Uri"),
        Value::Number(number) => read_number(*number, handling, node),
        Value::Measure(number, _) => {
            let with_measure = number.with_measure.expect("a number that may have a unit");
            pipe(
                read_number(*number, handling, node),
                var(&format!("LanguagePrimitives.{with_measure}")),
            )
        }
        Value::Text(Text::Char) => get_value(node, "System.Char"),
        Value::Text(Text::String) => get_value(node, "System.String"),
        Value::List(of) => elements(of, "List.ofSeq"),
        Value::Array(of) => elements(of, "Array.ofSeq"),
        Value::Dictionary(kind, key, of) => {
            let (found, of) = match of.absent {
                None => {
                    let message = format!(
                        "Expected dictionary value of type {} to be non-null, but it was null",
                        of.value.called()
                    );
                    let value = read(&of.value, handling, "value");
                    (var("kvp.Value"), not_null("value", message, value))
                }
                Some(absent) => (
                    or_none(var("kvp.Value")),
                    read_nullable(absent, &of.value, handling, var("value")),
                ),
            };
            let entry = Expr::Tuple(Vec2::new(var("key"), of, Vec::new()));
            let key = match key {
                Key::String => var("kvp.Key"),
                Key::Uri => pipe(var("kvp.Key"), var("System.Uri")),
            };
            let entry = let_in("key", key, let_in("value", found, entry));
            let object = call(var(&format!("{node}.AsObject")));
            let entries = pipe(object, apply(var("Seq.map"), lambda("kvp", entry)));
            match kind {
                Keyed::IDictionary => pipe(entries, var("dict")),
                Keyed::Dictionary => {
                    let pair = var("System.Collections.Generic.KeyValuePair");
                    pipe(
                        pipe(entries, apply(var("Seq.map"), pair)),
                        var("System.Collections.Generic.Dictionary"),
                    )
                }
                Keyed::IReadOnlyDictionary => pipe(entries, var("readOnlyDict")),
                Keyed::Map => pipe(entries, var("Map.ofSeq")),
            }
        }
        Value::BigInteger => call_with(
            var("System.Numerics.BigInteger.Parse"),
            Vec2::new(
                call(var(&format!("{node}.ToJsonString"))),
                var("System.Globalization.NumberStyles.Float"),
                vec![var("System.Globalization.CultureInfo.InvariantCulture")],
            ),
        ),
        Value::JsonNode(_) => var(node),
        Value::Unit => unit(),
        Value::Named(of) => {
            let mut function = of.0.clone().into_vec();
            function.push(name(FUNCTION));
            let function = LongIdent(Vec1::from_vec(function).expect("a name"));
            apply(Expr::Name(function), var(node))
        }
    }
}

/// `node |> Option.ofObj`
fn or_none(node: E) -> E {
    pipe(node, var("Option.ofObj"))
}

/// `node.[property] |> Option.ofObj`
fn property_of_node(property: E) -> E {
    let found = Expr::Index {
        expr: Box::new(var("node")),
        index: Box::new(property),
    };
    or_none(found)
}

/// `| None -> raise (…KeyNotFoundException (sprintf "…" property))`
fn is_missing(property: E) -> MatchClause<V> {
    let message = apply(
        apply(
            var("sprintf"),
            string("Required key '%s' not found on JSON object"),
        ),
        property,
    );
    let error = apply(
        var("System.Collections.Generic.KeyNotFoundException"),
        message,
    );
    clause(Pat::Name(path("None")), apply(var("raise"), error))
}

/// `| Some local -> result`
fn is_there(local: &str, result: E) -> MatchClause<V> {
    clause(case("Some", Pat::Name(path(local))), result)
}

/// The node that is `node`'s property `property`, or an exception if there is none.
pub fn required(property: &str) -> E {
    match_with(
        property_of_node(string(property)),
        is_missing(string(property)),
        vec![is_there("v", var("v"))],
    )
}

/// The value of type `value`, or what `absent` has for none, that `node` is, an option of a node.
fn read_nullable(absent: Absent, value: &Value, handling: Option<&E>, node: E) -> E {
    let (nothing, something) = match absent {
        Absent::Option => (var("None"), "Some"),
        Absent::Nullable => (call(var("System.Nullable")), "System.Nullable"),
    };
    let value = pipe(read(value, handling, "v"), var(something));
    match_with(
        node,
        clause(Pat::Name(path("None")), nothing),
        vec![is_there("v", value)],
    )
}

/// The value of a field of type `ty`, which is `node`'s property `property`.
pub fn read_property(ty: &Json, handling: Option<&E>, property: E) -> E {
    let node = property_of_node(property.clone());
    match ty.absent {
        None => match_with(
            node,
            is_missing(property),
            vec![is_there("node", read(&ty.value, handling, "node"))],
        ),
        Some(absent) => read_nullable(absent, &ty.value, handling, node),
    }
}

/// `| x when x = value -> result`
pub fn is_equal(value: E, result: E) -> MatchClause<V> {
    MatchClause {
        pat: linear(Pat::Name(path("x"))),
        guard: Some(infix(var("x"), "=", value)),
        result,
    }
}
