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
//!   (`read::first_lowered`).

mod build;
mod json;
mod read;

use std::collections::BTreeMap;

use borzoi_generator_author::{Given, Stop, Table, Value};
use borzoi_print::doc::{DocComment, DocText};
use borzoi_print::names::{EntityName, EntityPath, Ident, LongIdent, ValueName};
use borzoi_print::tree::{
    Access, Args, Attribute, Binding, BindingHead, Const, ConstructorArgs, Expr, ForSource,
    ImplFile, LetBindings, MatchClause, Member, MemberDefn, MemberParams, ModuleBindings,
    ModuleBody, ModuleDecl, ModuleDecls, Namespace, NamespaceName, NestedModule, ParamGroup,
    Params, Pat, Sections, Type, TypeExtension,
};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;

use build::{
    E, V, apply, at, call, call_generic, call_with, case, clause, if_else, infix, lambda, let_in,
    linear, match_with, name, path, pipe, string, unit, var,
};
use json::{ALLOW_READING_FROM_STRING, Json, is_equal, json, read_property, required};
use read::{
    all_lowered, attributes, bare, constant, first_lowered, is_serialization, name_in_path,
    name_of_token, path_of, unquoted, whole,
};

/// The file whose types are read.
const INPUT: &str = "source";

/// The function generated for each.
const FUNCTION: &str = "jsonParse";

#[doc(hidden)]
pub use read::lower;

borzoi_generator_author::export!();

/// The generator, as the function that a host calls (`docs/generator-protocol.md` of borzoi).
pub fn step(input: &[u8]) -> Vec<u8> {
    borzoi_generator_author::step(input, generate)
}

fn generate(given: &Given) -> Result<ImplFile<V>, Stop> {
    let styles = styles(given.parameters())?;
    let file = given.syntax_tree(INPUT)?;
    let v11::ParsedInput::ImplFile(file) = file.root() else {
        return Err(format!("the input {INPUT:?} is a signature file").into());
    };
    let declared = declared(file);
    let chosen = chosen(&declared, &styles)?;
    let sections = (0..chosen.len()).map(|at| {
        let context = Context {
            declared: &declared,
            all: &chosen,
            at,
        };
        let name = &context.this().name;
        section_of(&context).map_err(|why| Stop::from(format!("{name} {why}")))
    });
    let sections = sections.collect::<Result<_, _>>()?;
    let sections = Vec1::from_vec(sections).ok_or_else(|| NO_TYPES.to_owned())?;
    let sections = Sections::new(sections).map_err(|why| format!("the file: {why:?}"))?;
    Ok(ImplFile::Namespaces(sections))
}

/// The parameter that says which types to generate functions for, and how.
const TYPES: &str = "types";

const NO_TYPES: &str = "the parameter `types` doesn't name any types";

/// Where the function for a type is defined.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    /// In a module with the type's name.
    Module,
    /// In an extension of the type, as a static member.
    Extension,
}

/// The parameters: the types to generate functions for, by their names without backticks.
fn styles(parameters: &Table) -> Result<BTreeMap<&str, Style>, String> {
    if let Some(key) = parameters.keys().find(|key| *key != TYPES) {
        return Err(format!(
            "there is no parameter called {key:?}. The only one is `types`"
        ));
    }
    let types = match parameters.get(TYPES) {
        Some(Value::Table(types)) => types,
        Some(_) => {
            return Err(
                "the parameter `types` isn't a table, such as { Person = \"module\" }".to_owned(),
            );
        }
        None => {
            return Err(
                "the parameter `types` is missing. It says which types to generate \
                        parsers for, such as { Person = \"module\" }"
                    .to_owned(),
            );
        }
    };
    if types.is_empty() {
        return Err(NO_TYPES.to_owned());
    }
    let styles = types.iter().map(|(name, style)| match style {
        Value::Text(style) if style == "module" => Ok((name.as_str(), Style::Module)),
        Value::Text(style) if style == "extension" => Ok((name.as_str(), Style::Extension)),
        // TOML reads `N.Person = "module"` as a table `N`.
        Value::Table(_) => Err(format!(
            "the parameter `types` has a table for {name:?}. If a name has dots in it, put it in \
             quotation marks, such as \"{name}.Person\""
        )),
        _ => Err(format!(
            "the parameter `types` has a value for {name:?} that is neither \"module\" nor \
             \"extension\""
        )),
    });
    styles.collect()
}

