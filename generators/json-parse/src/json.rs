//! The expression that reads a value of each type from a node.

use borzoi_print::names::LongIdent;
use borzoi_print::tree::{Expr, MatchClause, Pat, Type};
use borzoi_print::vec::{Vec1, Vec2};
use doggerel_shared::build::{
    E, V, apply, call, call_generic, call_with, case, clause, if_else, infix, invariant_culture,
    lambda, let_in, linear, match_with, name, path, pipe, string, unit, var,
};
use doggerel_shared::json::{Absent, Json, Key, Keyed, Number, Text, Value};

use crate::FUNCTION;

/// `node.AsValue().GetValue<ty> ()`
fn get_value(node: &str, ty: &str) -> E {
    let value = call(var(&format!("{node}.AsValue")));
    call_generic(value, "GetValue", Type::Name(path(ty)))
}

/// `node.AsValue().GetValue<string> () |> parse`
fn from_string(node: &str, parse: &str) -> E {
    pipe(get_value(node, "string"), var(parse))
}

/// `ty.Parse (node.AsValue().GetValue<string> (), CultureInfo.InvariantCulture, …)`
fn parsed(node: &str, ty: &str, rest: Vec<E>) -> E {
    let text = get_value(node, "string");
    let args = Vec2::new(text, invariant_culture(), rest);
    call_with(var(&format!("{ty}.Parse")), args)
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
    let parse = match number.system {
        // This is the same in every culture, and can't be given one.
        "Boolean" => apply(var("System.Boolean.Parse"), get_value(node, "string")),
        _ => parsed(node, &system, Vec::new()),
    };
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
        Value::DateOnly => parsed(node, "System.DateOnly", Vec::new()),
        Value::DateTime(_) => {
            // Without this, a time in UTC is converted to the machine's time zone.
            let style = var("System.Globalization.DateTimeStyles.RoundtripKind");
            parsed(node, "System.DateTime", vec![style])
        }
        Value::DateTimeOffset => parsed(node, "System.DateTimeOffset", Vec::new()),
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
                vec![invariant_culture()],
            ),
        ),
        Value::JsonNode(_) => var(node),
        Value::Unit => unit(),
        Value::Named(of) => {
            let mut function = of.0.clone().into_vec();
            function.push(name(FUNCTION.name));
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
