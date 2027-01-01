//! What the source says, in the few positions that the generators read: names, the attributes
//! of a field or a case, the constants in them, and a field's type.
//!
//! Each is of the tree the host gives of a file with no error. What is here gives what the
//! source means, or says why there is nothing to give.

use borzoi_print::names::{Ident, LongIdent};
use borzoi_print::tree::{ArrayRank, Const, Expr, Type};
use borzoi_print::vec::Vec1;
use borzoi_syntax_wire::v11;

use crate::build::{E, if_else, infix};

/// What a tree has where a program with no error has something: the host gives no tree
/// of a file with an error.
pub fn whole<T>(part: Option<T>, of: &str) -> Result<T, String> {
    part.ok_or_else(|| format!("{of} is missing a part"))
}

/// The text of the identifier `token`, without the backticks that quote it. It is what the
/// plugin compares and puts in its strings.
pub fn unquoted(token: &str) -> &str {
    token
        .strip_prefix("``")
        .and_then(|token| token.strip_suffix("``"))
        .unwrap_or(token)
}

/// The name `token`, of a field or a case.
pub fn name_of_token(token: &str) -> Result<Ident, String> {
    Ident::new(unquoted(token)).map_err(|error| format!("the name {token}: {error:?}"))
}

/// The words that the tree has among the names of a path, and that are none, or may be none.
const NO_NAMES: &[&str] = &[
    "asr", "base", "global", "land", "lor", "lsl", "lsr", "lxor", "mod", "new", "or",
];

/// The name `token`, one of a path's or a namespace's.
pub fn name_in_path(token: &str) -> Result<Ident, String> {
    if NO_NAMES.contains(&token) {
        return Err(format!("the word `{token}` in a path"));
    }
    name_of_token(token)
}

/// The path `path`.
pub fn long_ident(path: v11::LongIdent<'_>) -> Result<LongIdent, String> {
    let names = path.idents().map(name_in_path).collect::<Result<_, _>>()?;
    whole(Vec1::from_vec(names), "a path").map(LongIdent)
}

/// The names of `path` in the source, without backticks.
pub fn words(path: v11::LongIdent<'_>) -> Vec<&str> {
    path.idents().map(unquoted).collect()
}

/// The attributes of a field or a case, in order.
pub fn attributes<'t>(
    lists: impl IntoIterator<Item = v11::AttributeList<'t>>,
) -> Vec<v11::Attribute<'t>> {
    let lists = lists.into_iter();
    lists.flat_map(|list| list.attributes()).collect()
}

/// Whether `attribute` is the one that is called `name`. It can have any path before it, and can have
/// the suffix `Attribute`.
pub fn is_attribute(attribute: &v11::Attribute<'_>, name: &str) -> bool {
    let last = attribute.type_name().and_then(|name| name.idents().last());
    let last = last.map(unquoted).unwrap_or_default();
    last.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest == "Attribute")
}