/// A type to generate a function for.
#[derive(Clone, Copy)]
struct Chosen<'t> {
    /// Which of what the source declares it is.
    at: usize,
    defn: v11::TypeDefn<'t>,
    style: Style,
}

/// Where the source declares something.
#[derive(Clone)]
struct Place<'t> {
    /// The namespace, or words that say what there is instead.
    namespace: Result<Vec<&'t str>, &'static str>,
    /// The modules in it, from the outside in.
    modules: Vec<&'t str>,
    /// The access of the least accessible of the modules.
    access: Access,
}

/// A type or an exception that the source declares.
struct Declared<'t> {
    place: Place<'t>,
    /// Its own name in the source.
    name: String,
    what: What<'t>,
}

#[derive(Clone, Copy)]
enum What<'t> {
    Type(v11::TypeDefn<'t>),
    Exception,
}

impl Declared<'_> {
    /// Its full name, without backticks.
    fn full(&self) -> Vec<&str> {
        let namespace = self.place.namespace.as_deref().unwrap_or_default();
        let place = namespace.iter().chain(&self.place.modules).copied();
        place.chain([&self.name[..]]).map(unquoted).collect()
    }

    /// Whether it is a type with no type parameters.
    fn is_plain(&self) -> bool {
        matches!(self.what, What::Type(defn) if defn.typar_decls().is_none())
    }
}

/// Those of `declared` that `styles` names, in the order that the source has them.
fn chosen<'t>(
    declared: &[Declared<'t>],
    styles: &BTreeMap<&str, Style>,
) -> Result<Vec<Chosen<'t>>, String> {
    let mut chosen = BTreeMap::new();
    for (&name, &style) in styles {
        let at = find(declared, name)?;
        if chosen.insert(at, style).is_some() {
            let full = declared[at].full().join(".");
            return Err(format!("the parameter `types` names {full} twice"));
        }
    }
    let chosen = chosen
        .into_iter()
        .map(|(at, style)| match declared[at].what {
            What::Type(defn) => Ok(Chosen { at, defn, style }),
            What::Exception => Err(format!("{} is an exception", declared[at].name)),
        });
    chosen.collect()
}

