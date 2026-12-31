//! Generate JSON parsers for F# records, unions and enums.
//!
//! Each generated function reads a value from a `System.Text.Json.Nodes.JsonNode`. For example,
//! suppose that `Types.fs` contains
//!
//! ```fsharp
//! namespace N
//!
//! type R = { A : int ; B : string option }
//! ```
//!
//! and that the project's manifest has this output:
//!
//! ```toml
//! [[output]]
//! file = "Json.fs"
//! generator = { package = "WoofWare.Doggerel.Plugins.JsonParse" }
//!
//! [output.inputs]
//! source = "Types.fs"
//!
//! [output.parameters.types]
//! R = "module"
//! ```
//!
//! Then the generator writes
//!
//! ```fsharp
//! namespace N
//!
//! /// Module containing JSON parsing methods for the R type
//! [<RequireQualifiedAccess>]
//! [<CompilationRepresentation(CompilationRepresentationFlags.ModuleSuffix)>]
//! module R =
//!     /// Parse from a JSON node.
//!     let jsonParse (node : System.Text.Json.Nodes.JsonNode) : R =
//!         let arg_1 =
//!             match node.["b"] |> Option.ofObj with
//!             | None -> None
//!             | Some v -> v.AsValue().GetValue<System.String> () |> Some
//!         let arg_0 =
//!             match node.["a"] |> Option.ofObj with
//!             | None -> raise (System.Collections.Generic.KeyNotFoundException (…))
//!             | Some node -> node.AsValue().GetValue<System.Int32> ()
//!         { A = arg_0 ; B = arg_1 }
//! ```
//!
//! # Parameters
//!
//! The only parameter is `types`. It is a table that lists the types to generate parsers for, and
//! says where to define the function for each one:
//!
//! * `"module"`: in a module with the same name as the type, as above.
//! * `"extension"`: as a static member of the type, in a module called `RJsonParseExtension`. F#
//!   opens that module automatically along with its namespace. Use this if the type contains itself,
//!   if it is inside a module, or if you already have a module with the type's name.
//!
//! Either way, you call the function as `R.jsonParse`. To call an extension, you have to open the
//! type's namespace.
//!
//! If a file has several types with the same name, give as much of the full name as it takes to tell
//! them apart, in quotation marks and without any backticks:
//!
//! ```toml
//! [output.parameters.types]
//! "Foo.Person" = "module"
//! "Foo.Bar.Person" = "extension"
//! ```
//!
//! A name can also mean both a type with type parameters and one without. The generator then takes
//! the one without.
//!
//! The only attributes that the generator reads are `JsonPropertyName`, `JsonExtensionData` and
//! `JsonNumberHandling`, which are part of .NET.
//!
//! # Which field types does it support?
//!
//! The generator only looks at syntax, so it recognises a type by how you write it. It knows these types:
//!
//! * F#'s names for numbers, except `nativeint` and `unativeint`; and `bool`, `char`, `string`,
//!   `bigint` and `unit`;
//! * `DateOnly`, `DateTime`, `DateTimeOffset`, `Guid`, `Uri`, `BigInteger` and `JsonNode`, with all
//!   or part of their namespaces, or none;
//! * a number with a unit of measure that is a single name, such as `int<kg>`;
//! * `list`, `array` and `t[]` of any of these types;
//! * `Map`, `Dictionary`, `IDictionary` and `IReadOnlyDictionary` from `string` or `Uri` to any of
//!   these types;
//! * `option` and `Nullable` of any of these types except another `option` or `Nullable`.
//!
//! It assumes that any other name is a type with a `jsonParse` function. That includes
//! `System.Int32`, so write `int`.
//!
//! # Compiling the result
//!
//! Compile the generated file after the source. Generation can succeed even though the F# compiler
//! will report an error:
//!
//! * The generated file has none of the source's `open`s, so names in attributes may need to be
//!   written in full. The same goes for a field's type, unless it is declared in the same file and
//!   the source needs no `open` to find it.
//! * A field's type might not have a `jsonParse` function.
//! * The generated module might clash with another module in the project.
//!
//! # Compared with WoofWare.Myriad
//!
//! This began as a port of the `JsonParse` plugin of WoofWare.Myriad.Plugins. The plugin chooses
//! types by the attribute `[<JsonParse>]`, which this generator ignores. The parsers themselves are
//! the same as in version 11.0.16 of the plugin, and the tests compare them. That includes some
//! behaviour that may surprise you:
//!
//! * `JsonNumberHandling` with any single name from that enum except `Strict` means
//!   `AllowReadingFromString`.
//! * If a required property is `null`, the error message says that it's missing.
//!
//! The generated file differs from the plugin's in these ways:
//!
//! * It has the plugin's doc comments, except the one on `type R with` in an extension. That
//!   doesn't declare anything, so no editor would show it. It has no other comments.
//! * If the source uses conditional compilation (`#if`), this generator reads what is left once the
//!   project's symbols are applied. The plugin assumes that no symbol is defined.
//! * It has the parsers in the order of the source. The plugin groups them by namespace.
//! * It can have parsers for types in modules, which the plugin passes over.
//!
//! # What does it refuse?
//!
//! The generator refuses the whole file if any type that you choose:
//!
//! * isn't a record, union or enum;
//! * has type parameters, or is a record that spreads another record's fields;
//! * is in a module, and is to have a module of its own;
//! * is private to a module, or has a representation that is;
//! * is in `namespace global`, or in no namespace;
//! * is in a namespace with several parts, the first of which is in backticks (the plugin loses
//!   them);
//! * has a field of a type that isn't in the list above. Parentheses around a type don't matter;
//! * has a field whose type you also chose, in the same namespace, but whose `jsonParse` isn't
//!   defined yet. That is a type later in the file, or the type itself unless it has an extension;
//! * has a field whose type you also chose, with an extension that is in another namespace;
//! * has a `JsonExtensionData` field that isn't a `Dictionary<string, _>`;
//! * is a union with a case that has an unnamed field, or that is declared with a function type;
//! * is an enum whose values aren't `int32`s;
//! * has a `JsonPropertyName` or `JsonNumberHandling` whose argument isn't made of strings and
//!   names, or contains a string that isn't valid Unicode;
//! * uses a name that the generated function uses for a variable, such as `node`, in an attribute,
//!   as a field's type, or as the name of a union or an enum;
//! * is called `RModule` when another chosen type in the namespace is called `R`. F# would compile
//!   the module `R` to that name;
//! * has a field or a case whose name contains a letter whose lower-case form we don't know
//!   (`doggerel_shared::read::first_lowered`).

