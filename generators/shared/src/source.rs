//! What the source declares, and which of it the manifest means by a name.

use borzoi_print::tree::Access;
use borzoi_syntax_wire::v11;

use crate::read::{self, unquoted};

/// The file whose types are read.
pub const INPUT: &str = "source";

/// Where the source declares something.
#[derive(Clone)]
pub struct Place<'t> {
    /// The namespace, or words that say what there is instead.
    pub namespace: Result<Vec<&'t str>, &'static str>,
    /// The modules in it, from the outside in.
    pub modules: Vec<&'t str>,
    /// For each of `modules`, whether it is `[<AutoOpen>]`.
    pub opened: Vec<bool>,
    /// The modules before it, in the same place or in one that this is in, that have no `open` after them.
    pub modules_before: Vec<&'t str>,
    /// What is opened or abbreviated before it, in the same place or in one that this is in, from first to last.
    /// An `open type` isn't here.
    pub opens: Vec<Opened<'t>>,
    /// The access of the least accessible of the modules.
    pub access: Access,
}

/// A declaration that gives something another name for the rest of a file's section or module.
#[derive(Clone, Copy)]
pub enum Opened<'t> {
    /// `open A.B`
    Open(v11::LongIdent<'t>),
    /// `module M = A.B`
    ModuleAbbrev(&'t str, v11::LongIdent<'t>),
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

    /// Whether `path`, in a file that only opens its namespace, could be this. F# opens the modules of the
    /// namespace that are `[<AutoOpen>]`, and those in them, so a path can start inside one.
    pub fn is_seen_as(&self, path: &[&str]) -> bool {
        let modules = self.place.modules.iter().map(|name| unquoted(name));
        let names = modules.chain([unquoted(&self.name)]).collect::<Vec<_>>();
        let opened = self.place.opened.iter().take_while(|is_opened| **is_opened);
        (0..=opened.count()).any(|first| names[first..] == *path)
    }

    /// Whether it is a type with type parameters. An exception is a type too, and has none.
    pub fn has_parameters(&self) -> bool {
        matches!(self.what, What::Type(defn) if defn.typar_decls().is_some())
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
        let mut opened = Vec::new();
        let namespace = match section.kind() {
            v11::ModuleOrNamespaceKind::DeclaredNamespace => Ok(names),
            v11::ModuleOrNamespaceKind::GlobalNamespace => Err("is in `namespace global`"),
            v11::ModuleOrNamespaceKind::NamedModule => {
                modules.extend(names.pop());
                opened.extend(modules.iter().map(|_| is_opened(section.attributes())));
                let names = Some(names).filter(|names| !names.is_empty());
                names.ok_or(IN_NO_NAMESPACE)
            }
            _ => Err(IN_NO_NAMESPACE),
        };
        let place = Place {
            namespace,
            modules,
            opened,
            modules_before: Vec::new(),
            opens: Vec::new(),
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
    let mut place = place.clone();
    for decl in decls {
        let declare = |name, what| Declared {
            place: place.clone(),
            name,
            what,
        };
        match decl {
            v11::ModuleDecl::Open(open) => {
                place.modules_before.clear();
                place.opens.extend(open.long_ident().map(Opened::Open));
            }
            v11::ModuleDecl::ModuleAbbrev(module) => {
                let name = module.ident().and_then(|name| name.idents().next());
                let abbreviation = name.zip(module.long_id());
                let abbreviation = abbreviation.map(|(name, of)| Opened::ModuleAbbrev(name, of));
                place.opens.extend(abbreviation);
            }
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
                let mut inside = place.clone();
                for name in names_of(module) {
                    inside.modules.push(name);
                    inside.opened.push(is_opened(module.attributes()));
                }
                inside.access = least(place.access, access(module.access()));
                declared_in(module.decls(), &inside, all);
                place.modules_before.extend(names_of(module));
            }
            _ => {}
        }
    }
}

/// Whether a module with the attributes `lists` is `[<AutoOpen>]`.
fn is_opened<'t>(lists: impl IntoIterator<Item = v11::AttributeList<'t>>) -> bool {
    let attributes = read::attributes(lists);
    let mut attributes = attributes.iter();
    attributes.any(|given| read::is_attribute(given, "AutoOpen"))
}

/// The name of `module`.
fn names_of(module: v11::NestedModuleDecl<'_>) -> impl Iterator<Item = &str> {
    module.long_id().into_iter().flat_map(|name| name.idents())
}

/// A module of the source, or an abbreviation of one.
pub struct Module<'t> {
    pub name: &'t str,
    /// The constants in it that are marked `[<Literal>]`, each with what it is given as.
    pub literals: Vec<(&'t str, v11::Expr<'t>)>,
}

/// All the modules that `file` declares in its namespaces, and those in them.
pub fn modules(file: v11::ImplFile<'_>) -> Vec<Module<'_>> {
    fn add<'t>(decls: impl Iterator<Item = v11::ModuleDecl<'t>>, all: &mut Vec<Module<'t>>) {
        for decl in decls {
            match decl {
                v11::ModuleDecl::NestedModule(module) => {
                    let literals = module.decls().filter_map(|decl| match decl {
                        v11::ModuleDecl::Let(decl) => Some(literals(decl)),
                        _ => None,
                    });
                    let literals = literals.flatten().collect::<Vec<_>>();
                    all.extend(names_of(module).map(|name| Module {
                        name,
                        literals: literals.clone(),
                    }));
                    add(module.decls(), all);
                }
                v11::ModuleDecl::ModuleAbbrev(module) => {
                    let names = module.ident().into_iter().flat_map(|name| name.idents());
                    all.extend(names.map(|name| Module {
                        name,
                        literals: Vec::new(),
                    }));
                }
                _ => {}
            }
        }
    }
    let mut all = Vec::new();
    for section in file.modules() {
        add(section.decls(), &mut all);
    }
    all
}

/// The constants that `decl` declares and marks `[<Literal>]`, each with what it is given as.
fn literals(decl: v11::LetDecl<'_>) -> Vec<(&str, v11::Expr<'_>)> {
    // An attribute before `let` is of the first binding.
    let mut before_let = read::attributes(decl.attributes());
    let bindings = decl.bindings().filter_map(|binding| {
        let mut attributes = std::mem::take(&mut before_let);
        attributes.extend(read::attributes(binding.attributes()));
        let mut attributes = attributes.iter();
        let is_literal = attributes.any(|given| read::is_attribute(given, "Literal"));
        is_literal.then(|| constant_of(binding)).flatten()
    });
    bindings.collect()
}

/// The name that `binding` gives a value, and the value, if it is of a name on its own.
fn constant_of(binding: v11::Binding<'_>) -> Option<(&str, v11::Expr<'_>)> {
    let name = match binding.pat()? {
        v11::Pat::Named(pat) => pat.ident()?,
        v11::Pat::LongIdent(pat) => {
            let mut names = pat.head()?.idents();
            let name = names.next()?;
            if names.next().is_some() {
                return None;
            }
            name
        }
        _ => return None,
    };
    Some((name, binding.expr()?))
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