/// Which of `declared` the manifest means by `name`: the one whose full name is that, or else the
/// one whose full name ends with it. If there are several, it is the one that is a type with no type
/// parameters.
fn find(declared: &[Declared<'_>], name: &str) -> Result<usize, String> {
    let words = name.split('.').collect::<Vec<_>>();
    let ends = (0..declared.len()).filter(|&at| declared[at].full().ends_with(&words));
    let ends = ends.collect::<Vec<_>>();
    let exact = ends.iter().copied();
    let exact = exact.filter(|&at| declared[at].full().len() == words.len());
    let exact = exact.collect::<Vec<_>>();
    let named = if exact.is_empty() { ends } else { exact };
    let plain = named.iter().copied().filter(|&at| declared[at].is_plain());
    match (&named[..], &plain.collect::<Vec<_>>()[..]) {
        ([], _) => Err(format!("the input {INPUT:?} has no type called {name}")),
        ([at], _) | (_, [at]) => Ok(*at),
        _ => {
            let full = named.iter().map(|&at| declared[at].full().join("."));
            let full = full.collect::<Vec<_>>().join(", ");
            Err(format!(
                "the input {INPUT:?} has several types called {name}: {full}. Give more of the \
                 full name of the one that you mean"
            ))
        }
    }
}

/// What `file` declares, in order.
fn declared(file: v11::ImplFile<'_>) -> Vec<Declared<'_>> {
    let mut all = Vec::new();
    for section in file.modules() {
        let names = section.long_id();
        let names = names.map(|name| name.idents().collect::<Vec<_>>());
        let mut names = names.unwrap_or_default();
        let mut modules = Vec::new();
        let namespace = match section.kind() {
            v11::ModuleOrNamespaceKind::DeclaredNamespace => Ok(names),
            v11::ModuleOrNamespaceKind::GlobalNamespace => Err("is in `namespace global`"),
            v11::ModuleOrNamespaceKind::NamedModule => {
                modules.extend(names.pop());
                let names = Some(names).filter(|names| !names.is_empty());
                names.ok_or(IN_NO_NAMESPACE)
            }
            _ => Err(IN_NO_NAMESPACE),
        };
        let place = Place {
            namespace,
            modules,
            access: access(section.access()),
        };
        declared_in(section.decls(), &place, &mut all);
    }
    all
}

const IN_NO_NAMESPACE: &str = "is in no namespace";

/// Appends to `all` what is declared in `decls`, which are at `place`, and in the modules in them.
fn declared_in<'t>(
    decls: impl Iterator<Item = v11::ModuleDecl<'t>>,
    place: &Place<'t>,
    all: &mut Vec<Declared<'t>>,
) {
    let declare = |name, what| Declared {
        place: place.clone(),
        name,
        what,
    };
    for decl in decls {
        match decl {
            v11::ModuleDecl::Types(types) => {
                let types = types.defns().filter(|defn| !is_augmentation(*defn));
                all.extend(types.map(|defn| declare(type_name(defn), What::Type(defn))));
            }
            v11::ModuleDecl::Exception(defn) => {
                let name = defn.union_case().and_then(|case| case.ident());
                let name = name.unwrap_or_default().to_owned();
                all.push(declare(name, What::Exception));
            }
            v11::ModuleDecl::NestedModule(module) => {
                let mut place = place.clone();
                let names = module.long_id().into_iter();
                place.modules.extend(names.flat_map(|name| name.idents()));
                place.access = least(place.access, access(module.access()));
                declared_in(module.decls(), &place, all);
            }
            _ => {}
        }
    }
}

/// The access that `word`, or having no word for it, means.
fn access(word: Option<&str>) -> Access {
    match word {
        Some("internal") => Access::Internal,
        Some("private") => Access::Private,
        _ => Access::Public,
    }
}

/// The less accessible of two.
fn least(a: Access, b: Access) -> Access {
    match (a, b) {
        (Access::Private, _) | (_, Access::Private) => Access::Private,
        (Access::Internal, _) | (_, Access::Internal) => Access::Internal,
        _ => Access::Public,
    }
}

/// Whether `defn` is `type R with …`, which adds members to a type and declares none.
fn is_augmentation(defn: v11::TypeDefn<'_>) -> bool {
    matches!(defn.repr(), Some(v11::TypeDefnRepr::ObjectModel(model)) if model.is_augmentation())
}

/// A type's name, to say in a refusal.
fn type_name(defn: v11::TypeDefn<'_>) -> String {
    let names = defn.long_id().map(|name| name.idents().collect::<Vec<_>>());
    names.unwrap_or_default().join(".")
}

/// The section generated for the type that `context` is of, or what is wrong with the type: words
/// that follow its name.
fn section_of(context: &Context) -> Result<Namespace<V>, String> {
    let Chosen { defn, style, .. } = context.all[context.at];
    let place = &context.this().place;
    let namespace = place.namespace.as_ref();
    let namespace = namespace.map_err(|why| (*why).to_owned())?;
    if defn.typar_decls().is_some() {
        return Err("has type parameters".to_owned());
    }
    let name = context.path()?;
    let access = if place.modules.is_empty() {
        defn.access().map(|word| access(Some(word)))
    } else {
        access_in_module(place, defn)?
    };
    let no_variable = || {
        let first = name.segments().first().map(Ident::as_str);
        no_variable(first).map_err(|why| format!("has {why}"))
    };
    let body = match defn.repr() {
        Some(v11::TypeDefnRepr::Record(record)) => record_of(context, record)?,
        Some(v11::TypeDefnRepr::Union(union)) => {
            no_variable()?;
            union_of(context, union)?
        }
        Some(v11::TypeDefnRepr::Enum(cases)) => {
            no_variable()?;
            enum_of(context, cases)?
        }
        _ => return Err("is no record, union or enum".to_owned()),
    };
    let module = match (style, name.segments()) {
        (Style::Module, [name]) => module(name, access, body)?,
        (Style::Module, _) => {
            return Err(
                "is in a module, and F# has no way to add a function to that from another file. \
                 Choose \"extension\" for it instead"
                    .to_owned(),
            );
        }
        (Style::Extension, _) => extension(&name, access, body)?,
    };
    if let [first, _, ..] = namespace[..]
        && first.starts_with("``")
    {
        return Err(format!(
            "is in a namespace whose first name, {first}, loses its backticks in the plugin's file"
        ));
    }
    let entities = namespace.iter().map(|word| {
        let name = name_in_path(word).map_err(|why| format!("is in a namespace with {why}"))?;
        entity(name)
    });
    let entities = Vec1::from_vec(entities.collect::<Result<_, _>>()?);
    let namespace = NamespaceName::Named(EntityPath(entities.ok_or("has no namespace")?));
    let decls = refused(ModuleDecls::new(vec![ModuleDecl::NestedModule(module)]))?;
    refused(Namespace::new(namespace, ModuleBody::NonRec(decls)))
}

/// The access of what is generated for `defn`, which is in the modules of `place`. Nothing outside
/// a module can use what is private to it, or make a value of a type whose representation is.
fn access_in_module(place: &Place, defn: v11::TypeDefn<'_>) -> Result<Option<Access>, String> {
    let representation = match defn.repr() {
        Some(v11::TypeDefnRepr::Record(record)) => record.access(),
        Some(v11::TypeDefnRepr::Union(union)) => union.access(),
        _ => None,
    };
    let of_type = least(place.access, access(defn.access()));
    match (of_type, access(representation)) {
        (Access::Private, _) => {
            Err("is private to a module, so no other file can use it".to_owned())
        }
        (_, Access::Private) => Err(
            "has a representation that is private to a module, so no other file can make one"
                .to_owned(),
        ),
        (Access::Public, _) => Ok(None),
        (access, _) => Ok(Some(access)),
    }
}

/// `module R = let jsonParse (node : JsonNode) : R = body`
fn module(name: &Ident, access: Option<Access>, body: E) -> Result<NestedModule<V>, String> {
    let head = BindingHead::Function {
        access: None,
        name: ValueName::Ident(build::name(FUNCTION)),
        params: refused(Params::new(Vec1::new(parameter(), Vec::new())))?,
    };
    let body = Expr::Typed {
        expr: Box::new(body),
        ty: Type::Name(LongIdent::single(name.clone())),
    };
    let binding = refused(Binding::new(Vec::new(), false, head, body))?;
    let binding = binding.with_doc(Some(doc(PARSE)?));
    let binding = ModuleBindings::new(LetBindings::NonRec(Box::new(binding)));
    let decl = ModuleDecl::Let(refused(binding)?);
    let suffix = path("CompilationRepresentationFlags.ModuleSuffix");
    let about = format!(
        "Module containing JSON parsing methods for the {} type",
        name.as_str()
    );
    Ok(NestedModule {
        doc: Some(doc(&about)?),
        attributes: vec![
            attribute("RequireQualifiedAccess"),
            Attribute {
                name: path("CompilationRepresentation"),
                args: ConstructorArgs::Value(Expr::Name(suffix)),
            },
        ],
        access,
        name: entity(name.clone())?,
        body: ModuleBody::NonRec(refused(ModuleDecls::new(vec![decl]))?),
    })
}

/// `module RJsonParseExtension = type R with static member jsonParse (node : JsonNode) : R = body`
///
/// `name` is the path of the type from its namespace.
fn extension(name: &LongIdent, access: Option<Access>, body: E) -> Result<NestedModule<V>, String> {
    let words = name.segments().iter().map(Ident::as_str);
    let words = words.collect::<Vec<_>>();
    let module = format!("{}JsonParseExtension", words.concat());
    let params = vec![ParamGroup::Args(Vec1::new(parameter(), Vec::new()))];
    let member = Member::Static(MemberDefn {
        doc: Some(doc(PARSE)?),
        attributes: Vec::new(),
        name: build::name(FUNCTION),
        params: refused(MemberParams::new(params))?,
        return_type: Some(Type::Name(name.clone())),
        body,
    });
    let extension = TypeExtension::new(name.clone(), Vec::new(), Vec1::new(member, Vec::new()));
    let decl = ModuleDecl::Extension(refused(extension)?);
    let about = format!(
        "Module containing JSON parsing extension members for the {} type",
        words.join(".")
    );
    Ok(NestedModule {
        doc: Some(doc(&about)?),
        attributes: vec![attribute("AutoOpen")],
        access,
        name: entity(refused(Ident::new(&module))?)?,
        body: ModuleBody::NonRec(refused(ModuleDecls::new(vec![decl]))?),
    })
}

/// The documentation of each generated function.
const PARSE: &str = "Parse from a JSON node.";

/// `/// text`
fn doc(text: &str) -> Result<DocComment, String> {
    refused(DocText::new(text)).map(DocComment::Text)
}

/// `(node : System.Text.Json.Nodes.JsonNode)`
fn parameter() -> Pat<V> {
    Pat::Typed {
        pat: Box::new(Pat::Name(path("node"))),
        ty: Type::Name(path("System.Text.Json.Nodes.JsonNode")),
    }
}

/// `[<name>]`
fn attribute(name: &str) -> Attribute<V> {
    Attribute {
        name: path(name),
        args: ConstructorArgs::List(Args::Empty),
    }
}

fn entity(name: Ident) -> Result<EntityName, String> {
    EntityName::new(name).map_err(|name| format!("has a name F# refuses, {}", name.as_str()))
}

/// A constructor's refusal as a reason.
fn refused<T, E: std::fmt::Debug>(built: Result<T, E>) -> Result<T, String> {
    built.map_err(|why| format!("is refused: {why:?}"))
}

/// What a type's function is written in the light of.
struct Context<'a, 't> {
    /// Everything that the source declares, in order.
    declared: &'a [Declared<'t>],
    /// Every chosen type, in the order of their functions.
    all: &'a [Chosen<'t>],
    /// Which of them this is.
    at: usize,
}

