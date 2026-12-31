//! The expression that makes a node of a value of each type.

use borzoi_print::names::LongIdent;
use borzoi_print::tree::{Expr, ForSource, Params, Pat, Type};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;
use doggerel_shared::build::{
    E, apply, at, call, call_with, case, clause, if_else, invariant_culture, lambda, let_in,
    linear, match_with, name, not_null, path, pipe, string, var,
};
use doggerel_shared::function::Context;
use doggerel_shared::json::{Absent, Json, Key, Value};

use crate::{CREATE, FUNCTION, JSON_NODE, JSON_OBJECT, add, for_each_entry};

/// The cases of an option, by names that a union of the user's can't take.
const NONE: &str = "Microsoft.FSharp.Core.Option.None";
const SOME: &str = "Microsoft.FSharp.Core.Option.Some";

/// `first; second`
pub fn sequence(first: E, second: E) -> E {
    Expr::Sequential(Box::new(first), Box::new(second))
}

/// `e :> ty`
pub fn upcast(e: E, ty: Type) -> E {
    Expr::Upcast {
        expr: Box::new(e),
        ty,
    }
}

/// The node for `value`, which is of the type `json`.
///
/// The value always comes before the function that it is given to, so that F# knows its type before it
/// gets to something like `field.HasValue`.
pub fn serialized(context: &Context, json: &Json<'_>, value: E) -> Result<E, String> {
    let of_value = function(context, json)?;
    Ok(match json.absent {
        None => pipe(value, of_value.function),
        Some(absent) => {
            let or_none = match absent {
                Absent::Option => of_option(of_value),
                Absent::Nullable => of_nullable(of_value),
            };
            pipe(
                pipe(value, or_none),
                var("Microsoft.FSharp.Core.Option.toObj"),
            )
        }
    })
}

/// A function that makes a node of a value.
struct ToNode {
    function: E,
    /// Whether F# has the result as a `JsonNode`, and not as one of the types that inherit it.
    is_node: bool,
}

/// `node` as a `JsonNode`, which it already is if `is_node`. F# warns of a needless `:>`.
fn as_node(node: E, is_node: bool) -> E {
    if is_node {
        node
    } else {
        upcast(node, Type::Name(path(JSON_NODE)))
    }
}

/// `fun field -> match field with None -> None | Some field -> Some (node)`
fn of_option(of: ToNode) -> E {
    let node = as_node(pipe(var("field"), of.function), of.is_node);
    lambda(
        "field",
        match_with(
            var("field"),
            clause(Pat::Name(path(NONE)), var(NONE)),
            vec![clause(
                case(SOME, Pat::Name(path("field"))),
                pipe(node, var(SOME)),
            )],
        ),
    )
}

/// `fun field -> if field.HasValue then Some (node) else None`
fn of_nullable(of: ToNode) -> E {
    let node = as_node(pipe(var("field.Value"), of.function), of.is_node);
    lambda(
        "field",
        if_else(var("field.HasValue"), pipe(node, var(SOME)), var(NONE)),
    )
}

