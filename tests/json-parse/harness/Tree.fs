/// The syntax tree of an F# file as F#'s own parser reads it, without what two spellings of
/// one program may differ in.
[<RequireQualifiedAccess>]
module Tree

open System
open System.Collections
open FSharp.Compiler.CodeAnalysis
open FSharp.Compiler.Diagnostics
open FSharp.Compiler.Syntax
open FSharp.Compiler.Text
open FSharp.Compiler.Xml
open FSharp.Reflection

/// A tree with nothing left to know of F#'s: a name and what is under it.
type Node = Node of string * Node list

let private checker = FSharpChecker.Create ()

let private leaf (name : string) : Node = Node (name, [])

let private path (names : Ident list) : Node =
    Node ("path", names |> List.map (fun name -> leaf name.idText))

/// Whether a part of this type says only where or how something is written.
///
/// Rule "layout": ranges and what the parser calls trivia (which includes comments, but not doc
/// comments) are left out, and so are the marks for a debugger's steps, which it makes up from the
/// ranges.
let rec private isLayout (ty : Type) : bool =
    ty = typeof<range>
    || ty = typeof<pos>
    || ty.Namespace = "FSharp.Compiler.SyntaxTrivia"
    || ty.Name.StartsWith ("DebugPoint", StringComparison.Ordinal)
    || (ty.IsGenericType && ty.GetGenericArguments () |> Array.forall isLayout)

let rec private stripParens (e : SynExpr) : SynExpr =
    match e with
    | SynExpr.Paren (e, _, _, _) -> stripParens e
    | e -> e

let rec private node (value : obj) : Node =
    match value with
    | null -> leaf "none"
    | :? SynExpr as e -> expr e
    | :? SynType as t -> ty t
    | :? SynPat as p -> pat p
    | :? SynBinding as b -> binding b
    | :? SynLongIdent as names -> path names.LongIdent
    | :? Ident as name -> leaf name.idText
    | :? PreXmlDoc as doc -> doc.ToXmlDoc(false, None).UnprocessedLines |> Array.map leaf |> Array.toList |> docs
    // Rule "extensions": the doc comment of `type R with` is left out. It declares nothing, so F#
    // has nothing to show the comment for, and `borzoi-print` has no place for one.
    | :? SynTypeDefn as SynTypeDefn (info, (SynTypeDefnRepr.ObjectModel (kind = SynTypeDefnKind.Augmentation _) as repr), members, _, _, _) ->
        let (SynComponentInfo (attributes, typars, constraints, names, _, _, access, _)) = info

        Node ("extension", [ node attributes ; node typars ; node constraints ; path names ; node access ; node repr ; node members ])
    // Rule "string kind": `"a"`, `@"a"` and `"""a"""` are one constant.
    | :? SynConst as c ->
        match c with
        | SynConst.String (text, _, _) -> Node ("string", [ leaf text ])
        | c -> generic c
    // Rule "attribute lists": `[<A ; B>]` is `[<A>] [<B>]`.
    | :? (SynAttributeList list) as lists -> lists |> List.collect _.Attributes |> List.map node |> many
    | :? string as text -> leaf text
    | :? IEnumerable as items -> items |> Seq.cast<obj> |> Seq.map node |> Seq.toList |> many
    | value -> generic value

and private many (items : Node list) : Node = Node ("list", items)

and private docs (lines : Node list) : Node = Node ("documentation", lines)

/// The name of the case or the type that `value` is of, and its parts but for those that are
/// layout.
and private generic (value : obj) : Node =
    let ty = value.GetType ()

    let parts (name : string) (fields : Reflection.PropertyInfo[]) (values : obj[]) : Node =
        Array.zip fields values
        |> Array.filter (fun (field, _) -> not (isLayout field.PropertyType))
        |> Array.map (snd >> node)
        |> Array.toList
        |> fun parts -> Node (name, parts)

    if FSharpType.IsUnion ty then
        let case, values = FSharpValue.GetUnionFields (value, ty)
        parts case.Name (case.GetFields ()) values
    elif FSharpType.IsRecord ty then
        parts ty.Name (FSharpType.GetRecordFields ty) (FSharpValue.GetRecordFields value)
    elif FSharpType.IsTuple ty then
        FSharpValue.GetTupleFields value |> Array.map node |> Array.toList |> many
    else
        leaf $"%O{value}"

