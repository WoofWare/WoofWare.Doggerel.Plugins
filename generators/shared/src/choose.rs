//! Which types the manifest chooses.

use std::collections::BTreeMap;

use borzoi_generator_author::{Table, Value};
use borzoi_syntax_wire::v11;

use crate::source::{Declared, INPUT, What, find};

/// The parameter that says which types to generate something for, and how.
const TYPES: &str = "types";

/// The implementation file that `file` is.
pub fn implementation(file: &v11::File) -> Result<v11::ImplFile<'_>, String> {
    match file.root() {
        v11::ParsedInput::ImplFile(file) => Ok(file),
        v11::ParsedInput::SigFile(_) => Err(format!("the input {INPUT:?} is a signature file")),
    }
}

/// The types of `declared` that `kinds` names, in the order that the source has them. With each is which of
/// `declared` it is, and its kind.
pub fn choose<'t, T: Copy>(
    kinds: &BTreeMap<&str, T>,
    declared: &[Declared<'t>],
) -> Result<Vec<(usize, v11::TypeDefn<'t>, T)>, String> {
    let mut chosen = BTreeMap::new();
    for (&name, &kind) in kinds {
        let at = find(declared, name)?;
        if chosen.insert(at, kind).is_some() {
            let full = declared[at].full().join(".");
            return Err(format!("the parameter `types` names {full} twice"));
        }
    }
    let chosen = chosen
        .into_iter()
        .map(|(at, kind)| match declared[at].what {
            What::Type(defn) => Ok((at, defn, kind)),
            What::Exception => Err(format!("{} is an exception", declared[at].name)),
        });
    chosen.collect()
}

/// What `parameters` says of each type, which is one of `kinds`, by the name that it gives, which has no
/// backticks. `plural` is what is generated for the types: `parsers`. There is at least one.
pub fn kinds_of<'p, T: Copy>(
    parameters: &'p Table,
    plural: &str,
    kinds: &[(&str, T)],
) -> Result<BTreeMap<&'p str, T>, String> {
    if let Some(key) = parameters.keys().find(|key| *key != TYPES) {
        return Err(format!(
            "there is no parameter called {key:?}. The only one is `types`"
        ));
    }
    let example = kinds[0].0;
    let types = match parameters.get(TYPES) {
        Some(Value::Table(types)) => types,
        Some(_) => {
            return Err(format!(
                "the parameter `types` isn't a table, such as {{ Person = {example:?} }}"
            ));
        }
        None => {
            return Err(format!(
                "the parameter `types` is missing. It says which types to generate {plural} for, such \
                 as {{ Person = {example:?} }}"
            ));
        }
    };
    if types.is_empty() {
        return Err("the parameter `types` doesn't name any types".to_owned());
    }
    let types = types.iter().map(|(name, kind)| match kind {
        // TOML reads `N.Person = "module"` as a table `N`.
        Value::Table(_) => Err(format!(
            "the parameter `types` has a table for {name:?}. If a name has dots in it, put it in \
             quotation marks, such as \"{name}.Person\""
        )),
        kind => {
            let mut known = kinds.iter();
            let known = known.find(|(known, _)| matches!(kind, Value::Text(text) if text == known));
            let known = known.map(|(_, known)| (name.as_str(), *known));
            known.ok_or_else(|| {
                let names = kinds.iter().map(|(known, _)| format!("{known:?}"));
                let names = names.collect::<Vec<_>>().join(" nor ");
                format!("the parameter `types` has a value for {name:?} that is neither {names}")
            })
        }
    });
    types.collect()
}
