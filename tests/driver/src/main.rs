//! Runs a generator that is a WebAssembly module on every file of a directory, as `doggerel`
//! runs it on one: what it gives for `a.in.fs` is `a.out.fs`, or `a.refused` with its reason. The
//! types to generate something for are in `a.types`, each as a line such as `Name = module`, which
//! has what the manifest says of the type.
//! `doggerel` writes nothing where one output of many is refused, and the drawn files are.
//!
//! It holds the module to the same generator run natively, on each file.
//!
//! `driver letters` writes each letter whose lower case the generator knows, and that.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use borzoi_cst::parser::FileKind;
use borzoi_generator::{Declared, Module, Refusal, SourceFile, Stopped, Table, Value, run};
use borzoi_print_wire::{File, STACK_BYTES};

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["letters"] {
        for c in '\0'..='\u{ffff}' {
            if let Some(lower) = doggerel_shared::read::lower(c) {
                println!("{:x} {:x}", u32::from(c), u32::from(lower));
            }
        }
        return;
    }
    let [generator, module, directory] = &args[..] else {
        panic!("usage: driver GENERATOR MODULE DIRECTORY | letters");
    };
    let step = match &generator[..] {
        "interface-mock" => doggerel_interface_mock::step,
        "json-parse" => doggerel_json_parse::step,
        "json-serialize" => doggerel_json_serialize::step,
        _ => panic!("no generator is called {generator}"),
    };
    let (module, directory) = (PathBuf::from(module), PathBuf::from(directory));
    let thread = std::thread::Builder::new().stack_size(4 * STACK_BYTES);
    let run = thread
        .spawn(move || run_all(step, &module, &directory))
        .unwrap();
    run.join().unwrap();
}

fn run_all(step: fn(&[u8]) -> Vec<u8>, module: &Path, directory: &Path) {
    let module = Module::load(&fs::read(module).unwrap()).unwrap();
    let (mut given, mut refused) = (0, 0);
    for file in fs::read_dir(directory).unwrap() {
        let path = file.unwrap().path();
        let Some(stem) = path.to_str().unwrap().strip_suffix(".in.fs") else {
            continue;
        };
        let text = fs::read_to_string(&path).unwrap();
        let types = fs::read_to_string(format!("{stem}.types")).unwrap();
        let parameters = parameters(&types);
        let as_module = generated(&text, &parameters, |input| module.step(input));
        let natively = generated(&text, &parameters, |input| Ok(step(input)));
        assert!(as_module == natively, "{stem}: the module differs");
        match as_module {
            Ok(file) => {
                given += 1;
                fs::write(format!("{stem}.out.fs"), file.print()).unwrap();
            }
            Err(why) => {
                refused += 1;
                fs::write(format!("{stem}.refused"), why.to_string()).unwrap();
            }
        }
    }
    println!("{given} generated, {refused} refused");
}

/// The parameters that a manifest has for `types`, the lines of a file `a.types`.
fn parameters(types: &str) -> Table {
    let mut table = Table::new();
    for line in types.lines() {
        let (name, style) = line.split_once(" = ").expect("a type and a style");
        let known = table.insert(name.to_owned(), Value::Text(style.to_owned()));
        assert!(known.is_none(), "{name} is given twice");
    }
    Table::from([("types".to_owned(), Value::Table(table))])
}

fn generated(
    text: &str,
    parameters: &Table,
    step: impl FnMut(&[u8]) -> Result<Vec<u8>, Stopped>,
) -> Result<File, Refusal> {
    let source = SourceFile {
        text: text.to_owned(),
        kind: FileKind::Impl,
    };
    let declared = Declared {
        files: BTreeMap::from([("source".to_owned(), source)]),
        symbols: BTreeMap::new(),
    };
    run(step, parameters.clone(), &declared)
}