and private exprs (es : SynExpr list) : Node list = es |> List.map expr

/// Rule "parentheses": one round an expression, a type or a pattern is left out, but where it
/// is an argument that is a tuple or `()`, since `f (a, b)` may give two and `f ((a, b))` gives
/// one.
and private argument (e : SynExpr) : Node =
    match e with
    | SynExpr.Paren (SynExpr.Tuple (false, items, _, _), _, _, _) -> Node ("arguments", exprs items)
    | SynExpr.Const (SynConst.Unit, _) -> Node ("arguments", [])
    | e -> expr e

and private expr (e : SynExpr) : Node =
    match e with
    | SynExpr.Paren _ -> expr (stripParens e)
    | SynExpr.Ident name -> path [ name ]
    | SynExpr.LongIdent (false, names, _, _) -> path names.LongIdent
    // Rule "member of a name": `(a).B` is `a.B`, and `(a.B).C` is `a.B.C`.
    | SynExpr.DotGet (inner, _, names, _) ->
        match expr inner with
        | Node ("path", first) -> Node ("path", first @ (names.LongIdent |> List.map (fun name -> leaf name.idText)))
        | inner ->
            (inner, names.LongIdent)
            ||> List.fold (fun inner name -> Node ("get", [ inner ; leaf name.idText ]))
    // Rule "application": `f(a)` is `f (a)`.
    | SynExpr.App (_, true, op, lhs, _) -> Node ("infix", [ expr op ; expr lhs ])
    | SynExpr.App (_, _, (SynExpr.App (isInfix = true) as f), rhs, _) -> Node ("apply", [ expr f ; expr rhs ])
    | SynExpr.App (_, _, f, x, _) -> Node ("apply", [ expr f ; argument x ])
    // The parser gives a lambda's patterns twice, and once as they are written.
    | SynExpr.Lambda (parsedData = Some (pats, body)) -> Node ("lambda", [ many (pats |> List.map pat) ; expr body ])
    // Rule "sequences": `(a; b); c` is `a; (b; c)`.
    | SynExpr.Sequential _ -> Node ("sequence", statements e)
    | e -> generic e

and private statements (e : SynExpr) : Node list =
    match stripParens e with
    | SynExpr.Sequential (_, _, a, b, _, _) -> statements a @ statements b
    | e -> [ expr e ]

and private ty (t : SynType) : Node =
    match t with
    | SynType.Paren (t, _) -> ty t
    // Rule "generic types": `int list` is `list<int>`.
    | SynType.App (head, _, args, _, _, _, _) -> Node ("generic", ty head :: (args |> List.map ty))
    | t -> generic t

and private pat (p : SynPat) : Node =
    match p with
    | SynPat.Paren (p, _) -> pat p
    | p -> generic p

and private binding (b : SynBinding) : Node =
    match b with
    | SynBinding (access, kind, isInline, isMutable, attributes, doc, data, head, result, body, _, _, _) ->
        let flags =
            match data with
            // The rest of it is worked out by the parser from the head.
            | SynValData (memberFlags = flags) -> flags

        // Rule "result type": `let f x : T = e` is `let f x = (e : T)`. The parser writes the
        // first as the second and says that it was, which is left out for a function; a member's
        // type is its own.
        let result =
            match result with
            | Some (SynBindingReturnInfo (typeName = result)) when flags.IsSome -> Some result
            | _ -> None

        Node (
            "binding",
            [
                node access
                node kind
                node isInline
                node isMutable
                node attributes
                node doc
                node flags
                pat head
                node result
                expr body
            ]
        )

let private parse (text : string) : FSharpParseFileResults =
    // F# takes a file for what its name ends in.
    let file = "File.fs"

    let options =
        { FSharpParsingOptions.Default with
            SourceFiles = [| file |]
        }

    checker.ParseFile (file, SourceText.ofString text, options)
    |> Async.RunSynchronously

