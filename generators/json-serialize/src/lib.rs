//! Generate JSON serializers for F# records, unions and enums.
//!
//! Each generated function turns a value into a `System.Text.Json.Nodes.JsonNode`. For example,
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
//! generator = { package = "WoofWare.Doggerel.Plugins.JsonSerialize" }
//!
//! [output.inputs]
//! source = "Types.fs"
//!
//! [output.parameters.types]
//! R = "module"
//! ```
//!
//! Then the generator writes a module `R` with a function `toJsonNode : R -> JsonNode`, which gives
//! `{ "a": 3, "b": "text" }` for `{ A = 3 ; B = Some "text" }`.
//!
//! The generator `json-parse` has the same parameters, field types and attributes, and its documentation
//! describes them. Its parsers read what these functions write. Turn the node into text first, and parse
//! that: the node itself has .NET values in it, such as a `DateTime`, where a parser expects a string.
//!
//! This generator also has the same limits as `json-parse`, with these differences:
//!
//! * An extension is in a module called `RJsonSerializeExtension`.
//! * The names of fields and cases are strings in the generated file. If an attribute has the name of a
//!   constant, as in `[<JsonPropertyName(Names.Id)>]`, then this generator works out its value. It can do
//!   that for a `[<Literal>]` in a module that is before the type, under the same `namespace` line, if there
//!   is no `open` in between, and no other module of that name in the file. Otherwise, use a string.
//! * Two fields, or two cases, can't have the same name in JSON.
//! * A type can have both a parser and a serializer. If both are modules, F# reports that there are
//!   two modules called `R`, so make at least one of them an extension.
//!
//! # What it writes
//!
//! * A record is an object with a property for each field. An `option` or a `Nullable` with no value
//!   is `null`.
//! * A `JsonExtensionData` field adds each of its entries to that object. If an entry has the name of
//!   another property, the function raises an exception.
//! * A case of a union is an object. Its property `type` has the name of the case, and `data` has an
//!   object with the case's fields, if there are any.
//! * An enum is its number. The function raises an exception for a number that no case has. That includes
//!   several cases of a `[<Flags>]` enum together.
//! * `unit` is an empty object.
//!
//! The function raises an exception for a `null` in a field that can't have one, such as a `string`. It
//! doesn't look for a `null` in place of a whole record or union. A `JsonNode` can be
//! `null`, as that is how .NET has JSON's `null`. The parsers don't accept that unless the field is an
//! option.
//!
//! .NET writes a `char` that is half of a surrogate pair as U+FFFD, and so does this. Use a `string` for text
//! that might have one.
//!
//! A `Uri` is written as it was given. The parsers can't read one that is relative.
//!
//! # Compared with WoofWare.Myriad
//!
//! This began as a port of the `JsonSerialize` plugin of WoofWare.Myriad.Plugins, and writes the same
//! JSON. The differences are:
//!
//! * The manifest chooses the types, and the generator ignores the attribute `[<JsonSerialize>]`.
//! * The key of a `Map` or another dictionary must be a `string` or a `Uri`, as those are the keys
//!   that `json-parse` can read.
//! * Myriad ignores what is in the next section.
//!
//! # Attributes
//!
//! Three attributes of `System.Text.Json.Serialization` can change what .NET would write, and this
//! generator doesn't support them: `JsonConverter`, `JsonIgnore` and `JsonNumberHandling`. It refuses a type
//! that has one, or that has one on a field or a case, instead of writing something that you didn't expect.
//! So an enum can't have a `JsonStringEnumConverter`.
//!
//! A generator only sees the text of one file. So this one recognises an attribute by the end of its name,
//! and takes it to be .NET's. It doesn't notice an attribute that you use by an abbreviation, as in
//! `type Name = JsonPropertyNameAttribute`.
//!
//! # Applications that are trimmed
//!
//! The generated code uses `JsonValue.Create<T>`, as WoofWare.Myriad's does. .NET implements that with
//! reflection. So the function raises an exception in an application that sets
//! `JsonSerializerIsReflectionEnabledByDefault` to `false`, which publishing with `PublishTrimmed` does.
//!
//! # Names that mean something else
//!
//! In the same way, it takes `int`, `Guid` and so on to be the usual types. If a name like that is of a type
//! of your own, then the generated file doesn't compile.
//!
//! It refuses a type if a module that is `[<AutoOpen>]`, in the same file and namespace, has another type of
//! that name, even a private one. It can't see such a module in another file.