mod json;

use borzoi_print::names::{Ident, LongIdent};
use borzoi_print::tree::{Const, Expr, ForSource, MatchClause, Pat, Type};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;
use doggerel_shared::build::{
    E, V, apply, at, call, call_generic, call_with, case, clause, if_else, infix, lambda, let_in,
    linear, match_with, name, path, pipe, string, unit, var,
};
use doggerel_shared::function::{self, Context, Function, Shape};
use doggerel_shared::json::extension_data;
use doggerel_shared::read::{
    all_lowered, attributes, bare, constant, first_lowered, is_serialization, name_of_token,
    path_of, unquoted, whole,
};

use json::{ALLOW_READING_FROM_STRING, is_equal, read_property, required};

/// The function generated for each type.
const FUNCTION: Function = Function {
    name: "jsonParse",
    doc: "Parse from a JSON node.",
    about: "JSON parsing",
    plural: "parsers",
    extension: "JsonParseExtension",
    signature: |this| {
        let node = Pat::Typed {
            pat: Box::new(Pat::Name(path("node"))),
            ty: Type::Name(path("System.Text.Json.Nodes.JsonNode")),
        };
        (node, Type::Name(this.clone()))
    },
    variables: &[
        "elt", "exc", "key", "kvp", "node", "result", "ty", "v", "value", "x",
    ],
    numbered: "arg_",
};

#[doc(hidden)]
pub use doggerel_shared::read::lower;

borzoi_generator_author::export!();

/// The generator, as the function that a host calls (`docs/generator-protocol.md` of borzoi).
pub fn step(input: &[u8]) -> Vec<u8> {
    borzoi_generator_author::step(input, |given| function::generate(given, &FUNCTION, body_of))
}

/// The body of the function for a type of the shape `shape`.
fn body_of(context: &Context, shape: Shape<'_>) -> Result<E, String> {
    // The body has the paths of the cases, where a variable could hide the type.
    let no_variable = || {
        let hidden = context.no_variable(&context.path()?);
        hidden.map_err(|why| format!("has {why}"))
    };
    match shape {
        Shape::Record(record) => record_of(context, record),
        Shape::Union(union) => {
            no_variable()?;
            union_of(context, union)
        }
        Shape::Enum(cases) => {
            no_variable()?;
            enum_of(context, cases)
        }
    }
}

