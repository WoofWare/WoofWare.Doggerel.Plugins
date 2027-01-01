//! Reads an interface from the source.

use std::collections::BTreeSet;

use borzoi_print::names::{Ident, LongIdent, TyparName};
use borzoi_print::tree::{ArrayRank, Type};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_syntax_wire::v11;
use doggerel_shared::fsharp::OPTION;
use doggerel_shared::read::{
    attributes, is_attribute, long_ident, name_of_token, unquoted, whole, words,
};
use doggerel_shared::source::Declared;

/// An interface that a mock can implement.
pub struct Interface {
    pub typars: Vec<TyparName>,
    /// What it calls `IDisposable`, if it inherits that.
    pub disposable: Option<LongIdent>,
    /// What it calls `IAsyncDisposable`, if it inherits that.
    pub async_disposable: Option<LongIdent>,
    /// In the order of the source.
    pub slots: Vec<Slot>,
}

/// An abstract member.
pub struct Slot {
    pub name: Ident,
    /// What it takes, a group for each of its curried arguments. A property has none.
    pub groups: Vec<Group>,
    pub result: Type,
}

/// One of the curried arguments of a method: `int * string`, `(int * string)` or `int`.
pub struct Group {
    pub args: Vec1<Arg>,
    /// Whether it is one argument that is a tuple, which has parentheses, and not several arguments.
    pub is_tuple: bool,
}

pub struct Arg {
    pub ty: Type,
    /// Whether it is `unit`.
    pub is_unit: bool,
}

/// The interface `defn`, or what is wrong with it: words that follow its name. `declared` is what the source
/// declares.
pub fn interface(defn: v11::TypeDefn<'_>, declared: &[Declared<'_>]) -> Result<Interface, String> {
    let Some(v11::TypeDefnRepr::ObjectModel(repr)) = defn.repr() else {
        return Err("isn't an interface".to_owned());
    };
    let of_type = attributes(defn.attributes());
    let is_class = ["AbstractClass", "Class", "Struct"];
    let is_class = is_class.iter().any(|name| {
        let mut given = of_type.iter();
        given.any(|given| is_attribute(given, name))
    });
    if is_class || repr.is_class() || repr.is_struct() || defn.implicit_ctor().is_some() {
        return Err("isn't an interface".to_owned());
    }
    let mut interface = Interface {
        typars: typars(defn)?,
        disposable: None,
        async_disposable: None,
        slots: Vec::new(),
    };
    for member in repr.members().chain(defn.members()) {
        match member {
            v11::MemberDefn::AbstractSlot(slot) => {
                let sig = whole(slot.val_sig(), "a member")?;
                let token = sig.ident().unwrap_or("with an operator's name");
                let slot = slot_of(slot, sig, &interface.typars);
                let slot = slot.map_err(|why| format!("has a member {token}: {why}"))?;
                let mut args = slot.groups.iter().flat_map(|group| group.args.as_slice());
                let is_declared = |arg: &Arg| match &arg.ty {
                    Type::Name(path) => declared.iter().any(|other| {
                        path.segments().last().map(Ident::as_str) == Some(unquoted(&other.name))
                    }),
                    _ => false,
                };
                if args.any(|arg| arg.is_unit && is_declared(arg)) {
                    return Err(format!(
                        "has a member {token}: it takes `unit`, and the source has a type called that"
                    ));
                }
                drop(args);
                interface.slots.push(slot);
            }
            v11::MemberDefn::Inherit(inherit) => {
                let base = whole(inherit.base_type(), "an interface")?;
                let name = name_of(base).unwrap_or_default();
                let last = name.strip_prefix("System.").unwrap_or(&name);
                let inherited = match last {
                    "IDisposable" => &mut interface.disposable,
                    "IAsyncDisposable" => &mut interface.async_disposable,
                    _ => return Err(INHERITS.to_owned()),
                };
                // The mock has to implement .NET's. F# says so if that isn't what it inherits, unless what it
                // inherits has no members.
                let mut declared = declared.iter();
                if declared.any(|other| unquoted(&other.name) == last) {
                    return Err(format!(
                        "inherits {name}, and the source has a type of that name that isn't .NET's"
                    ));
                }
                if let Type::Name(name) = ty(base)? {
                    *inherited = Some(name);
                }
            }
            _ => return Err("has a member that isn't abstract".to_owned()),
        }
    }
    has_each_name_once(&interface)?;
    Ok(interface)
}

const INHERITS: &str = "inherits another interface. This generator only supports `IDisposable` and \
                        `IAsyncDisposable`, as it can't see what is in any other";