mod json;

use std::collections::BTreeSet;

use borzoi_print::names::LongIdent;
use borzoi_print::tree::{Const, Expr, ForSource, MatchClause, Pat, Type};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;
use doggerel_shared::build::{
    E, V, apply, call, call_with, case, clause, let_in, linear, match_with, name, path, string, var,
};
use doggerel_shared::function::{self, Context, Function, Shape};
use doggerel_shared::json::extension_data;
use doggerel_shared::read::{
    attributes, bare, first_lowered, int32, is_attribute, name_of_token, unquoted, whole,
};
use doggerel_shared::source::What;

use json::{sequence, serialized, upcast};

/// The function generated for each type.
const FUNCTION: Function = Function {
    name: "toJsonNode",
    doc: "Serialize to a JSON node",
    about: "JSON serializing",
    plural: "serializers",
    extension: "JsonSerializeExtension",
    signature: |this| {
        let input = Pat::Typed {
            pat: Box::new(Pat::Name(path("input"))),
            ty: Type::Name(this.clone()),
        };
        (input, Type::Name(path(JSON_NODE)))
    },
    variables: &[
        "arr", "dataNode", "field", "input", "key", "mem", "node", "ret", "v", "value",
    ],
    numbered: "arg",
};

const JSON_NODE: &str = "System.Text.Json.Nodes.JsonNode";
const JSON_OBJECT: &str = "System.Text.Json.Nodes.JsonObject";
const CREATE: &str = "System.Text.Json.Nodes.JsonValue.Create";

borzoi_generator_author::export!();

/// The generator, as the function that a host calls (`docs/generator-protocol.md` of borzoi).
pub fn step(input: &[u8]) -> Vec<u8> {
    borzoi_generator_author::step(input, |given| {
        function::generate(given, &FUNCTION, |context, shape| {
            if let What::Type(defn) = context.this().what {
                supported(&attributes(defn.attributes()))?;
            }
            match shape {
                Shape::Record(record) => record_of(context, record),
                Shape::Union(union) => union_of(context, union),
                Shape::Enum(cases) => enum_of(context, cases),
            }
        })
    })
}

/// `let node = JsonObject () in fill; node :> _`
fn node_filled_by(fill: E) -> E {
    let node = upcast(var("node"), Type::Anon);
    let_in("node", call(var(JSON_OBJECT)), sequence(fill, node))
}

/// `to.Add (key, value)`
fn add(to: &str, key: E, value: E) -> E {
    let add = var(&format!("{to}.Add"));
    call_with(add, Vec2::new(key, value, Vec::new()))
}

/// The node for the record `record`.
fn record_of(context: &Context, record: v11::RecordRepr<'_>) -> Result<E, String> {
    let mut fields = Vec::new();
    let mut names = BTreeSet::new();
    let mut has_rest = false;
    for item in record.items() {
        let v11::RecordReprItem::Field(field) = item else {
            return Err("has the fields of another type".to_owned());
        };
        let token = field.ident().unwrap_or_default();
        let is_rest = attributes(field.attributes());
        let mut is_rest = is_rest.iter();
        let is_rest = is_rest.any(|given| is_attribute(given, "JsonExtensionData"));
        if is_rest && has_rest {
            return Err(
                "has several fields that are JsonExtensionData, and .NET allows one".to_owned(),
            );
        }
        has_rest |= is_rest;
        let field = field_of(context, field, &mut names)
            .map_err(|why| format!("has a field {token}: {why}"))?;
        fields.push(field);
    }
    let fields = fields
        .into_iter()
        .rev()
        .reduce(|rest, field| sequence(field, rest));
    Ok(node_filled_by(Expr::Do(Box::new(
        fields.ok_or("has no fields")?,
    ))))
}

