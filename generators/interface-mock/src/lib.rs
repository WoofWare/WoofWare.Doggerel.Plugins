//! Generate mocks of F# interfaces.
//!
//! A mock is a record that implements an interface, with a function for each member. For example,
//! suppose that `Types.fs` contains
//!
//! ```fsharp
//! namespace N
//!
//! type IStore =
//!     abstract Get : key : string -> string option
//!     abstract Count : int
//! ```
//!
//! and that the project's manifest has this output:
//!
//! ```toml
//! [[output]]
//! file = "Mocks.fs"
//! generator = { package = "WoofWare.Doggerel.Plugins.InterfaceMock" }
//!
//! [output.inputs]
//! source = "Types.fs"
//!
//! [output.parameters.types]
//! IStore = "internal"
//! ```
//!
//! Then a test can have
//!
//! ```fsharp
//! let store : IStore = { StoreMock.Empty with Get = fun key -> Some key }
//! ```
//!
//! `StoreMock.Empty` has functions that raise a `NotImplementedException`, which says the name of the
//! member. If the interface has type parameters, `Empty` is a function: `StoreMock.Empty ()`.
//!
//! # The mock
//!
//! * It is called what the interface is, with `Mock` after it and without the `I` before it.
//! * It is `internal` or `public`, as the manifest says, unless the interface is less accessible. Then it is
//!   as accessible as the interface.
//! * Its fields have the names of the members. A property is a function from `unit`.
//! * An optional argument, `?x : int`, is an `int option`.
//! * An argument that is a tuple is taken apart, and made again for the field. So it can't be `null`.
//! * If the interface inherits `IDisposable` or `IAsyncDisposable`, the mock has a field `Dispose` or
//!   `DisposeAsync`. In `Empty`, that does nothing.
//!
//! # Names
//!
//! The mock writes the type of each member as the source does. Before that, it has the `open`s and the modules'
//! abbreviations that are before the interface in the source, except for `open type`. So a name nearly always means
//! what it does in the source.
//!
//! It can mean something else if the source's own namespace has a type of a name that something opened has too, or if it
//! comes from an `open type`. The mock doesn't implement the interface then, and F# says so.
//!
//! The name of the interface is written in full, as it would not be an error if the mock implemented another
//! interface with the same members. This can still happen, as this generator can't write `global`: if the interface is
//! `N.I`, something opened has another `I` in a namespace `N` of its own, and the members are the same. The mock can't
//! be used as the right interface then.
//!
//! # Limits
//!
//! This generator refuses an interface that
//!
//! * is in a module, or in no namespace;
//! * inherits any other interface than `IDisposable` and `IAsyncDisposable`, or one of those if the source has a type
//!   of that name;
//! * has a type parameter with a constraint or an attribute;
//! * has no members, or two with one name, or one called `Empty`;
//! * has a member that isn't abstract, or that is generic, static or a .NET event;
//! * has an optional argument that is `unit`, or an argument that is `unit` if the source has a type called that;
//! * uses a `byref`, `Span` or `ReadOnlySpan` in a member's type, as a record's field can't have one;
//! * uses a struct tuple, an anonymous record, `| null`, `#`, or a quotient or power of units of measure in a
//!   member's type, or a product of them with no `*`;
//! * is after an `open` of a path that starts with `global`;
//! * is in a file with a module, or a part of another namespace, that is called `System`, `Microsoft` or what the
//!   interface's own namespace starts with.
//!
//! It also refuses one whose mock would have the name of another type or a module in the source. It can't see the
//! project's other files, but F# refuses two types of one name.
//!
//! It can't see whether a property has a setter, or whether what looks like a property or a method is an indexer.
//! Nor does it know if a name that isn't `unit` is an abbreviation of it. If a method takes that and nothing else, or
//! if there is a setter or an indexer, the mock doesn't compile. Nor can it see doc comments, so it doesn't copy those of the
//! members.
//!
//! # Compared with WoofWare.Myriad
//!
//! This began as a port of the `GenerateMock` plugin of WoofWare.Myriad.Plugins, and gives the same mocks. It also gives
//! some where what the plugin gives doesn't compile, such as for a member that gives a function.
//! The manifest chooses the interfaces, and the generator ignores the attribute `[<GenerateMock>]`. Write
//! `"public"` for `[<GenerateMock false>]`.