/// The mock has a field for each member, and `Empty`.
fn has_each_name_once(interface: &Interface) -> Result<(), String> {
    let mut names = BTreeSet::from(["Empty"]);
    if interface.disposable.is_some() {
        names.insert("Dispose");
    }
    if interface.async_disposable.is_some() {
        names.insert("DisposeAsync");
    }
    for slot in &interface.slots {
        let name = slot.name.as_str();
        if !names.insert(name) {
            return Err(match name {
                "Empty" => {
                    "has a member called Empty, which is what the mock calls its empty value"
                        .to_owned()
                }
                _ => {
                    format!("has several members called {name}, and a mock has one field for each")
                }
            });
        }
    }
    match names.len() {
        1 => Err("has no members".to_owned()),
        _ => Ok(()),
    }
}

fn typars(defn: v11::TypeDefn<'_>) -> Result<Vec<TyparName>, String> {
    let Some(decls) = defn.typar_decls() else {
        return Ok(Vec::new());
    };
    if decls.constraint_clause().is_some() || defn.constraints().next().is_some() {
        return Err(CONSTRAINED.to_owned());
    }
    let typars = decls.typars().map(|typar| {
        if typar.attributes().next().is_some()
            || typar.intersection_constraints().next().is_some()
            || typar.is_head_type()
        {
            return Err(CONSTRAINED.to_owned());
        }
        typar_name(typar.ident())
    });
    typars.collect()
}

const CONSTRAINED: &str = "has a type parameter with a constraint or an attribute, which this generator \
                           can't write";

fn typar_name(ident: Option<&str>) -> Result<TyparName, String> {
    let ident = whole(ident, "a type parameter")?;
    TyparName::new(ident).map_err(|_| format!("has a type parameter called '{ident}"))
}

fn slot_of(
    slot: v11::AbstractSlot<'_>,
    sig: v11::ValSig<'_>,
    typars: &[TyparName],
) -> Result<Slot, String> {
    if slot.is_static() {
        return Err("it is static, and a record has no static fields".to_owned());
    }
    let of_slot = attributes(slot.attributes());
    if of_slot.iter().any(|given| is_attribute(given, "CLIEvent")) {
        return Err("it is a .NET event, and a record's field can't be".to_owned());
    }
    let generic = || "it is generic, and a record's field can't be".to_owned();
    if sig.typar_decls().is_some() || sig.constraints().next().is_some() {
        return Err(generic());
    }
    let name = name_of_token(sig.ident().ok_or("its name is an operator's")?)?;
    let mut groups = Vec::new();
    let mut rest = whole(sig.ty(), "a member")?;
    while let v11::Type::Fun(fun) = rest {
        groups.push(group_of(whole(fun.arg(), "a member")?)?);
        rest = whole(fun.ret(), "a member")?;
    }
    let slot = Slot {
        name,
        groups,
        result: ty(rest)?,
    };
    let args = slot.groups.iter().flat_map(|group| group.args.as_slice());
    let has_only_typars = args.map(|arg| &arg.ty).all(|ty| has_only(ty, typars));
    if !has_only_typars || !has_only(&slot.result, typars) {
        return Err(generic());
    }
    Ok(slot)
}

/// Whether each type parameter in `ty` is one of `typars`.
fn has_only(ty: &Type, typars: &[TyparName]) -> bool {
    let all = |types: &[Type]| types.iter().all(|ty| has_only(ty, typars));
    match ty {
        Type::Var(name) => typars.contains(name),
        Type::Name(_) | Type::Anon => true,
        Type::App { args, .. } => all(args.as_slice()),
        Type::Fun { arg, ret } => has_only(arg, typars) && has_only(ret, typars),
        Type::Tuple(types) => all(types.as_slice()),
        Type::Array { elem, .. } => has_only(elem, typars),
    }
}

fn group_of(arg: v11::Type<'_>) -> Result<Group, String> {
    let (tuple, is_tuple) = match arg {
        v11::Type::Paren(paren) => (whole(paren.inner(), "an argument")?, true),
        arg => (arg, false),
    };
    let v11::Type::Tuple(tuple) = tuple else {
        return one_arg(arg);
    };
    if tuple.is_struct() {
        return one_arg(arg);
    }
    let args = elements(tuple)?.into_iter().map(arg_of);
    let args = Vec1::from_vec(args.collect::<Result<_, _>>()?);
    Ok(Group {
        args: whole(args, "a tuple")?,
        is_tuple,
    })
}

fn one_arg(arg: v11::Type<'_>) -> Result<Group, String> {
    Ok(Group {
        args: Vec1::new(arg_of(arg)?, Vec::new()),
        is_tuple: false,
    })
}

/// What F# calls `unit`. Nothing says so if the source has another name for it.
const UNITS: &[&str] = &[
    "unit",
    "Unit",
    "Core.unit",
    "Core.Unit",
    "FSharp.Core.unit",
    "FSharp.Core.Unit",
    "Microsoft.FSharp.Core.unit",
    "Microsoft.FSharp.Core.Unit",
];