/// What adds a field of a record to `node`. `names` are those that JSON has for the fields before it.
fn field_of(
    context: &Context,
    field: v11::RecordFieldDecl<'_>,
    names: &mut BTreeSet<String>,
) -> Result<E, String> {
    let ident = whole(field.ident(), "a field")?;
    let attributes = attributes(field.attributes());
    supported(&attributes).map_err(|why| format!("it {why}"))?;
    let ty = whole(field.ty(), "a field")?;
    let of_input = Vec1::new(name("input"), vec![name_of_token(ident)?]);
    let of_input = Expr::Name(LongIdent(of_input));
    let mut all = attributes.iter();
    if all.any(|given| is_attribute(given, "JsonExtensionData")) {
        let of = extension_data(ty)
            .ok_or("it is JsonExtensionData, and its type is no `Dictionary<string, _>`")?;
        let value = serialized(context, &context.json(of)?, var("value"))?;
        return Ok(for_each_entry(of_input, add("node", var("key"), value)));
    }
    let property = context.property_text(ident, &attributes)?;
    if !names.insert(property.clone()) {
        return Err("it has the same name in JSON as another field".to_owned());
    }
    let value = serialized(context, &context.json(ty)?, of_input)?;
    Ok(add("node", string(property), value))
}

/// `for KeyValue (key, value) in entries do body`
fn for_each_entry(entries: E, body: E) -> E {
    let entry = Pat::Tuple(Vec2::new(
        Pat::Name(path("key")),
        Pat::Name(path("value")),
        Vec::new(),
    ));
    Expr::ForEach {
        pat: linear(case("Microsoft.FSharp.Core.Operators.KeyValue", entry)),
        source: Box::new(ForSource::Expr(entries)),
        body: Box::new(body),
    }
}

/// Attributes that change what .NET would write, and that this generator doesn't support.
const UNSUPPORTED: &[&str] = &["JsonConverter", "JsonIgnore", "JsonNumberHandling"];

