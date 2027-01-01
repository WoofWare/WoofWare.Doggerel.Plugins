//! What the generators refuse. The tables (`parse-refusals.txt` and `serialize-refusals.txt` in `tests/json`, and
//! `refusals.txt` in `tests/mock`) say what the plugins do with the same files, and the `run.sh` in those
//! directories checks that.

use std::collections::BTreeMap;

use borzoi_cst::parser::FileKind;
use borzoi_generator::{Declared, SourceFile, Table, Value, run};
use borzoi_print_wire::STACK_BYTES;

type Step = fn(&[u8]) -> Vec<u8>;

const PARSE: &str = include_str!("../../json/parse-refusals.txt");
const SERIALIZE: &str = include_str!("../../json/serialize-refusals.txt");
const MOCK: &str = include_str!("../../mock/refusals.txt");

/// What `json-parse` gives for a file of `text`, or why it does not.
fn generated(text: &str, kind: FileKind, parameters: Table) -> Result<String, String> {
    generated_by(doggerel_json_parse::step, text, kind, parameters)
}

/// What the generator `step` gives for a file of `text`, or why it does not.
fn generated_by(
    step: Step,
    text: &str,
    kind: FileKind,
    parameters: Table,
) -> Result<String, String> {
    let text = text.to_owned();
    let thread = std::thread::Builder::new().stack_size(STACK_BYTES);
    let run = thread.spawn(move || {
        let declared = Declared {
            files: BTreeMap::from([("source".to_owned(), SourceFile { text, kind })]),
            symbols: BTreeMap::new(),
        };
        let file = run(|input| Ok(step(input)), parameters, &declared);
        file.map(|file| file.print()).map_err(|why| why.to_string())
    });
    run.unwrap().join().unwrap()
}