/// The argument of the last `JsonNumberHandling` in `attributes`, if there is one.
fn handling(context: &Context, attributes: &[v11::Attribute<'_>]) -> Result<Option<E>, String> {
    let mut given = attributes.iter().rev();
    let Some(given) = given.find(|given| is_serialization(given, "JsonNumberHandling")) else {
        return Ok(None);
    };
    let of = |why| format!("its JsonNumberHandling has {why}");
    let arg = given.arg().ok_or_else(|| of("no argument".to_owned()))?;
    let path = path_of(bare(arg).map_err(of)?);
    if let Some([before @ .., last]) = path.as_deref() {
        let full = [
            "System",
            "Text",
            "Json",
            "Serialization",
            "JsonNumberHandling",
        ];
        let before = before.iter().map(|word| unquoted(word)).collect::<Vec<_>>();
        if !before.is_empty() && full.ends_with(&before) {
            // `Strict` means what having no attribute does.
            let is_strict = unquoted(last) == "Strict";
            return Ok((!is_strict).then(|| var(ALLOW_READING_FROM_STRING)));
        }
    }
    let handling = constant(arg).map_err(of)?;
    context.names_no_variable(&handling).map_err(of)?;
    Ok(Some(handling))
}

/// A field of a record.
struct Field<'t> {
    name: Ident,
    ty: v11::Type<'t>,
    property: E,
    handling: Option<E>,
    is_extension_data: bool,
}

/// The value of the record `record`: each field is a variable, the last of them first, and then
/// the record is made.
fn record_of(context: &Context, record: v11::RecordRepr<'_>) -> Result<E, String> {
    let mut fields = Vec::new();
    for item in record.items() {
        let v11::RecordReprItem::Field(field) = item else {
            return Err("has the fields of another type".to_owned());
        };
        let token = field.ident().unwrap_or_default();
        let field =
            field_of(context, field).map_err(|why| format!("has a field {token}: {why}"))?;
        fields.push(field);
    }
    let made = fields.iter().enumerate().map(|(i, field)| {
        let field = LongIdent::single(field.name.clone());
        (field, var(&format!("arg_{i}")))
    });
    let mut body = Expr::Record {
        copy: None,
        fields: Vec1::from_vec(made.collect()).ok_or("has no fields")?,
    };
    for (i, field) in fields.iter().enumerate() {
        let of = |why| format!("has a field {}: {why}", field.name.as_str());
        let value = if field.is_extension_data {
            rest_of(context, &fields, field).map_err(of)?
        } else {
            let json = context.json(field.ty).map_err(of)?;
            read_property(&json, field.handling.as_ref(), field.property.clone())
        };
        body = let_in(&format!("arg_{i}"), value, body);
    }
    Ok(body)
}

fn field_of<'t>(context: &Context, field: v11::RecordFieldDecl<'t>) -> Result<Field<'t>, String> {
    let ident = whole(field.ident(), "a field")?;
    let attributes = attributes(field.attributes());
    let mut all = attributes.iter();
    Ok(Field {
        name: name_of_token(ident)?,
        ty: whole(field.ty(), "a field")?,
        property: context.property(ident, &attributes)?.name,
        handling: handling(context, &attributes)?,
        is_extension_data: all.any(|given| is_serialization(given, "JsonExtensionData")),
    })
}

