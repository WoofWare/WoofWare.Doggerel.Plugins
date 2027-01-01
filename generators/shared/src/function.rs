//! A function for each type that the manifest names, in a module with the type's name or in an
//! extension of the type.

use std::collections::BTreeMap;

use borzoi_generator_author::{Given, Stop, Table, Value};
use borzoi_print::doc::{DocComment, DocText};
use borzoi_print::names::{EntityName, EntityPath, Ident, LongIdent, ValueName};
use borzoi_print::tree::{
    Access, Args, Attribute, Binding, BindingHead, Const, ConstructorArgs, Expr, ImplFile,
    LetBindings, Member, MemberDefn, MemberParams, ModuleBindings, ModuleBody, ModuleDecl,
    ModuleDecls, Namespace, NamespaceName, NestedModule, ParamGroup, Params, Pat, Sections, Type,
    TypeExtension,
};
use borzoi_print::vec::Vec1;
use borzoi_syntax_wire::v11;

use crate::build::{self, E, V, path, string};
use crate::json::{Json, full_name, json};
use crate::read::{self, constant, first_lowered, is_attribute, name_in_path, unquoted, whole};
use crate::source::{Declared, INPUT, Module, Place, What, access, declared, find, least, modules};

/// What the functions that a generator gives have in common.
pub struct Function {
    /// The name of each, such as `jsonParse`.
    pub name: &'static str,
    /// The doc comment of each.
    pub doc: &'static str,
    /// What they are for, as the doc comments of their modules say it: `JSON parsing`.
    pub about: &'static str,
    /// What several of them are called in a refusal: `parsers`.
    pub plural: &'static str,
    /// How the name of an extension's module ends.
    pub extension: &'static str,
    /// The parameter and the type of the result, for the type that has this path.
    pub signature: fn(&LongIdent) -> (Pat<V>, Type),
    /// The variables that each has in scope of a name that the source gives, in one place or
    /// another, but for those that are numbered.
    pub variables: &'static [&'static str],
    /// What the name of a variable that is numbered starts with.
    pub numbered: &'static str,
}