/// The parameters that a manifest has for `types`, each a name and a style.
fn types(types: &[(&str, &str)]) -> Table {
    let styles = types
        .iter()
        .map(|(name, style)| ((*name).to_owned(), text(style)));
    Table::from([("types".to_owned(), Value::Table(styles.collect()))])
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn implementation(text: &str, chosen: &[(&str, &str)]) -> Result<String, String> {
    generated(text, FileKind::Impl, types(chosen))
}

fn refusal(why: &str) -> Result<String, String> {
    Err(format!("the generator refuses: {why}"))
}

#[test]
fn json_parse_refuses_what_its_table_says() {
    assert_eq!(refused_as_in(PARSE, doggerel_json_parse::step), 58);
}

#[test]
fn json_serialize_refuses_what_its_table_says() {
    assert_eq!(refused_as_in(SERIALIZE, doggerel_json_serialize::step), 26);
}

#[test]
fn interface_mock_refuses_what_its_table_says() {
    assert_eq!(refused_as_in(MOCK, doggerel_interface_mock::step), 52);
}

/// Checks that `step` refuses each entry of `table` for the reason that it gives, and says how many
/// there are.
fn refused_as_in(table: &str, step: Step) -> usize {
    let entries = table.split("\n=== ").skip(1).collect::<Vec<_>>();
    let mut wrong = Vec::new();
    for entry in &entries {
        let (head, source) = entry.split_once("\n---\n").expect("a source");
        let name = head.lines().next().expect("a name");
        let line = |start: &str| head.lines().find_map(|line| line.strip_prefix(start));
        let ours = line("ours: ").expect("a reason");
        let plugin = line("plugin: ").expect("what the plugin does");
        assert!(
            plugin.starts_with("fails")
                || plugin.starts_with("does not")
                || line("note: ").is_some(),
            "{name} has no note"
        );
        let chosen = line("types: ").expect("types").split(", ");
        let chosen = chosen.map(|chosen| chosen.split_once(" = ").expect("a style"));
        let source = format!("{}\n", source.trim_end());
        let parameters = types(&chosen.collect::<Vec<_>>());
        match generated_by(step, &source, FileKind::Impl, parameters) {
            Err(why) if why == ours => {}
            Err(why) => wrong.push(format!("{name}\nours: {why}")),
            Ok(_) => wrong.push(format!("{name}\nit is generated")),
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n\n"));
    entries.len()
}

/// What `interface-mock` gives for an interface `IFoo` that has the access `access`, where the manifest says
/// `kind` of it.
fn mock_of(access: &str, kind: &str) -> Result<String, String> {
    let source = format!("namespace N\n\ntype {access}IFoo =\n    abstract Get : int -> int\n");
    let parameters = types(&[("IFoo", kind)]);
    generated_by(
        doggerel_interface_mock::step,
        &source,
        FileKind::Impl,
        parameters,
    )
}

#[test]
fn a_mock_is_no_more_accessible_than_its_interface_or_the_manifest_says() {
    for (access, kind, expected) in [
        ("", "internal", "type internal FooMock"),
        ("", "public", "type FooMock"),
        ("public ", "internal", "type internal FooMock"),
        ("public ", "public", "type FooMock"),
        ("internal ", "internal", "type internal FooMock"),
        ("internal ", "public", "type internal FooMock"),
        ("private ", "internal", "type private FooMock"),
        ("private ", "public", "type private FooMock"),
    ] {
        let mock = mock_of(access, kind).unwrap();
        assert!(mock.contains(expected), "{access}{kind}:\n{mock}");
    }
}

#[test]
fn a_mock_is_internal_or_public() {
    let neither = "the parameter `types` has a value for \"IFoo\" that is neither \"internal\" nor \"public\"";
    for kind in ["module", "private", "Public", ""] {
        assert_eq!(mock_of("", kind), refusal(neither));
    }
}

const R: &str = "namespace N\n\ntype R = { A : int }\n";

#[test]
fn a_signature_is_refused() {
    assert_eq!(
        generated(R, FileKind::Sig, types(&[("R", "module")])),
        refusal("the input \"source\" is a signature file")
    );
}

#[test]
fn wrong_parameters_are_refused() {
    let types = |types| Table::from([("types".to_owned(), types)]);
    let of_r = |style| types(Value::Table(Table::from([("R".to_owned(), style)])));
    let mut misspelt = of_r(text("module"));
    misspelt.insert("tpyes".to_owned(), text("module"));
    let neither =
        "the parameter `types` has a value for \"R\" that is neither \"module\" nor \"extension\"";
    let no_table = "the parameter `types` isn't a table, such as { Person = \"module\" }";
    let cases = [
        (
            Table::new(),
            "the parameter `types` is missing. It says which types to generate parsers for, such \
             as { Person = \"module\" }",
        ),
        (
            misspelt,
            "there is no parameter called \"tpyes\". The only one is `types`",
        ),
        (types(Value::List(vec![text("R")])), no_table),
        (types(text("R")), no_table),
        (
            types(Value::Table(Table::new())),
            "the parameter `types` doesn't name any types",
        ),
        (of_r(text("Module")), neither),
        (of_r(Value::Boolean(true)), neither),
        (
            of_r(Value::Table(Table::from([(
                "S".to_owned(),
                text("module"),
            )]))),
            "the parameter `types` has a table for \"R\". If a name has dots in it, put it in \
             quotation marks, such as \"R.Person\"",
        ),
    ];
    for (parameters, why) in cases {
        assert_eq!(generated(R, FileKind::Impl, parameters), refusal(why));
    }
}

#[test]
fn a_type_that_is_not_in_the_source_is_refused() {
    let source = "namespace N\n\ntype R = { A : int }\n\nmodule S =\n    let x = 3\n";
    for name in ["S", "r", "", ".R", "M.R", "N.S.R", "``R``"] {
        assert_eq!(
            implementation(source, &[("R", "module"), (name, "module")]),
            refusal(&format!("the input \"source\" has no type called {name}"))
        );
    }
}

/// `type R with` is not another type called `R`.
#[test]
fn only_a_type_s_own_declaration_is_chosen() {
    let whole = "namespace N\n\ntype R = { A : int }\n\ntype R with\n    member _.B = 3\n";
    assert_eq!(
        implementation(whole, &[("R", "module")]),
        implementation(R, &[("R", "module")])
    );
    let alone = "namespace N\n\ntype System.String with\n    member _.B = 3\n";
    assert_eq!(
        implementation(alone, &[("String", "module")]),
        refusal("the input \"source\" has no type called String")
    );
}

#[test]
fn a_name_that_several_types_have_means_the_one_with_no_type_parameters() {
    let source = "namespace N\n\ntype R<'a> = { B : 'a }\n\ntype R = { A : int }\n";
    assert_eq!(
        implementation(source, &[("R", "module")]),
        implementation(R, &[("R", "module")])
    );
}

/// A name means the types whose full names end with it, and has to leave only one of them.
#[test]
fn a_type_is_found_by_the_end_of_its_full_name() {
    let source = "\
namespace N

type R = { InN : int }

module M =
    type R = { InModule : int }

    module Inner =
        type S = { InInner : int }

namespace ``a b``.N

type R = { InOther : int }
";
    let several = |name: &str, all: &str| {
        refusal(&format!(
            "the input \"source\" has several types called {name}: {all}. Give more of the full \
             name of the one that you mean"
        ))
    };
    // `N.R` is all of one name, and the end of another.
    for (name, field) in [
        ("N.R", "InN"),
        ("M.R", "InModule"),
        ("N.M.R", "InModule"),
        ("a b.N.R", "InOther"),
        ("S", "InInner"),
        ("Inner.S", "InInner"),
        ("M.Inner.S", "InInner"),
        ("N.M.Inner.S", "InInner"),
    ] {
        let generated = implementation(source, &[(name, "extension")]);
        // The plugin loses the backticks of `a b`.
        if name == "a b.N.R" {
            assert!(generated.unwrap_err().contains("``a b``"));
            continue;
        }
        let fields = ["InN", "InModule", "InInner", "InOther"];
        let generated = generated.unwrap();
        let found = fields.map(|field| generated.contains(&format!("{{ {field} =")));
        assert_eq!(found, fields.map(|known| known == field), "{name}");
    }
    assert_eq!(
        implementation(source, &[("R", "extension")]),
        several("R", "N.R, N.M.R, a b.N.R")
    );
    assert_eq!(
        implementation(source, &[("M.R", "extension"), ("N.M.R", "extension")]),
        refusal("the parameter `types` names N.M.R twice")
    );
    // An exception is never what a name means if there is a type.
    let source = "namespace N\n\ntype R = { A : int }\n\nmodule M =\n    exception R of int\n";
    assert!(implementation(source, &[("R", "module")]).is_ok());
}

/// F# finds a function in a module by its full name, but an extension only where its namespace is
/// open.
#[test]
fn a_type_can_use_a_module_in_another_namespace_but_not_an_extension() {
    let source = "namespace N\n\ntype R = { A : int }\n\nnamespace M\n\ntype S = { B : N.R }\n";
    let generated = implementation(source, &[("R", "module"), ("S", "module")]);
    assert!(generated.unwrap().contains("N.R.jsonParse"));
    assert_eq!(
        implementation(source, &[("R", "extension"), ("S", "module")]),
        refusal(
            "S has a field B: its type is R, whose jsonParse is an extension in another \
             namespace, where this one can't see it"
        )
    );
}

/// Each access of a module, a type in it, and that type's representation.
#[test]
fn a_type_in_a_module_is_generated_unless_it_is_private() {
    let words = ["", "public ", "internal ", "private "];
    for outer in words {
        for of_type in words {
            for inside in words {
                let source = format!(
                    "namespace N\n\nmodule {outer}M =\n    type {of_type}R = {inside}{{ A : int }}\n"
                );
                let generated = implementation(&source, &[("R", "extension")]);
                if [outer, of_type, inside].contains(&"private ") {
                    assert!(generated.unwrap_err().contains("private to a module"));
                } else {
                    let is_internal = generated.unwrap().contains("module internal MRJsonParse");
                    assert_eq!(is_internal, [outer, of_type].contains(&"internal "));
                }
            }
        }
    }
}

/// What is generated depends on the manifest alone: a mark that the plugin has does nothing, and
/// nor does the order of the manifest's lines, which the host doesn't tell.
#[test]
fn only_the_chosen_types_are_generated() {
    let names = ["Aa", "Bb", "Cc", "``d d``"];
    let source = |mark: &str| {
        let types = names.map(|name| format!("\n{mark}type {name} = {{ A : int }}\n"));
        format!("namespace N\n{}", types.concat())
    };
    // For each type: not chosen, a module, or an extension.
    for choice in 1..3_usize.pow(4) {
        let style = |at: usize| choice / 3_usize.pow(u32::try_from(at).unwrap()) % 3;
        let of = |at: usize| names[at].trim_matches('`');
        let chosen = (0..4).filter(|&at| style(at) > 0);
        let chosen = chosen.map(|at| (of(at), ["", "module", "extension"][style(at)]));
        let chosen = chosen.collect::<Vec<_>>();
        let generated = implementation(&source(""), &chosen);
        assert_eq!(
            generated,
            implementation(&source("[<JsonParse true>]\n"), &chosen)
        );
        let generated = generated.unwrap();
        let functions = (0..4).filter(|&at| {
            let is_module = generated.contains(&format!("module {} =", names[at]));
            let extension = match names[at].strip_suffix("``") {
                Some(quoted) => format!("{quoted}JsonParseExtension``"),
                None => format!("{}JsonParseExtension", names[at]),
            };
            let is_extension = generated.contains(&format!("module {extension} ="));
            assert_eq!(
                (is_module, is_extension),
                (style(at) == 1, style(at) == 2),
                "{generated}"
            );
            is_module || is_extension
        });
        assert_eq!(functions.count(), generated.matches("jsonParse").count());
    }
}

/// The fields of another record, which are F# 11's and which the plugin's parser has no word for.
#[test]
fn a_spread_is_refused() {
    let text = "namespace N\n\ntype S = { B : int }\n\ntype R = { ...S ; A : int }\n";
    assert_eq!(
        implementation(text, &[("R", "module")]),
        refusal("R has the fields of another type")
    );
}

/// A record is a variable for each field, each inside the one before it.
#[test]
fn a_record_of_many_fields_is_generated_or_refused() {
    let generated = |fields: usize| {
        let fields = (0..fields).map(|i| format!("        F{i} : int\n"));
        let fields = fields.collect::<String>();
        let source = format!("namespace N\n\ntype R =\n    {{\n{fields}    }}\n");
        implementation(&source, &[("R", "module")])
    };
    assert!(generated(900).is_ok());
    assert_eq!(
        generated(1100),
        refusal("the generated file is nested deeper than 1024")
    );
}