/// Refuses `attributes`, of a type, a field or a case, if one of them is not supported.
fn supported(attributes: &[v11::Attribute<'_>]) -> Result<(), String> {
    let mut names = UNSUPPORTED.iter();
    let given = names.find(|name| attributes.iter().any(|given| is_attribute(given, name)));
    if let Some(name) = given {
        return Err(format!(
            "has the attribute {name}, which this generator doesn't support"
        ));
    }
    // .NET reads those of the property that F# makes for a field, and not those of anything else.
    for name in ["JsonPropertyName", "JsonExtensionData"] {
        let mut given = attributes.iter().filter(|given| is_attribute(given, name));
        if let Some(target) = given.find_map(|given| given.target().filter(|t| *t != "property")) {
            return Err(format!(
                "has the attribute {name} for its {target}, and .NET only reads one that is for a property"
            ));
        }
    }
    Ok(())
}

/// The node for the union `union`: the property `type` is the case, and `data` has its fields.
fn union_of(context: &Context, union: v11::UnionRepr<'_>) -> Result<E, String> {
    let mut names = BTreeSet::new();
    let mut clauses = Vec::new();
    for case in union.cases() {
        let token = case.ident().or(case.operator_name()).unwrap_or_default();
        let of = |why| format!("has a case {token}: {why}");
        let (name, clause) = case_of(context, case).map_err(of)?;
        if !names.insert(name) {
            return Err(of("it has the same name in JSON as another case".to_owned()));
        }
        clauses.push(clause);
    }
    let clauses = Vec1::from_vec(clauses).ok_or("has no cases")?;
    Ok(node_filled_by(Expr::Match {
        scrutinee: Box::new(var("input")),
        clauses,
    }))
}

/// What the case `case` of a union is called in JSON, and its clause.
fn case_of(
    context: &Context,
    case: v11::UnionCase<'_>,
) -> Result<(String, MatchClause<V>), String> {
    let ident = case.ident().ok_or("it is an operator's")?;
    if case.full_type().is_some() {
        return Err("it is given as a function's type".to_owned());
    }
    let attributes = attributes(case.attributes());
    supported(&attributes).map_err(|why| format!("it {why}"))?;
    let property = context.property_text(ident, &attributes)?;
    let name = context.case(name_of_token(ident)?)?;
    let of_type = add(
        "node",
        string("type"),
        apply(var(CREATE), string(property.clone())),
    );
    let mut names = BTreeSet::new();
    let mut args = Vec::new();
    let mut fields = Vec::new();
    for (i, field) in case.fields().enumerate() {
        let ident = field
            .ident()
            .ok_or("it has a field with no name to give it in JSON")?;
        let of = |why| format!("it has a field {ident}: {why}");
        let json = context.json(whole(field.ty(), "a field")?).map_err(of)?;
        let property = first_lowered(unquoted(ident)).map_err(of)?;
        if !names.insert(property.clone()) {
            return Err(of(
                "it has the same name in JSON as another field".to_owned()
            ));
        }
        let arg = format!("arg{i}");
        let value = serialized(context, &json, var(&arg)).map_err(of)?;
        fields.push(add("dataNode", string(property), value));
        args.push(Pat::Name(path(&arg)));
    }
    let last = match Vec2::from_vec(args.clone()) {
        Some(args) => Some(Pat::Tuple(args)),
        None => args.pop(),
    };
    let Some(last) = last else {
        return Ok((property, clause(Pat::Name(name), of_type)));
    };
    let pat = Pat::Ctor {
        name,
        exprs: Vec::new(),
        last: Box::new(last),
    };
    let data = fields.into_iter().rev().fold(
        add("node", string("data"), var("dataNode")),
        |rest, field| sequence(field, rest),
    );
    let data = let_in("dataNode", call(var(JSON_OBJECT)), data);
    Ok((property, clause(pat, sequence(of_type, data))))
}

/// The node for an enum of the cases `cases`, which is its number.
fn enum_of(context: &Context, cases: v11::EnumRepr<'_>) -> Result<E, String> {
    let mut values = BTreeSet::new();
    let mut clauses = Vec::new();
    for case in cases.cases() {
        let token = case.ident().or(case.operator_name()).unwrap_or_default();
        let (value, clause) =
            enum_case_of(context, case).map_err(|why| format!("has a case {token}: {why}"))?;
        // F# warns of a clause for a value that an earlier one has.
        if values.insert(value) {
            clauses.push(clause);
        }
    }
    let message = apply(
        apply(
            var("Microsoft.FSharp.Core.ExtraTopLevelOperators.sprintf"),
            string("Unrecognised value for enum: %O"),
        ),
        var("v"),
    );
    clauses.push(clause(
        Pat::Name(path("v")),
        apply(var("Microsoft.FSharp.Core.Operators.failwith"), message),
    ));
    let first = clauses.remove(0);
    Ok(match_with(var("input"), first, clauses))
}

/// The value of the case `case` of an enum, and its clause.
fn enum_case_of(
    context: &Context,
    case: v11::EnumCase<'_>,
) -> Result<(i32, MatchClause<V>), String> {
    let ident = case.ident().ok_or("it is an operator's")?;
    supported(&attributes(case.attributes())).map_err(|why| format!("it {why}"))?;
    let v11::Expr::Const(value) = bare(whole(case.value(), "a case")?)? else {
        return Err("its value isn't a number".to_owned());
    };
    let value = value.literal().unwrap_or_default();
    let value =
        int32(value).ok_or_else(|| format!("its value is {value}, which isn't an int32"))?;
    let name = context.case(name_of_token(ident)?)?;
    let node = apply(var(CREATE), Expr::Const(Const::Int32(value)));
    Ok((value, clause(Pat::Name(name), node)))
}