/// The variables of a generated function, but for `arg_0` and so on. In one place or another
/// each is in scope of a name that the source gives.
const VARIABLES: &[&str] = &[
    "elt", "exc", "key", "kvp", "node", "result", "ty", "v", "value", "x",
];

/// Refuses a path that starts with a variable of the generated function.
fn no_variable(first: Option<&str>) -> Result<(), String> {
    let first = first.unwrap_or_default();
    let is_arg = first.strip_prefix("arg_").is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
    });
    if is_arg || VARIABLES.contains(&first) {
        return Err(format!(
            "the name {first}, which is a variable of the generated function"
        ));
    }
    Ok(())
}

impl<'t> Context<'_, 't> {
    /// The type.
    fn this(&self) -> &Declared<'t> {
        &self.declared[self.all[self.at].at]
    }

    /// The path of the type from its namespace.
    fn path(&self) -> Result<LongIdent, String> {
        let this = self.this();
        let modules = this.place.modules.iter().copied();
        let names = modules.chain([&this.name[..]]).map(name_in_path);
        let names = names.collect::<Result<_, _>>();
        let names = names.map_err(|why| format!("has {why}"))?;
        Ok(LongIdent(Vec1::from_vec(names).ok_or("has no name")?))
    }

    /// The path of a case of the type, `U.A`.
    fn case(&self, case: Ident) -> Result<E, String> {
        let mut names = self.path()?.0.into_vec();
        names.push(case);
        whole(Vec1::from_vec(names), "a case").map(|names| Expr::Name(LongIdent(names)))
    }

    /// Whether `other` is in the same namespace as the type.
    fn is_beside(&self, other: &Declared<'_>) -> bool {
        let namespace = |of: &Declared<'_>| {
            let words = of.place.namespace.as_deref().unwrap_or_default().iter();
            words
                .map(|word| unquoted(word).to_owned())
                .collect::<Vec<_>>()
        };
        namespace(self.this()) == namespace(other)
    }

    /// Finds the type that a field of this type calls `path`, if the source declares it: which it
    /// is of `declared`, and the path that generated code has for it.
    ///
    /// The source can leave out the names of the modules that this type is in, and generated code
    /// can't, as it is in none of them. As in F#, the innermost module that has the type wins.
    fn declared(&self, path: &LongIdent) -> Option<(usize, LongIdent)> {
        let place = &self.this().place;
        let namespace = place.namespace.as_deref().ok()?;
        let words = path.segments().iter().map(Ident::as_str);
        let words = words.collect::<Vec<_>>();
        let is_at = |outer: &[&str]| {
            let full = outer.iter().map(|word| unquoted(word));
            let full = full.chain(words.iter().copied()).collect::<Vec<_>>();
            let mut all = self.declared.iter();
            all.position(|declared| declared.is_plain() && declared.full() == full)
        };
        for depth in (0..=place.modules.len()).rev() {
            let modules = &place.modules[..depth];
            if let Some(at) = is_at(&[namespace, modules].concat()) {
                let modules = modules.iter().map(|word| name_in_path(word));
                let mut names = modules.collect::<Result<Vec<_>, _>>().ok()?;
                names.extend(path.segments().iter().cloned());
                return Some((at, LongIdent(Vec1::from_vec(names)?)));
            }
        }
        is_at(&[]).map(|at| (at, path.clone()))
    }

    /// The type `ty` of a field, which is to have a `jsonParse` before this type's if it needs
    /// one from this generator.
    fn json(&self, ty: v11::Type<'_>) -> Result<Json, String> {
        let mut json = json(ty)?;
        let Some(path) = json.value.named_mut() else {
            return Ok(json);
        };
        let declared = self.declared(path);
        if let Some((_, full)) = &declared {
            *path = full.clone();
        }
        no_variable(path.segments().first().map(Ident::as_str))?;
        let Some((at, _)) = declared else {
            return Ok(json);
        };
        let this = &self.all[self.at];
        let name = &self.declared[at].name;
        let chosen = self.all.iter().position(|chosen| {
            // One that has members may have a `jsonParse` among them.
            chosen.at == at && chosen.defn.members().next().is_none()
        });
        match chosen {
            Some(at) if at == self.at && this.style == Style::Module => Err(format!(
                "its type is {name} itself, and a jsonParse that is in a module can't call \
                 itself. Choose \"extension\" for {name} instead"
            )),
            Some(at) if at > self.at => Err(format!(
                "its type is {name}, whose jsonParse comes after this one"
            )),
            // F# finds an extension only where the namespace that has it is open.
            Some(at)
                if self.all[at].style == Style::Extension
                    && !self.is_beside(&self.declared[self.all[at].at]) =>
            {
                Err(format!(
                    "its type is {name}, whose jsonParse is an extension in another namespace, \
                     where this one can't see it"
                ))
            }
            _ => Ok(json),
        }
    }

    /// The type `ty`, as generated code has it.
    fn ty(&self, ty: v11::Type<'_>) -> Result<Type, String> {
        read::ty(ty, &|path| match self.declared(&path) {
            Some((_, path)) => path,
            None => path,
        })
    }
}