/// `e` without the parentheses round it.
pub fn bare(e: v11::Expr<'_>) -> Result<v11::Expr<'_>, String> {
    let mut e = e;
    while let v11::Expr::Paren(inner) = e {
        e = whole(inner.inner(), "an expression")?;
    }
    Ok(e)
}

/// The path that `e` is, if it is one.
pub fn path_of(e: v11::Expr<'_>) -> Option<Vec<&str>> {
    match e {
        v11::Expr::Ident(name) => Some(vec![name.ident()?]),
        v11::Expr::LongIdent(path) => Some(path.long_ident()?.idents().collect()),
        _ => None,
    }
}

/// `e`, an argument of an attribute: a string, a name, `+` or `|||` of two such, or one of the other
/// forms that F# allows around those.
pub fn constant(e: v11::Expr<'_>) -> Result<E, String> {
    let inner = |e| constant(whole(e, "an expression")?);
    match bare(e)? {
        v11::Expr::Const(literal) => {
            let literal = whole(literal.literal(), "a constant")?;
            return Ok(Expr::Const(Const::String(string(literal)?)));
        }
        v11::Expr::InterpString(text) => {
            let [v11::InterpStringPart::Fragment(text)] = text.parts()[..] else {
                return Err("an interpolated string with something in it".to_owned());
            };
            return Ok(Expr::Const(Const::String(interpolated(text)?)));
        }
        v11::Expr::Typed(typed) => {
            return Ok(Expr::Typed {
                expr: Box::new(inner(typed.expr())?),
                ty: ty(whole(typed.ty(), "a type")?, &|name| name)?,
            });
        }
        v11::Expr::Upcast(upcast) => {
            return Ok(Expr::Upcast {
                expr: Box::new(inner(upcast.expr())?),
                ty: ty(whole(upcast.ty(), "a type")?, &|name| name)?,
            });
        }
        v11::Expr::IfThenElse(choice) => {
            let condition = bare(whole(choice.condition(), "a condition")?)?;
            let condition = match condition {
                v11::Expr::Const(literal) => match literal.literal() {
                    Some("true") => Expr::Const(Const::Bool(true)),
                    Some("false") => Expr::Const(Const::Bool(false)),
                    _ => return Err(UNKNOWN.to_owned()),
                },
                condition => constant(condition)?,
            };
            return Ok(if_else(
                condition,
                inner(choice.then_branch())?,
                inner(choice.else_branch())?,
            ));
        }
        _ => {}
    }
    let e = bare(e)?;
    if let Some(path) = path_of(e) {
        let names = path.into_iter().map(name_in_path);
        let names = names.collect::<Result<_, _>>()?;
        return Ok(Expr::Name(LongIdent(whole(
            Vec1::from_vec(names),
            "a path",
        )?)));
    }
    // F# has `a + b` as `((+) a) b`, of which the inner is marked as an operator's.
    if let v11::Expr::App(outer) = e
        && let Some(v11::Expr::App(inner)) = outer.func()
        && inner.is_infix()
        && let Some(op) = inner.func().and_then(path_of)
        && let [op @ ("+" | "|||")] = op[..]
    {
        let lhs = constant(whole(inner.arg(), "an operator")?)?;
        let rhs = constant(whole(outer.arg(), "an operator")?)?;
        return Ok(infix(lhs, op, rhs));
    }
    Err(UNKNOWN.to_owned())
}

const UNKNOWN: &str = "something other than strings and names";

/// The value of the string literal `token`.
fn string(token: &str) -> Result<String, String> {
    let (text, is_verbatim) = if let Some(text) = quoted(token, "\"\"\"") {
        return Ok(text.to_owned());
    } else if let Some(text) = token.strip_prefix('@') {
        (quoted(text, "\""), true)
    } else {
        (quoted(token, "\""), false)
    };
    let text = text.ok_or_else(|| format!("the constant {token}, which is no string"))?;
    if is_verbatim {
        return Ok(text.replace("\"\"", "\""));
    }
    unescaped(text).map_err(|why| format!("the string {token}, {why}"))
}

/// The value of the interpolated string `token`, which has nothing in it to work out.
fn interpolated(token: &str) -> Result<String, String> {
    // `$$"""` has other escapes.
    let literal = match (token.strip_prefix("$"), token.strip_prefix("@$")) {
        (Some(literal), _) if !literal.starts_with('$') => literal.to_owned(),
        (_, Some(literal)) => format!("@{literal}"),
        _ => {
            return Err(format!(
                "the string {token}, which starts with more than one $"
            ));
        }
    };
    // A brace that is written as an escape is not doubled, so these go first.
    let literal = literal.replace("{{", "{").replace("}}", "}");
    // The compiler looks for these in the value.
    let value = string(&literal)?;
    let halves = value.split("%%").collect::<Vec<_>>();
    if halves.iter().any(|half| half.contains('%')) {
        return Err(format!("the string {token}, which has a single % in it"));
    }
    Ok(halves.join("%"))
}

/// What is between the quotes `quote` of `text`, if it has them.
fn quoted<'t>(text: &'t str, quote: &str) -> Option<&'t str> {
    text.strip_prefix(quote)?.strip_suffix(quote)
}

/// The value of `text`, what is between the quotes of a literal that has escapes, or why there is
/// none. These are the rules of `singleQuoteString` in F#'s lexer.
fn unescaped(text: &str) -> Result<String, &'static str> {
    let mut units = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if c != '\\' {
            units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            continue;
        }
        let lines = rest.strip_prefix("\r\n").or(rest.strip_prefix('\n'));
        if let Some(after) = lines {
            rest = after.trim_start_matches([' ', '\t']);
            continue;
        }
        let number = |start: usize, digits: usize, radix: u32| {
            let digits = rest.get(start..start + digits)?;
            let is_number = digits.chars().all(|digit| digit.is_digit(radix));
            is_number.then(|| u32::from_str_radix(digits, radix).ok())?
        };
        let (value, length) = match rest.chars().next() {
            Some('\\') => (Some(u32::from('\\')), 1),
            Some('"') => (Some(u32::from('"')), 1),
            Some('\'') => (Some(u32::from('\'')), 1),
            Some('a') => (Some(7), 1),
            Some('b') => (Some(8), 1),
            Some('t') => (Some(9), 1),
            Some('n') => (Some(10), 1),
            Some('v') => (Some(11), 1),
            Some('f') => (Some(12), 1),
            Some('r') => (Some(13), 1),
            Some('x') => (number(1, 2, 16), 3),
            Some('u') => (number(1, 4, 16), 5),
            Some('U') => (number(1, 8, 16), 9),
            _ => (number(0, 3, 10), 3),
        };
        // A backslash that starts no escape is itself.
        let Some(value) = value else {
            units.push(u16::from(b'\\'));
            continue;
        };
        if length == 3 && value > 255 {
            return Err("which has a decimal escape of more than 255");
        }
        rest = &rest[length..];
        match u16::try_from(value) {
            Ok(unit) => units.push(unit),
            Err(_) => {
                let c = char::from_u32(value).ok_or("which has an escape of no character")?;
                units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            }
        }
    }
    String::from_utf16(&units).map_err(|_| "which has half of a character in it")
}