let private errors (results : FSharpParseFileResults) : FSharpDiagnostic[] =
    results.Diagnostics
    |> Array.filter (fun d -> d.Severity = FSharpDiagnosticSeverity.Error)

/// Whether the file that is `text` is F# but for its types.
let parses (text : string) : bool = Array.isEmpty (errors (parse text))

/// The sections of the file that is `text`, each the tree of one `namespace`. `name` is for a
/// message.
let sections (name : string) (text : string) : Node list =
    let results = parse text

    match errors results with
    | [||] -> ()
    | errors -> failwith $"%s{name} does not parse: %O{errors.[0]}"

    match results.ParseTree with
    | ParsedInput.ImplFile (ParsedImplFileInput (contents = contents)) -> contents |> List.map node
    | ParsedInput.SigFile _ -> failwith $"%s{name} is a signature"

/// Whether `attributes` has the plugin's mark, `JsonParse`, and if so whether its argument is `true`.
let private mark (attributes : SynAttributes) : bool option =
    let rec isTrue (e : SynExpr) : bool =
        match e with
        | SynExpr.Paren (e, _, _, _) -> isTrue e
        | SynExpr.Const (SynConst.Bool value, _) -> value
        | _ -> false

    attributes
    |> List.collect _.Attributes
    |> List.tryPick (fun attribute ->
        match (List.last attribute.TypeName.LongIdent).idText with
        | "JsonParse"
        | "JsonParseAttribute" -> Some (isTrue attribute.ArgExpr)
        | _ -> None
    )

/// The types and exceptions in the file that is `text` that are marked for the plugin, wherever they
/// are, each with whether its function is to be a member.
let marked (text : string) : (string * bool) list =
    let rec ofDecls (decls : SynModuleDecl list) : (string * bool) list =
        decls
        |> List.collect (fun decl ->
            match decl with
            | SynModuleDecl.Types (types, _) ->
                types
                |> List.choose (fun (SynTypeDefn (typeInfo = SynComponentInfo (attributes = attributes ; longId = name))) ->
                    mark attributes |> Option.map (fun isMember -> (List.last name).idText, isMember)
                )
            | SynModuleDecl.Exception (SynExceptionDefn (exnRepr = SynExceptionDefnRepr (attributes = attributes ; caseName = case)), _) ->
                let (SynUnionCase (ident = SynIdent (name, _))) = case
                mark attributes |> Option.map (fun isMember -> name.idText, isMember) |> Option.toList
            | SynModuleDecl.NestedModule (decls = decls) -> ofDecls decls
            | _ -> []
        )

    match (parse text).ParseTree with
    | ParsedInput.ImplFile (ParsedImplFileInput (contents = contents)) ->
        contents
        |> List.collect (fun (SynModuleOrNamespace (decls = decls)) -> ofDecls decls)
    | ParsedInput.SigFile _ -> []

/// Whether a section binds a function or a member called `name`.
let rec defines (name : string) (Node (kind, under)) : bool =
    let isNamed (Node (head, parts)) : bool =
        head = "LongIdent" && List.contains (path [ Ident (name, Range.range0) ]) parts

    (kind = "binding" && List.exists isNamed under) || List.exists (defines name) under

let rec private first (path : string list) (a : Node) (b : Node) : string option =
    let (Node (nameA, underA)) = a
    let (Node (nameB, underB)) = b
    let place = String.concat "/" (List.rev path)

    if nameA <> nameB then
        Some $"at %s{place}: %A{a} is not %A{b}"
    elif underA.Length <> underB.Length then
        Some $"at %s{place}/%s{nameA}: %i{underA.Length} parts are not %i{underB.Length}: %A{a} is not %A{b}"
    else
        List.zip underA underB
        |> List.indexed
        |> List.tryPick (fun (i, (a, b)) -> first ($"%s{nameA}.%i{i}" :: path) a b)

/// The first place where two files differ, if there is one.
///
/// Rule "order": the sections may be in any order. The plugin has those of one namespace together, and
/// the generator has them in the order of the source.
let difference (a : Node list) (b : Node list) : string option =
    first [] (Node ("file", List.sort a)) (Node ("file", List.sort b))