/// The function for the values of `json` but for the one that is absent.
fn function(context: &Context, json: &Json<'_>) -> Result<ToNode, String> {
    let other = |function| ToNode {
        function,
        is_node: false,
    };
    let node = |function| ToNode {
        function,
        is_node: true,
    };
    Ok(match &json.value {
        Value::DateOnly
        | Value::DateTime(_)
        | Value::Number(_)
        | Value::Measure(..)
        | Value::Text(_)
        | Value::Guid
        | Value::Uri
        | Value::DateTimeOffset => {
            let (ty, value) = match json.value {
                Value::DateTimeOffset => {
                    // Other types have a `ToString` too.
                    let field = Expr::Typed {
                        expr: Box::new(var("field")),
                        ty: context.full_ty(json.ty)?,
                    };
                    let to_string = Expr::FieldGet {
                        expr: Box::new(field),
                        field: name("ToString"),
                    };
                    let text = apply(to_string, string("o"));
                    (Type::Name(path("Microsoft.FSharp.Core.string")), text)
                }
                // The unit is the source's, whatever it is called.
                Value::Measure(..) => (context.ty(json.ty)?, var("field")),
                _ => (context.full_ty(json.ty)?, var("field")),
            };
            let created = apply(at(CREATE, Vec1::new(ty, Vec::new())), value);
            let message = format!(
                "Expected type {} to be non-null, but received a null value when serialising",
                json.value.called()
            );
            let checked = not_null("field", message, var("field"));
            other(lambda("field", let_in("field", created, checked)))
        }
        // .NET would write the properties of a `BigInteger`, so this parses its digits instead.
        Value::BigInteger => {
            let value = Expr::Typed {
                expr: Box::new(var("field")),
                ty: context.full_ty(json.ty)?,
            };
            let digits = Vec2::new(string("D"), invariant_culture(), Vec::new());
            let digits = call_with(var("value.ToString"), digits);
            let parsed = apply(var("System.Text.Json.Nodes.JsonNode.Parse"), digits);
            let message = "Invariant BigInteger text unexpectedly parsed as JSON null.";
            let checked = not_null("node", message.to_owned(), var("node"));
            let parsed = let_in("node", parsed, checked);
            node(lambda("field", let_in("value", value, parsed)))
        }
        Value::List(of) | Value::Array(of) => {
            let element = serialized(context, of, var("mem"))?;
            let each = Expr::ForEach {
                pat: linear(Pat::Name(path("mem"))),
                source: Box::new(ForSource::Expr(var("field"))),
                body: Box::new(apply(var("arr.Add"), element)),
            };
            let array = call(var("System.Text.Json.Nodes.JsonArray"));
            let body = let_in("arr", array, sequence(each, var("arr")));
            other(lambda("field", body))
        }
        Value::Dictionary(_, key, of) => {
            let value = serialized(context, of, var("value"))?;
            let key = match key {
                Key::String => var("key"),
                // `ToString` would change its escapes.
                Key::Uri => {
                    let ty = key_type(json.ty).ok_or("a dictionary with no key")?;
                    let key = Expr::Typed {
                        expr: Box::new(var("key")),
                        ty: context.full_ty(ty)?,
                    };
                    Expr::FieldGet {
                        expr: Box::new(key),
                        field: name("OriginalString"),
                    }
                }
            };
            let entry = let_in("key", key, add("ret", var("key"), value));
            let each = for_each_entry(var("field"), entry);
            let body = let_in("ret", call(var(JSON_OBJECT)), sequence(each, var("ret")));
            other(lambda("field", body))
        }
        Value::JsonNode(_) => {
            let ty = Type::Name(path(JSON_NODE));
            let null = at(
                "Microsoft.FSharp.Core.Operators.Unchecked.defaultof",
                Vec1::new(ty.clone(), Vec::new()),
            );
            let typed = Expr::Typed {
                expr: Box::new(var("node")),
                ty,
            };
            let clone = call(Expr::FieldGet {
                expr: Box::new(typed),
                field: name("DeepClone"),
            });
            node(lambda(
                "node",
                match_with(
                    pipe(var("node"), var("Microsoft.FSharp.Core.Operators.box")),
                    clause(Pat::Null, null),
                    vec![clause(Pat::Wildcard, clone)],
                ),
            ))
        }
        // The function never looks at the value. So it says the type, or F# wouldn't notice that somebody has
        // another type called `Unit`.
        Value::Unit => other(Expr::Lambda {
            params: Params::new(Vec1::new(
                Pat::Typed {
                    pat: Box::new(Pat::Name(path("value"))),
                    ty: Type::Name(path("Microsoft.FSharp.Core.Unit")),
                },
                Vec::new(),
            ))
            .expect("one name"),
            body: Box::new(call(var(JSON_OBJECT))),
        }),
        Value::Named(of) => {
            let mut function = of.0.clone().into_vec();
            function.push(name(FUNCTION.name));
            let function = Vec1::from_vec(function).expect("a name");
            node(Expr::Name(LongIdent(function)))
        }
    })
}

/// The type of the keys of `ty`, a dictionary.
fn key_type(ty: v11::Type<'_>) -> Option<v11::Type<'_>> {
    let v11::Type::App(app) = ty else {
        return None;
    };
    app.type_args().into_iter().next()
}