/// The argument `arg`, which may have a name, attributes and a `?`.
fn arg_of(arg: v11::Type<'_>) -> Result<Arg, String> {
    let (of, is_optional) = match arg {
        v11::Type::SignatureParameter(arg) => {
            (whole(arg.value_type(), "an argument")?, arg.is_optional())
        }
        arg => (arg, false),
    };
    let is_unit = name_of(of).is_some_and(|name| UNITS.contains(&name.as_str()));
    if is_unit && is_optional {
        return Err("it has an optional argument that is `unit`".to_owned());
    }
    let mut ty = ty(of)?;
    if is_optional {
        ty = Type::App {
            head: doggerel_shared::build::path(OPTION),
            args: Vec1::new(ty, Vec::new()),
        };
    }
    Ok(Arg { ty, is_unit })
}

fn elements(tuple: v11::TupleType<'_>) -> Result<Vec<v11::Type<'_>>, String> {
    let elements = tuple
        .segments()
        .into_iter()
        .filter_map(|segment| match segment {
            v11::TupleSegment::Type(ty) => Some(Ok(ty)),
            v11::TupleSegment::Star(_) => None,
            v11::TupleSegment::Slash(_) => Some(Err(
                "its type has a quotient of units of measure, which this generator can't write"
                    .to_owned(),
            )),
        });
    elements.collect()
}

/// The path that `ty` is, without backticks or parentheses.
fn name_of(ty: v11::Type<'_>) -> Option<String> {
    match ty {
        v11::Type::Paren(paren) => name_of(paren.inner()?),
        v11::Type::LongIdent(name) => Some(words(name.long_ident()?).join(".")),
        _ => None,
    }
}

/// The generic types whose values .NET only lets live on the stack.
const STACK_ONLY: &[&str] = &["byref", "inref", "outref", "Span", "ReadOnlySpan"];

/// The types that F# has with a unit of measure.
const NUMBERS: &[&str] = &[
    "byte",
    "decimal",
    "double",
    "float",
    "float32",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "nativeint",
    "sbyte",
    "single",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "unativeint",
];

/// Whether `unit`, a unit of measure, has a product with no `*`: `kg m`. The tree has that as it does `int list`, and so
/// it would be written `m<kg>`.
fn has_application(unit: &Type) -> bool {
    match unit {
        Type::App { .. } => true,
        Type::Tuple(units) => units.as_slice().iter().any(has_application),
        _ => false,
    }
}

/// The type `ty`, as it is written.
fn ty(of: v11::Type<'_>) -> Result<Type, String> {
    let inner = |of| ty(whole(of, "a type")?);
    let other = |what: &str| {
        Err(format!(
            "its type has {what}, which this generator can't write"
        ))
    };
    match of {
        v11::Type::LongIdent(name) => {
            Ok(Type::Name(long_ident(whole(name.long_ident(), "a type")?)?))
        }
        v11::Type::App(app) => {
            let Type::Name(head) = inner(app.type_name())? else {
                return other("type arguments for something that isn't a name");
            };
            if let Some(last) = head.segments().last()
                && STACK_ONLY.contains(&last.as_str())
            {
                return Err(format!(
                    "its type has `{}`, which a record's field can't have",
                    last.as_str()
                ));
            }
            let args = app.type_args().into_iter().map(ty);
            let args = args.collect::<Result<Vec<_>, _>>()?;
            let is_number = head.segments().last();
            let is_number = is_number.is_some_and(|last| NUMBERS.contains(&last.as_str()));
            if is_number && args.iter().any(has_application) {
                return other("a product of units of measure with no `*`");
            }
            let args = Vec1::from_vec(args);
            Ok(Type::App {
                head,
                args: whole(args, "a generic type")?,
            })
        }
        v11::Type::Array(array) => {
            let rank = u8::try_from(array.rank()).ok().and_then(ArrayRank::new);
            Ok(Type::Array {
                rank: whole(rank, "an array")?,
                elem: Box::new(inner(array.element_type())?),
            })
        }
        v11::Type::Var(var) if !var.is_head_type() => Ok(Type::Var(typar_name(var.ident())?)),
        v11::Type::Paren(paren) => inner(paren.inner()),
        v11::Type::Fun(fun) => Ok(Type::Fun {
            arg: Box::new(inner(fun.arg())?),
            ret: Box::new(inner(fun.ret())?),
        }),
        v11::Type::Tuple(tuple) if tuple.is_struct() => other("a struct tuple"),
        v11::Type::Tuple(tuple) => {
            let all = elements(tuple)?.into_iter().map(ty);
            let all = Vec2::from_vec(all.collect::<Result<_, _>>()?);
            whole(all, "a tuple").map(Type::Tuple)
        }
        v11::Type::SignatureParameter(arg) => inner(arg.value_type()),
        v11::Type::AnonRecd(_) => other("an anonymous record"),
        v11::Type::WithNull(_) => other("`| null`"),
        v11::Type::Hash(_) => other("a `#`"),
        _ => other("something other than names, tuples, functions and arrays"),
    }
}