mod interface;

use std::collections::BTreeSet;

use borzoi_generator_author::{Given, Stop};
use borzoi_print::doc::{DocComment, DocText};
use borzoi_print::names::{EntityName, EntityPath, Ident, LongIdent};
use borzoi_print::tree::{
    Access, Const, Expr, ImplFile, InstanceMember, InterfaceImpl, Member, MemberDefn, MemberParams,
    ModuleBody, ModuleDecl, ModuleDecls, NamedType, Namespace, NamespaceName, ParamGroup, Params,
    Pat, RecordField, Sections, SelfId, Type, TypeDefn, TypeMember, TypeRepr,
};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;
use doggerel_shared::build::{E, V, apply, call, call_with, name, path, string, unit, var};
use doggerel_shared::choose::{choose, implementation, kinds_of};
use doggerel_shared::fsharp::RAISE;
use doggerel_shared::read::{long_ident, name_in_path, unquoted};
use doggerel_shared::source::{Declared, INPUT, Opened, access, declared, least, modules};

use interface::{Group, Interface, Slot, interface};

borzoi_generator_author::export!();

/// The generator, as the function that a host calls (`docs/generator-protocol.md` of borzoi).
pub fn step(input: &[u8]) -> Vec<u8> {
    borzoi_generator_author::step(input, generate)
}

/// The type `unit`, by the name that F# shows for it.
const UNIT: &str = "Microsoft.FSharp.Core.unit";

const KINDS: &[(&str, Access)] = &[("internal", Access::Internal), ("public", Access::Public)];

fn generate(given: &Given) -> Result<ImplFile<V>, Stop> {
    let kinds = kinds_of(given.parameters(), "mocks", KINDS)?;
    let tree = given.syntax_tree(INPUT)?;
    let file = implementation(&tree)?;
    let declared = declared(file);
    let mut names = declared
        .iter()
        .map(Declared::full)
        .map(|full| full.join("."));
    let mut names = names.by_ref().collect::<BTreeSet<_>>();
    let chosen = choose(&kinds, &declared)?;
    let modules = modules(file);
    let modules = modules.iter().map(|module| unquoted(module.name));
    let modules = modules.collect::<BTreeSet<_>>();
    let sections = chosen.into_iter().map(|(at, defn, access)| {
        let this = &declared[at];
        has_plain_roots(file, &modules, this).map_err(|why| format!("{} {why}", this.name))?;
        let section = section_of(&declared, &modules, this, defn, access, &mut names);
        section.map_err(|why| Stop::from(format!("{} {why}", this.name)))
    });
    let sections = sections.collect::<Result<_, _>>()?;
    let sections = Vec1::from_vec(sections).expect("`kinds_of` gives a type, or an error");
    let sections = Sections::new(sections).map_err(|why| format!("the file: {why:?}"))?;
    Ok(ImplFile::Namespaces(sections))
}

/// Refuses `this` if the source has a module or a namespace that F# could take for the first word of a full name that
/// the mock has. F# looks for that in everything that is open before it looks at the top. `modules` are the
/// names of the modules in `file`.
fn has_plain_roots(
    file: v11::ImplFile<'_>,
    modules: &BTreeSet<&str>,
    this: &Declared<'_>,
) -> Result<(), String> {
    let own = this.place.namespace.as_deref().unwrap_or_default();
    let own = own.iter().map(|word| unquoted(word)).collect::<Vec<_>>();
    let sections = file.modules().map(|section| {
        let words = section.long_id().into_iter().flat_map(|name| name.idents());
        words.map(unquoted).collect::<Vec<_>>()
    });
    let inner = sections.filter(|words| *words != own);
    let inner = inner.flat_map(|words| words.into_iter().skip(1));
    let inner = inner.collect::<BTreeSet<_>>();
    let roots = ["System", "Microsoft"].iter().chain(own.first());
    let mut taken = roots.filter(|root| modules.contains(*root) || inner.contains(*root));
    match taken.next() {
        None => Ok(()),
        Some(root) => Err(format!(
            "is in a file with a module or a namespace called {root}. The mock uses another of that name, and F# \
             could take one for the other"
        )),
    }
}