/// What a field or a case is called in JSON.
struct Property {
    name: E,
    /// Whether the plugin compares it by a pattern: if it is a string, with no parentheses.
    is_pattern: bool,
}

/// What a field or a case called `ident` with `attributes` is called in JSON.
fn property(ident: &str, attributes: &[v11::Attribute<'_>]) -> Result<Property, String> {
    let mut given = attributes.iter();
    let Some(given) = given.find(|given| is_serialization(given, "JsonPropertyName")) else {
        return Ok(Property {
            name: string(first_lowered(unquoted(ident))?),
            is_pattern: true,
        });
    };
    let of = |why| format!("its JsonPropertyName has {why}");
    let arg = given.arg().ok_or_else(|| of("no argument".to_owned()))?;
    let name = constant(arg).map_err(of)?;
    names_no_variable(&name).map_err(of)?;
    Ok(Property {
        name,
        is_pattern: matches!(arg, v11::Expr::Const(_) | v11::Expr::InterpString(_)),
    })
}

/// Refuses an attribute's argument that has the name of a variable of the generated function.
fn names_no_variable(e: &E) -> Result<(), String> {
    match e {
        Expr::Name(path) => no_variable(path.segments().first().map(Ident::as_str)),
        Expr::Infix { lhs, rhs, .. } => {
            names_no_variable(lhs).and_then(|()| names_no_variable(rhs))
        }
        _ => Ok(()),
    }
}

/// The argument of the last `JsonNumberHandling` in `attributes`, if there is one.
fn handling(attributes: &[v11::Attribute<'_>]) -> Result<Option<E>, String> {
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
    names_no_variable(&handling).map_err(of)?;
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
        let field = field_of(field).map_err(|why| format!("has a field {token}: {why}"))?;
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

fn field_of(field: v11::RecordFieldDecl<'_>) -> Result<Field<'_>, String> {
    let ident = whole(field.ident(), "a field")?;
    let attributes = attributes(field.attributes());
    let mut all = attributes.iter();
    Ok(Field {
        name: name_of_token(ident)?,
        ty: whole(field.ty(), "a field")?,
        property: property(ident, &attributes)?.name,
        handling: handling(&attributes)?,
        is_extension_data: all.any(|given| is_serialization(given, "JsonExtensionData")),
    })
}

/// The value of `field`, which has what `node` has that is no other of `fields`.
fn rest_of(context: &Context, fields: &[Field<'_>], field: &Field<'_>) -> Result<E, String> {
    let of = json::extension_data(field.ty)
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
    let property = property(ident, &attributes(case.attributes()))?;
    let made = context.case(name_of_token(ident)?)?;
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
        Expr::Const(name) if property.is_pattern => clause(Pat::Const(name), made),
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
        context.case(name_of_token(ident)?)?,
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
