//! The expressions that generated functions are made of. A name here is one of the generator's
//! own, but where it is an argument.

use borzoi_print::names::{Ident, InfixOperator, LongIdent, Operator};
use borzoi_print::tree::{
    Args, Binding, BindingHead, Const, Expr, LetBindings, LinearPat, LocalBindings, MatchClause,
    Params, Pat, Type, TypeAppHead,
};
use borzoi_print::vec::{Vec1, Vec2};
use borzoi_print::version::V4_6;

/// The version of F# that the generated file needs, which is the earliest there is.
pub type V = V4_6;

pub type E = Expr<V>;

/// `text`, one of this generator's own names.
pub fn name(text: &str) -> Ident {
    Ident::new(text).expect("a name")
}

/// `text`, a path of this generator's own names.
pub fn path(text: &str) -> LongIdent {
    LongIdent(Vec1::from_vec(text.split('.').map(name).collect()).expect("a name or more"))
}

/// `text` as an expression, `a.B.C`.
pub fn var(text: &str) -> E {
    Expr::Name(path(text))
}

pub fn string(text: impl Into<String>) -> E {
    Expr::Const(Const::String(text.into()))
}

pub fn unit() -> E {
    Expr::Const(Const::Unit)
}

/// `func arg`
pub fn apply(func: E, arg: E) -> E {
    Expr::App {
        func: Box::new(func),
        arg: Box::new(arg),
    }
}

/// `func ()`
pub fn call(func: E) -> E {
    Expr::MethodApp {
        func: Box::new(func),
        args: Args::Empty,
    }
}

/// `func (first, second, …)`
pub fn call_with(func: E, args: Vec2<E>) -> E {
    Expr::MethodApp {
        func: Box::new(func),
        args: Args::Positional(args),
    }
}

/// `of.method<ty> ()`
pub fn call_generic(of: E, method: &str, ty: Type) -> E {
    call(Expr::TypeApp {
        head: TypeAppHead::Member {
            expr: Box::new(of),
            name: name(method),
        },
        args: Vec1::new(ty, Vec::new()),
    })
}

/// `func<ty, …>`
pub fn at(func: &str, args: Vec1<Type>) -> E {
    Expr::TypeApp {
        head: TypeAppHead::Name(path(func)),
        args,
    }
}

/// .NET's invariant culture. JSON is the same in every culture, so what reads or writes it has to say so.
pub fn invariant_culture() -> E {
    var("System.Globalization.CultureInfo.InvariantCulture")
}

/// `lhs op rhs`
pub fn infix(lhs: E, op: &str, rhs: E) -> E {
    let op = Operator::new(op).ok().and_then(InfixOperator::new);
    Expr::Infix {
        op: op.expect("an infix operator"),
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    }
}

/// `value |> func`
pub fn pipe(value: E, func: E) -> E {
    infix(value, "|>", func)
}

/// `if cond then a else b`
pub fn if_else(cond: E, then_branch: E, else_branch: E) -> E {
    Expr::IfThenElse {
        cond: Box::new(cond),
        then_branch: Box::new(then_branch),
        else_branch: Some(Box::new(else_branch)),
    }
}

/// `let local = value in body`
pub fn let_in(local: &str, value: E, body: E) -> E {
    let head = BindingHead::Name {
        is_mutable: false,
        access: None,
        name: borzoi_print::names::ValueName::Ident(name(local)),
    };
    let binding = Binding::new(Vec::new(), false, head, value).expect("a name is bound");
    let bindings = LocalBindings::new(LetBindings::NonRec(Box::new(binding)));
    Expr::LetIn {
        bindings: bindings.expect("a plain binding"),
        body: Box::new(body),
    }
}

/// `fun param -> body`
pub fn lambda(param: &str, body: E) -> E {
    let params = Params::new(Vec1::new(Pat::Name(path(param)), Vec::new()));
    Expr::Lambda {
        params: params.expect("one name"),
        body: Box::new(body),
    }
}

/// `case arg`, a pattern.
pub fn case(case: &str, arg: Pat<V>) -> Pat<V> {
    Pat::Ctor {
        name: path(case),
        exprs: Vec::new(),
        last: Box::new(arg),
    }
}

/// `| pat -> result`
pub fn clause(pat: Pat<V>, result: E) -> MatchClause<V> {
    MatchClause {
        pat: linear(pat),
        guard: None,
        result,
    }
}

/// A pattern of this generator's own, which binds each of its names once.
pub fn linear(pat: Pat<V>) -> LinearPat<V> {
    LinearPat::new(pat).expect("a pattern that binds each name once")
}

/// `match scrutinee with first rest…`
pub fn match_with(scrutinee: E, first: MatchClause<V>, rest: Vec<MatchClause<V>>) -> E {
    Expr::Match {
        scrutinee: Box::new(scrutinee),
        clauses: Vec1::new(first, rest),
    }
}

/// `match local with null -> raise (System.ArgumentNullException ("local", message)) | local -> body`
pub fn not_null(local: &str, message: String, body: E) -> E {
    let error = call_with(
        var("System.ArgumentNullException"),
        Vec2::new(string(local), string(message), Vec::new()),
    );
    match_with(
        var(local),
        clause(
            Pat::Null,
            apply(var("Microsoft.FSharp.Core.Operators.raise"), error),
        ),
        vec![clause(Pat::Name(path(local)), body)],
    )
}