/// The section for the mock of `this`, or what is wrong with the interface: words that follow its name.
/// `names` are the full names of the types that there are, to which this adds the mock's, and `modules` are the
/// names of the modules.
fn section_of(
    declared: &[Declared<'_>],
    modules: &BTreeSet<&str>,
    this: &Declared<'_>,
    defn: v11::TypeDefn<'_>,
    chosen: Access,
    names: &mut BTreeSet<String>,
) -> Result<Namespace<V>, String> {
    let namespace = this.place.namespace.as_ref();
    let namespace = namespace.map_err(|why| (*why).to_owned())?;
    if !this.place.modules.is_empty() {
        return Err("is in a module, which this generator doesn't support".to_owned());
    }
    let interface = interface(defn, declared)?;
    let mock = mock_name(unquoted(&this.name));
    let mut full = this.full();
    full.pop();
    full.push(&mock);
    let full = full.join(".");
    if !names.insert(full.clone()) {
        return Err(format!(
            "would have a mock called {full}, and there is another type of that name"
        ));
    }
    if modules.contains(&mock[..]) {
        return Err(format!(
            "would have a mock called {mock}, and there is a module of that name"
        ));
    }
    let access = match least(chosen, access(defn.access())) {
        Access::Public => None,
        access => Some(access),
    };
    let mock = Ident::new(&mock).map_err(|why| format!("has a mock called {mock}: {why:?}"))?;
    let names = namespace.iter().map(|word| name_in_path(word));
    let names = names.collect::<Result<Vec<_>, _>>()?;
    // Something that is opened could have an interface of the same name, so this writes the full name.
    let full = names.iter().cloned().chain([name_in_path(&this.name)?]);
    let full = Vec1::from_vec(full.collect()).expect("the last is its own name");
    let mock = mock_of(&interface, LongIdent(full), mock, access)?;
    let opens = this.place.opens.iter().map(|opened| match opened {
        Opened::Open(path) => long_ident(*path).map(ModuleDecl::Open),
        Opened::ModuleAbbrev(name, target) => Ok(ModuleDecl::ModuleAbbrev {
            name: name_in_path(name)?,
            target: long_ident(*target)?,
        }),
    });
    let opens = opens.map(|open| {
        open.map_err(|why| format!("comes after an `open` or a module's abbreviation with {why}"))
    });
    let mut decls = opens.collect::<Result<Vec<_>, _>>()?;
    decls.push(ModuleDecl::Types(Vec1::new(mock, Vec::new())));
    let entities = names.into_iter().map(entity);
    let entities = Vec1::from_vec(entities.collect::<Result<_, String>>()?);
    let namespace = NamespaceName::Named(EntityPath(entities.ok_or("has no namespace")?));
    let decls = refused(ModuleDecls::new(decls))?;
    refused(Namespace::new(namespace, ModuleBody::NonRec(decls)))
}

/// `IStore` is mocked by `StoreMock`.
fn mock_name(name: &str) -> String {
    let short = name.strip_prefix('I');
    let short = short.filter(|short| short.starts_with(char::is_uppercase));
    format!("{}Mock", short.unwrap_or(name))
}

/// The type that is the mock of `interface`, which is called `of`.
fn mock_of(
    interface: &Interface,
    of: LongIdent,
    mock: Ident,
    access: Option<Access>,
) -> Result<TypeDefn<V>, String> {
    let typars = interface
        .typars
        .iter()
        .cloned()
        .map(Type::Var)
        .collect::<Vec<_>>();
    let this = match Vec1::from_vec(typars.clone()) {
        None => Type::Name(LongIdent::single(mock.clone())),
        Some(args) => Type::App {
            head: LongIdent::single(mock.clone()),
            args,
        },
    };
    let (properties, methods): (Vec<_>, Vec<_>) = interface
        .slots
        .iter()
        .partition(|slot| slot.groups.is_empty());

    let mut fields = Vec::new();
    let mut values = Vec::new();
    let mut disposers = Vec::new();
    for (inherited, disposer) in [
        (&interface.disposable, &DISPOSE),
        (&interface.async_disposable, &DISPOSE_ASYNC),
    ] {
        if let Some(inherited) = inherited {
            fields.push(field(
                name(disposer.name),
                disposer.ty(),
                Some(disposer.doc),
            )?);
            values.push((
                path(disposer.name),
                Expr::Lambda {
                    params: refused(Params::new(Vec1::new(Pat::Const(Const::Unit), Vec::new())))?,
                    body: Box::new((disposer.nothing)()),
                },
            ));
            disposers.push(disposer.implementation(inherited.clone())?);
        }
    }
    for slot in properties.iter().chain(&methods) {
        fields.push(field(slot.name.clone(), type_of(slot), None)?);
        let message = format!("Unimplemented mock function: {}", slot.name.as_str());
        let error = apply(var("System.NotImplementedException"), string(message));
        let raise = Expr::Lambda {
            params: refused(Params::new(Vec1::new(Pat::Wildcard, Vec::new())))?,
            body: Box::new(apply(var(RAISE), error)),
        };
        values.push((LongIdent::single(slot.name.clone()), raise));
    }

    let empty = MemberDefn {
        doc: Some(doc(
            "An implementation where every non-disposal method throws.",
        )?),
        attributes: Vec::new(),
        name: name("Empty"),
        params: if typars.is_empty() {
            MemberParams::none()
        } else {
            refused(MemberParams::new(vec![ParamGroup::Unit]))?
        },
        return_type: Some(this),
        body: Expr::Record {
            copy: None,
            fields: Vec1::from_vec(values).ok_or("has no members")?,
        },
    };
    let implementations = methods
        .iter()
        .chain(&properties)
        .map(|slot| implementation_of(slot));
    let implementation = InterfaceImpl {
        interface: NamedType {
            name: of,
            args: typars,
        },
        members: implementations.collect::<Result<_, _>>()?,
    };
    let mut members = vec![
        TypeMember::Member(Member::Static(empty)),
        TypeMember::Interface(implementation),
    ];
    members.extend(disposers.into_iter().map(TypeMember::Interface));
    let repr = TypeRepr::Record {
        fields: Vec1::from_vec(fields).ok_or("has no members")?,
        members,
    };
    let mock = TypeDefn::new(
        Vec::new(),
        access,
        entity(mock)?,
        interface.typars.clone(),
        repr,
    );
    Ok(refused(mock)?.with_doc(Some(doc("Mock record type for an interface")?)))
}

fn field(name: Ident, ty: Type, about: Option<&str>) -> Result<RecordField<V>, String> {
    Ok(RecordField {
        doc: about.map(doc).transpose()?,
        attributes: Vec::new(),
        is_mutable: false,
        name,
        ty,
    })
}

/// The type of the field for `slot`.
fn type_of(slot: &Slot) -> Type {
    let from = |arg, ret| Type::Fun {
        arg: Box::new(arg),
        ret: Box::new(ret),
    };
    if slot.groups.is_empty() {
        return from(Type::Name(path(UNIT)), slot.result.clone());
    }
    let groups = slot.groups.iter().rev().map(|group| {
        let types = group.args.as_slice().iter().map(|arg| arg.ty.clone());
        let types = types.collect::<Vec<_>>();
        match Vec2::from_vec(types.clone()) {
            Some(types) => Type::Tuple(types),
            None => types.into_iter().next().expect("a group has an argument"),
        }
    });
    groups.fold(slot.result.clone(), |ret, arg| from(arg, ret))
}

/// `member this.M (arg_0_0 : int, arg_0_1 : int) (arg_1_0 : int) : T = this.M (arg_0_0, arg_0_1) arg_1_0`
///
/// F# compares the types here with those of the interface, and they have to be the same. Without them, it would
/// convert an argument or a result if a name in the field's type meant something else.
fn implementation_of(slot: &Slot) -> Result<InstanceMember<V>, String> {
    let function = Vec1::new(name("this"), vec![slot.name.clone()]);
    let mut body = Expr::Name(LongIdent(function));
    let mut params = Vec::new();
    for (i, group) in slot.groups.iter().enumerate() {
        let (pats, values) = params_of(i, group);
        body = match Vec2::from_vec(values.clone()) {
            Some(values) => call_with(body, values),
            None => apply(body, values.into_iter().next().ok_or("has no arguments")?),
        };
        params.push(pats);
    }
    if slot.groups.is_empty() {
        body = call(body);
    }
    let params = refused(MemberParams::new(params))?;
    member(slot.name.clone(), params, Some(slot.result.clone()), body)
}

/// The parameters for the `i`th curried argument, which is `group`, and what is passed on for each.
fn params_of(i: usize, group: &Group) -> (ParamGroup<V>, Vec<E>) {
    let args = group.args.as_slice().iter().enumerate();
    let args = args.map(|(j, arg)| {
        let arg_name = format!("arg_{i}_{j}");
        if arg.is_unit {
            (Pat::Const(Const::Unit), unit())
        } else {
            let pat = Box::new(Pat::Name(path(&arg_name)));
            let ty = arg.ty.clone();
            (Pat::Typed { pat, ty }, var(&arg_name))
        }
    });
    let (pats, values): (Vec<_>, Vec<_>) = args.unzip();
    if let [Pat::Const(_)] = pats[..] {
        return (ParamGroup::Unit, values);
    }
    let pats = match Vec2::from_vec(pats.clone()) {
        Some(tuple) if group.is_tuple => vec![Pat::Tuple(tuple)],
        _ => pats,
    };
    let pats = Vec1::from_vec(pats).expect("a group has an argument");
    (ParamGroup::Args(pats), values)
}

fn member(
    name: Ident,
    params: MemberParams<V>,
    return_type: Option<Type>,
    body: E,
) -> Result<InstanceMember<V>, String> {
    Ok(InstanceMember {
        self_id: SelfId::Name(doggerel_shared::build::name("this")),
        member: MemberDefn {
            doc: None,
            attributes: Vec::new(),
            name,
            params,
            return_type,
            body,
        },
    })
}

/// An interface for disposing of something, which has one method.
struct Disposer {
    name: &'static str,
    result: &'static str,
    doc: &'static str,
    /// What the method gives in a mock where it does nothing.
    nothing: fn() -> E,
}

const DISPOSE: Disposer = Disposer {
    name: "Dispose",
    result: UNIT,
    doc: "Implementation of IDisposable.Dispose",
    nothing: unit,
};

const DISPOSE_ASYNC: Disposer = Disposer {
    name: "DisposeAsync",
    result: "System.Threading.Tasks.ValueTask",
    doc: "Implementation of IAsyncDisposable.DisposeAsync",
    nothing: || call(var("System.Threading.Tasks.ValueTask")),
};

impl Disposer {
    fn ty(&self) -> Type {
        Type::Fun {
            arg: Box::new(Type::Name(path(UNIT))),
            ret: Box::new(Type::Name(path(self.result))),
        }
    }

    /// The implementation of the interface, by the name `interface` that the source has for it. So if that means
    /// another interface in the source, it does here too, and F# says if that has no such method.
    fn implementation(&self, interface: LongIdent) -> Result<InterfaceImpl<V>, String> {
        let params = refused(MemberParams::new(vec![ParamGroup::Unit]))?;
        let body = call(var(&format!("this.{}", self.name)));
        let result = Some(Type::Name(path(self.result)));
        Ok(InterfaceImpl {
            interface: NamedType {
                name: interface,
                args: Vec::new(),
            },
            members: vec![member(name(self.name), params, result, body)?],
        })
    }
}

fn doc(text: &str) -> Result<DocComment, String> {
    refused(DocText::new(text)).map(DocComment::Text)
}

fn entity(name: Ident) -> Result<EntityName, String> {
    EntityName::new(name).map_err(|name| format!("has a name F# refuses, {}", name.as_str()))
}

/// A constructor's refusal as a reason.
fn refused<T, R: std::fmt::Debug>(built: Result<T, R>) -> Result<T, String> {
    built.map_err(|why| format!("is refused: {why:?}"))
}
