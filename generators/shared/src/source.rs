//! What the source declares, and which of it the manifest means by a name.

use borzoi_print::tree::Access;
use borzoi_syntax_wire::v11;

use crate::read::unquoted;

/// The file whose types are read.
pub const INPUT: &str = "source";

/// Where the source declares something.
#[derive(Clone)]
pub struct Place<'t> {
    /// The namespace, or words that say what there is instead.
    pub namespace: Result<Vec<&'t str>, &'static str>,
    /// The modules in it, from the outside in.
    pub modules: Vec<&'t str>,
    /// The access of the least accessible of the modules.
    pub access: Access,
}

/// A type or an exception that the source declares.
pub struct Declared<'t> {
    pub place: Place<'t>,
    /// Its own name in the source.
    pub name: String,
    pub what: What<'t>,
}

#[derive(Clone, Copy)]
pub enum What<'t> {
    Type(v11::TypeDefn<'t>),
    Exception,
}

impl Declared<'_> {
    /// Its full name, without backticks.
    pub fn full(&self) -> Vec<&str> {
        let namespace = self.place.namespace.as_deref().unwrap_or_default();
        let place = namespace.iter().chain(&self.place.modules).copied();
        place.chain([&self.name[..]]).map(unquoted).collect()
    }

    /// Whether it is a type with no type parameters.
    pub fn is_plain(&self) -> bool {
        matches!(self.what, What::Type(defn) if defn.typar_decls().is_none())
    }
}

/// Which of `declared` the manifest means by `name`: the one whose full name is that, or else the
/// one whose full name ends with it. If there are several, it is the one that is a type with no type
/// parameters.
pub fn find(declared: &[Declared<'_>], name: &str) -> Result<usize, String> {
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
pub fn declared(file: v11::ImplFile<'_>) -> Vec<Declared<'_>> {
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
pub fn access(word: Option<&str>) -> Access {
    match word {
        Some("internal") => Access::Internal,
        Some("private") => Access::Private,
        _ => Access::Public,
    }
}

/// The less accessible of two.
pub fn least(a: Access, b: Access) -> Access {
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