/// The kinds of type that can have a function.
#[derive(Clone, Copy)]
pub enum Shape<'t> {
    Record(v11::RecordRepr<'t>),
    Union(v11::UnionRepr<'t>),
    Enum(v11::EnumRepr<'t>),
}

/// The file that has `function` for each type that the parameters name. `body` gives the body of
/// it for one, or what is wrong with the type: words that follow its name.
pub fn generate(
    given: &Given,
    function: &Function,
    body: impl Fn(&Context, Shape<'_>) -> Result<E, String>,
) -> Result<ImplFile<V>, Stop> {
    let styles = styles(given.parameters(), function)?;
    let file = given.syntax_tree(INPUT)?;
    let v11::ParsedInput::ImplFile(file) = file.root() else {
        return Err(format!("the input {INPUT:?} is a signature file").into());
    };
    let declared = declared(file);
    let modules = modules(file);
    let chosen = chosen(&declared, &styles)?;
    let sections = (0..chosen.len()).map(|at| {
        let context = Context {
            function,
            declared: &declared,
            all: &chosen,
            at,
            modules: &modules,
        };
        let name = &context.this().name;
        section_of(&context, &body).map_err(|why| Stop::from(format!("{name} {why}")))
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
pub enum Style {
    /// In a module with the type's name.
    Module,
    /// In an extension of the type, as a static member.
    Extension,
}

/// The parameters: the types to generate functions for, by their names without backticks.
fn styles<'p>(
    parameters: &'p Table,
    function: &Function,
) -> Result<BTreeMap<&'p str, Style>, String> {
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
            return Err(format!(
                "the parameter `types` is missing. It says which types to generate {} for, such \
                 as {{ Person = \"module\" }}",
                function.plural
            ));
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
pub struct Chosen<'t> {
    /// Which of what the source declares it is.
    at: usize,
    defn: v11::TypeDefn<'t>,
    style: Style,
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

/// The section generated for the type that `context` is of, or what is wrong with the type: words
/// that follow its name.
fn section_of(
    context: &Context,
    body: &impl Fn(&Context, Shape<'_>) -> Result<E, String>,
) -> Result<Namespace<V>, String> {
    let Chosen { defn, style, .. } = context.all[context.at];
    let place = &context.this().place;
    let namespace = place.namespace.as_ref();
    let namespace = namespace.map_err(|why| (*why).to_owned())?;
    if defn.typar_decls().is_some() {
        return Err("has type parameters".to_owned());
    }
    let name = context.path()?;
    context.is_the_only(&name)?;
    let access = if place.modules.is_empty() {
        defn.access().map(|word| access(Some(word)))
    } else {
        access_in_module(place, defn)?
    };
    let shape = match defn.repr() {
        Some(v11::TypeDefnRepr::Record(record)) => Shape::Record(record),
        Some(v11::TypeDefnRepr::Union(union)) => Shape::Union(union),
        Some(v11::TypeDefnRepr::Enum(cases)) => Shape::Enum(cases),
        _ => return Err("is no record, union or enum".to_owned()),
    };
    let body = body(context, shape)?;
    let function = context.function;
    let module = match (style, name.segments()) {
        (Style::Module, [name]) => module(function, name, access, body)?,
        (Style::Module, _) => {
            return Err(
                "is in a module, and F# has no way to add a function to that from another file. \
                 Choose \"extension\" for it instead"
                    .to_owned(),
            );
        }
        (Style::Extension, _) => extension(function, &name, access, body)?,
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
fn module(
    function: &Function,
    name: &Ident,
    access: Option<Access>,
    body: E,
) -> Result<NestedModule<V>, String> {
    let (parameter, result) = (function.signature)(&LongIdent::single(name.clone()));
    let head = BindingHead::Function {
        access: None,
        name: ValueName::Ident(build::name(function.name)),
        params: refused(Params::new(Vec1::new(parameter, Vec::new())))?,
    };
    let body = Expr::Typed {
        expr: Box::new(body),
        ty: result,
    };
    let binding = refused(Binding::new(Vec::new(), false, head, body))?;
    let binding = binding.with_doc(Some(doc(function.doc)?));
    let binding = ModuleBindings::new(LetBindings::NonRec(Box::new(binding)));
    let decl = ModuleDecl::Let(refused(binding)?);
    let suffix = path("CompilationRepresentationFlags.ModuleSuffix");
    let about = format!(
        "Module containing {} methods for the {} type",
        function.about,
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
fn extension(
    function: &Function,
    name: &LongIdent,
    access: Option<Access>,
    body: E,
) -> Result<NestedModule<V>, String> {
    let (parameter, result) = (function.signature)(name);
    let words = name.segments().iter().map(Ident::as_str);
    let words = words.collect::<Vec<_>>();
    let module = format!("{}{}", words.concat(), function.extension);
    let params = vec![ParamGroup::Args(Vec1::new(parameter, Vec::new()))];
    let member = Member::Static(MemberDefn {
        doc: Some(doc(function.doc)?),
        attributes: Vec::new(),
        name: build::name(function.name),
        params: refused(MemberParams::new(params))?,
        return_type: Some(result),
        body,
    });
    let extension = TypeExtension::new(name.clone(), Vec::new(), Vec1::new(member, Vec::new()));
    let decl = ModuleDecl::Extension(refused(extension)?);
    let about = format!(
        "Module containing {} extension members for the {} type",
        function.about,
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

/// `/// text`
fn doc(text: &str) -> Result<DocComment, String> {
    refused(DocText::new(text)).map(DocComment::Text)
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
pub struct Context<'a, 't> {
    function: &'a Function,
    /// Everything that the source declares, in order.
    declared: &'a [Declared<'t>],
    /// Every chosen type, in the order of their functions.
    all: &'a [Chosen<'t>],
    /// Which of them this is.
    at: usize,
    /// All the source's modules.
    modules: &'a [Module<'t>],
}

impl<'t> Context<'_, 't> {
    /// Refuses a path that starts with a variable of the generated function.
    pub fn no_variable(&self, path: &LongIdent) -> Result<(), String> {
        let first = path.segments().first().map(Ident::as_str);
        let first = first.unwrap_or_default();
        let number = first.strip_prefix(self.function.numbered);
        let is_numbered = number.is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
        });
        if is_numbered || self.function.variables.contains(&first) {
            return Err(format!(
                "the name {first}, which is a variable of the generated function"
            ));
        }
        Ok(())
    }

    /// The type.
    pub fn this(&self) -> &Declared<'t> {
        &self.declared[self.all[self.at].at]
    }

    /// The path of the type from its namespace.
    pub fn path(&self) -> Result<LongIdent, String> {
        let this = self.this();
        let modules = this.place.modules.iter().copied();
        let names = modules.chain([&this.name[..]]).map(name_in_path);
        let names = names.collect::<Result<_, _>>();
        let names = names.map_err(|why| format!("has {why}"))?;
        Ok(LongIdent(Vec1::from_vec(names).ok_or("has no name")?))
    }

    /// Refuses the type if `path`, its path from its namespace, could be another type's.
    fn is_the_only(&self, path: &LongIdent) -> Result<(), String> {
        let path = path.segments().iter().map(Ident::as_str);
        let path = path.collect::<Vec<_>>();
        let others = self.declared.iter().enumerate();
        let others = others.filter(|(at, other)| {
            *at != self.all[self.at].at && !other.has_parameters() && self.is_beside(other)
        });
        match others
            .map(|(_, other)| other)
            .find(|other| other.is_seen_as(&path))
        {
            None => Ok(()),
            Some(other) => Err(format!(
                "has the same name as {}, which is in a module that is `[<AutoOpen>]`. The generated file \
                 can't tell them apart, so rename one of them",
                other.full().join(".")
            )),
        }
    }

    /// The path of a case of the type, `U.A`.
    pub fn case(&self, case: Ident) -> Result<LongIdent, String> {
        let mut names = self.path()?.0.into_vec();
        names.push(case);
        whole(Vec1::from_vec(names), "a case").map(LongIdent)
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

    /// The type `ty` of a field, whose function is to come before this type's if it is one that
    /// this generator gives.
    pub fn json<'s>(&self, ty: v11::Type<'s>) -> Result<Json<'s>, String> {
        let mut json = json(ty)?;
        let Some(path) = json.value.named_mut() else {
            return Ok(json);
        };
        let declared = self.declared(path);
        if let Some((_, full)) = &declared {
            *path = full.clone();
        }
        self.no_variable(path)?;
        let function = self.function.name;
        let Some((at, _)) = declared else {
            return Ok(json);
        };
        let this = &self.all[self.at];
        let name = &self.declared[at].name;
        let chosen = self.all.iter().position(|chosen| {
            // One that has members may have the function among them.
            chosen.at == at && chosen.defn.members().next().is_none()
        });
        match chosen {
            Some(at) if at == self.at && this.style == Style::Module => Err(format!(
                "its type is {name} itself, and a {function} that is in a module can't call \
                 itself. Choose \"extension\" for {name} instead"
            )),
            Some(at) if at > self.at => Err(format!(
                "its type is {name}, whose {function} comes after this one"
            )),
            // F# finds an extension only where the namespace that has it is open.
            Some(at)
                if self.all[at].style == Style::Extension
                    && !self.is_beside(&self.declared[self.all[at].at]) =>
            {
                Err(format!(
                    "its type is {name}, whose {function} is an extension in another namespace, \
                     where this one can't see it"
                ))
            }
            _ => Ok(json),
        }
    }

    /// The type `ty`, as generated code has it.
    pub fn ty(&self, ty: v11::Type<'_>) -> Result<Type, String> {
        read::ty(ty, &|path| match self.declared(&path) {
            Some((_, path)) => path,
            None => path,
        })
    }

    /// The type `ty`, one that the plugins know, by a name that needs no `open`.
    pub fn full_ty(&self, ty: v11::Type<'_>) -> Result<Type, String> {
        read::ty(ty, &|path| {
            let known = full_name(&path).or_else(|| self.declared(&path).map(|(_, path)| path));
            known.unwrap_or(path)
        })
    }
}

/// What a field or a case is called in JSON.
pub struct Property {
    pub name: E,
    /// Whether it is given as a string, with no parentheses.
    pub is_literal: bool,
}

impl Context<'_, '_> {
    /// What a field or a case called `ident` with `attributes` is called in JSON.
    pub fn property(
        &self,
        ident: &str,
        attributes: &[v11::Attribute<'_>],
    ) -> Result<Property, String> {
        let mut given = attributes.iter();
        let Some(given) = given.find(|given| is_attribute(given, "JsonPropertyName")) else {
            return Ok(Property {
                name: string(first_lowered(unquoted(ident))?),
                is_literal: true,
            });
        };
        let of = |why| format!("its JsonPropertyName has {why}");
        let arg = given.arg().ok_or_else(|| of("no argument".to_owned()))?;
        let name = constant(arg).map_err(of)?;
        self.names_no_variable(&name).map_err(of)?;
        Ok(Property {
            name,
            is_literal: matches!(arg, v11::Expr::Const(_) | v11::Expr::InterpString(_)),
        })
    }

    /// What a field or a case called `ident` with `attributes` is called in JSON, worked out from the source.
    pub fn property_text(
        &self,
        ident: &str,
        attributes: &[v11::Attribute<'_>],
    ) -> Result<String, String> {
        let mut given = attributes.iter();
        let Some(given) = given.find(|given| is_attribute(given, "JsonPropertyName")) else {
            return first_lowered(unquoted(ident));
        };
        let of = |why| format!("its JsonPropertyName has {why}");
        let arg = given.arg().ok_or_else(|| of("no argument".to_owned()))?;
        let text = constant(arg).and_then(|e| self.text(e, &|path| self.literal(path)));
        text.map_err(of)
    }

    /// The string that `e` is, which [`constant`] gave. `named` gives the value of a name.
    fn text(
        &self,
        e: E,
        named: &dyn Fn(&LongIdent) -> Result<String, String>,
    ) -> Result<String, String> {
        match e {
            Expr::Const(Const::String(text)) => Ok(text),
            Expr::Typed { expr, .. } | Expr::Upcast { expr, .. } => self.text(*expr, named),
            Expr::Infix { op, lhs, rhs } if op.operator().as_str() == "+" => {
                Ok(self.text(*lhs, named)? + &self.text(*rhs, named)?)
            }
            Expr::IfThenElse {
                cond,
                then_branch,
                else_branch: Some(else_branch),
            } => match *cond {
                Expr::Const(Const::Bool(true)) => self.text(*then_branch, named),
                Expr::Const(Const::Bool(false)) => self.text(*else_branch, named),
                _ => Err("a condition that isn't `true` or `false`".to_owned()),
            },
            Expr::Name(path) => named(&path),
            _ => Err("something other than strings and names".to_owned()),
        }
    }

    /// The value of the constant that `path` names, if this file settles that. Its module has to be before
    /// the type, in the same place or in one that the type is in. Then nothing can hide the module but an
    /// `open` in between, or a module that F# opens by itself and that has another of the name in it.
    fn literal(&self, path: &LongIdent) -> Result<String, String> {
        let words = path.segments().iter().map(Ident::as_str);
        let words = words.collect::<Vec<_>>();
        let place = &self.this().place;
        let mut modules = self.modules.iter();
        let value = match words[..] {
            [module, name] if place.modules_before.iter().any(|m| unquoted(m) == module) => modules
                .by_ref()
                .find(|m| unquoted(m.name) == module)
                .filter(|_| !modules.any(|m| unquoted(m.name) == module))
                .and_then(|m| m.literals.iter().find(|(n, _)| unquoted(n) == name)),
            _ => None,
        };
        let name = words.join(".");
        let Some((_, value)) = value else {
            return Err(format!(
                "the name {name}, and this generator can't tell what that is. It can for a `[<Literal>]` in \
                 a module that is before the type in the same file, if there is no `open` in between, and no \
                 other module of that name in the file. Otherwise, use a string"
            ));
        };
        let in_it = |_: &LongIdent| Err("another name".to_owned());
        let value = constant(*value).and_then(|value| self.text(value, &in_it));
        value.map_err(|why| format!("the name {name}, whose value has {why}. Use a string instead"))
    }

    /// Refuses an attribute's argument that has the name of a variable of the generated function.
    pub fn names_no_variable(&self, e: &E) -> Result<(), String> {
        map_names(e.clone(), &|path| {
            self.no_variable(&path)?;
            Ok(path)
        })
        .map(|_| ())
    }
}

/// `e`, which [`constant`] gave, with `of` each name of a constant in it.
fn map_names(e: E, of: &dyn Fn(LongIdent) -> Result<LongIdent, String>) -> Result<E, String> {
    let inner = |e: Box<E>| map_names(*e, of).map(Box::new);
    Ok(match e {
        Expr::Name(path) => Expr::Name(of(path)?),
        Expr::Typed { expr, ty } => Expr::Typed {
            expr: inner(expr)?,
            ty,
        },
        Expr::Upcast { expr, ty } => Expr::Upcast {
            expr: inner(expr)?,
            ty,
        },
        Expr::Infix { op, lhs, rhs } => Expr::Infix {
            op,
            lhs: inner(lhs)?,
            rhs: inner(rhs)?,
        },
        Expr::IfThenElse {
            cond,
            then_branch,
            else_branch,
        } => Expr::IfThenElse {
            cond: inner(cond)?,
            then_branch: inner(then_branch)?,
            else_branch: else_branch.map(inner).transpose()?,
        },
        Expr::Const(value) => Expr::Const(value),
        _ => return Err("something other than strings and names".to_owned()),
    })
}