/// The value of `field`, which has what `node` has that is no other of `fields`.
fn rest_of(context: &Context, fields: &[Field<'_>], field: &Field<'_>) -> Result<E, String> {
    let of = extension_data(field.ty)
        .ok_or("it is JsonExtensionData, and its type is no `Dictionary<string, _>`")?;
    let json = context.json(of)?;
    let others = fields.iter().filter(|other| !other.is_extension_data);
    let is_other = others
        .map(|other| infix(var("key"), "=", other.property.clone()))
        .reduce(|a, b| infix(a, "||", b))
        .unwrap_or(Expr::Const(Const::Bool(false)));
    let value = read_property(&json, field.handling.as_ref(), var("key"));
    let add = call_with(var("result.Add"), Vec2::new(var("key"), value, Vec::new()));
    let entry = Pat::Tuple(Vec2::new(
        Pat::Name(path("key")),
        Pat::Name(path("value")),
        Vec::new(),
    ));
    let each = Expr::ForEach {
        pat: linear(case("KeyValue", entry)),
        source: Box::new(ForSource::Expr(var("node"))),
        body: Box::new(if_else(is_other, unit(), add)),
    };
    let of = Vec1::new(Type::Name(path("string")), vec![context.ty(of)?]);
    let empty = call(at("System.Collections.Generic.Dictionary", of));
    let body = Expr::Sequential(Box::new(each), Box::new(var("result")));
    let body = let_in("node", call(var("node.AsObject")), body);
    Ok(let_in("result", empty, body))
}

/// The value of the union `union`: its case is the property `type`, and the fields of the case
/// are those of the property `data`.
fn union_of(context: &Context, union: v11::UnionRepr<'_>) -> Result<E, String> {
    let mut clauses = Vec::new();
    for case in union.cases() {
        let token = case.ident().or(case.operator_name()).unwrap_or_default();
        let clause = case_of(context, case).map_err(|why| format!("has a case {token}: {why}"))?;
        clauses.push(clause);
    }
    let message = infix(string("Unrecognised 'type' field value: "), "+", var("v"));
    clauses.push(clause(
        Pat::Name(path("v")),
        apply(var("failwith"), message),
    ));
    let first = clauses.remove(0);
    let text = call_generic(var("v"), "GetValue", Type::Name(path("string")));
    Ok(let_in(
        "ty",
        pipe(required("type"), lambda("v", text)),
        match_with(var("ty"), first, clauses),
    ))
}

/// The clause for the case `case` of a union.
fn case_of(context: &Context, case: v11::UnionCase<'_>) -> Result<MatchClause<V>, String> {
    let ident = case.ident().ok_or("it is an operator's")?;
    if case.full_type().is_some() {
        return Err("it is given as a function's type".to_owned());
    }
    let property = context.property(ident, &attributes(case.attributes()))?;
    let made = Expr::Name(context.case(name_of_token(ident)?)?);
    let mut values = Vec::new();
    for field in case.fields() {
        let ident = field
            .ident()
            .ok_or("it has a field with no name, by which to find it in JSON")?;
        let of = |why| format!("it has a field {ident}: {why}");
        let json = context.json(whole(field.ty(), "a field")?).map_err(of)?;
        let property = string(first_lowered(unquoted(ident)).map_err(of)?);
        values.push(read_property(&json, None, property));
    }
    let made = match Vec2::from_vec(values.clone()) {
        Some(values) => Some(call_with(made.clone(), values)),
        None => values.pop().map(|value| apply(made.clone(), value)),
    }
    .map_or(made, |made| let_in("node", required("data"), made));
    Ok(match property.name {
        Expr::Const(name) if property.is_literal => clause(Pat::Const(name), made),
        name => is_equal(name, made),
    })
}

/// The value of an enum of the cases `cases`: a number is one of them, and so is a string that is
/// the name of one, in letters of any case.
fn enum_of(context: &Context, cases: v11::EnumRepr<'_>) -> Result<E, String> {
    let mut clauses = Vec::new();
    for case in cases.cases() {
        let token = case.ident().or(case.operator_name()).unwrap_or_default();
        let clause = enum_case_of(context, case);
        clauses.push(clause.map_err(|why| format!("has a case {token}: {why}"))?);
    }
    let failed = |message: &str, of: E| apply(var("failwith"), infix(string(message), "+", of));
    clauses.push(clause(
        Pat::Name(path("v")),
        failed("Unrecognised value for enum: ", var("v")),
    ));
    let first = clauses.remove(0);
    let get = |ty| call_generic(call(var("node.AsValue")), "GetValue", Type::Name(path(ty)));
    let text = call_generic_of(get("string"), "ToLowerInvariant");
    let this = Vec1::new(Type::Name(context.path()?), Vec::new());
    Ok(match_with(
        call(var("node.GetValueKind")),
        clause(
            Pat::Name(path("System.Text.Json.JsonValueKind.Number")),
            pipe(get("int"), at("enum", this)),
        ),
        vec![
            clause(
                Pat::Name(path("System.Text.Json.JsonValueKind.String")),
                match_with(text, first, clauses),
            ),
            clause(
                Pat::Wildcard,
                failed(
                    "Unrecognised kind for enum of type: ",
                    string(unquoted(&context.this().name)),
                ),
            ),
        ],
    ))
}

/// `of.method ()`
fn call_generic_of(of: E, method: &str) -> E {
    call(Expr::FieldGet {
        expr: Box::new(of),
        field: name(method),
    })
}

/// The clause for the case `case` of an enum.
fn enum_case_of(context: &Context, case: v11::EnumCase<'_>) -> Result<MatchClause<V>, String> {
    let ident = case.ident().ok_or("it is an operator's")?;
    if let v11::Expr::Const(value) = bare(whole(case.value(), "a case")?)? {
        let value = value.literal().unwrap_or_default();
        if !is_int32(value) {
            return Err(format!(
                "its value is {value}, and what the plugin writes is for an `int32`"
            ));
        }
    }
    let written = all_lowered(unquoted(ident))?;
    Ok(clause(
        Pat::Const(Const::String(written)),
        Expr::Name(context.case(name_of_token(ident)?)?),
    ))
}

/// Whether the constant `literal` is of the type `int32`: a whole number with no suffix but `l`.
fn is_int32(literal: &str) -> bool {
    let digits = literal.trim_start_matches(['-', '+']);
    let digits = digits.strip_suffix('l').unwrap_or(digits);
    let (digits, is_digit): (&str, fn(char) -> bool) = match digits.get(..2) {
        Some("0x" | "0X") => (&digits[2..], |c| c.is_ascii_hexdigit()),
        Some("0o" | "0O" | "0b" | "0B") => (&digits[2..], |c| c.is_ascii_digit()),
        _ => (digits, |c| c.is_ascii_digit()),
    };
    !digits.is_empty() && digits.chars().all(|c| is_digit(c) || c == '_')
}