/// The value of the constant `literal`, if it is of the type `int32`: a whole number with no suffix
/// but `l`.
pub fn int32(literal: &str) -> Option<i32> {
    let (is_negative, digits) = match literal.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, literal.strip_prefix('+').unwrap_or(literal)),
    };
    let digits = digits.strip_suffix('l').unwrap_or(digits).replace('_', "");
    let radix = match digits.get(..2) {
        Some("0x" | "0X") => 16,
        Some("0o" | "0O") => 8,
        Some("0b" | "0B") => 2,
        _ => 10,
    };
    let digits = if radix == 10 { &digits } else { &digits[2..] };
    if !digits.starts_with(|c: char| c.is_digit(radix)) {
        return None;
    }
    if radix != 10 {
        // F# reads `0xFFFFFFFF` as -1.
        let value = u32::from_str_radix(digits, radix).ok()?.cast_signed();
        return Some(if is_negative {
            value.wrapping_neg()
        } else {
            value
        });
    }
    let value = i64::from_str_radix(digits, radix).ok()?;
    i32::try_from(if is_negative { -value } else { value }).ok()
}

/// What .NET's `Char.ToLowerInvariant` gives for `c`, or none where that is not known here.
///
/// Rust's tables are of another version of Unicode than those of the .NET that the plugin runs
/// on, and .NET leaves alone what has no single lower case. So a letter that has a lower case is
/// known only in the blocks that no longer change: Latin, Greek and Cyrillic.
pub fn lower(c: char) -> Option<char> {
    let mut all = c.to_lowercase();
    let (Some(lower), None) = (all.next(), all.next()) else {
        return None;
    };
    let is_known = c.is_ascii() || lower == c || (c < '\u{530}' && !lower.is_ascii());
    is_known.then_some(lower)
}

/// `text` with its first UTF-16 unit in lower case: the name that a field or a case has in
/// JSON. A character of two units is left alone, as neither is a letter.
pub fn first_lowered(text: &str) -> Result<String, String> {
    let mut rest = text.chars();
    let first = rest.next().unwrap_or_default();
    let first = if first.len_utf16() == 1 {
        lowered(first)?
    } else {
        first
    };
    Ok(format!("{first}{}", rest.as_str()))
}

/// `text` in lower case: the name that an enum's case has in JSON.
pub fn all_lowered(text: &str) -> Result<String, String> {
    text.chars().map(lowered).collect()
}

fn lowered(c: char) -> Result<char, String> {
    lower(c).ok_or_else(|| format!("the letter {c}, whose lower case in .NET is not known"))
}

/// The type `ty` as it is written, but for parentheses. It is one that [`crate::json()`] knows,
/// and so is made of names, arguments and arrays of one dimension. `full` gives what to write for
/// each name but those that have arguments.
pub fn ty(ty: v11::Type<'_>, full: &dyn Fn(LongIdent) -> LongIdent) -> Result<Type, String> {
    match ty {
        v11::Type::LongIdent(name) => {
            let name = long_ident(whole(name.long_ident(), "a type")?)?;
            Ok(Type::Name(full(name)))
        }
        v11::Type::App(app) => {
            let head = self::ty(whole(app.type_name(), "a type")?, &|head| head)?;
            let Type::Name(head) = head else {
                return Err("type arguments given to what is no name".to_owned());
            };
            let args = app.type_args().into_iter().map(|arg| self::ty(arg, full));
            let args = Vec1::from_vec(args.collect::<Result<_, _>>()?);
            let args = whole(args, "a generic type")?;
            Ok(Type::App { head, args })
        }
        v11::Type::Array(array) => Ok(Type::Array {
            rank: ArrayRank::new(1).expect("a rank"),
            elem: Box::new(self::ty(whole(array.element_type(), "an array")?, full)?),
        }),
        _ => Err("a type of an unknown kind".to_owned()),
    }
}
