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

let private leafPath (names : string list) : Node = Node ("path", names |> List.map leaf)

/// Rule "names of F#'s": `Microsoft.FSharp.Core.Operators.box` is `box`, and so with others that F# opens by
/// itself.
let private path (names : Ident list) : Node =
    match names |> List.map _.idText with
    | [ "Microsoft" ; "FSharp" ; "Core" ; "Option" ; "None" | "Some" as case ] -> leafPath [ case ]
    | "Microsoft" :: "FSharp" :: "Core" :: ("Operators" | "ExtraTopLevelOperators") :: names
    | "Microsoft" :: "FSharp" :: "Core" :: names -> leafPath names
    | "Microsoft" :: "FSharp" :: "Collections" :: names -> leafPath names
    | names -> leafPath names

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

/// The types that the plugins know by a name that needs an `open`.
let private opened : string list =
    [ "DateOnly" ; "DateTime" ; "DateTimeOffset" ; "Guid" ; "Uri" ; "BigInteger" ; "JsonNode" ]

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
    // Rule "typed": `(field : DateTimeOffset).ToString` is `field.ToString`. The plugin doesn't say the type.
    | SynExpr.DotGet (SynExpr.Paren (expr = SynExpr.Typed (SynExpr.Ident value, t, _)), _, SynLongIdent (id = names), _) when
        ty t = ty (SynType.LongIdent (SynLongIdent ([ Ident ("DateTimeOffset", value.idRange) ], [], [ None ])))
        ->
        path (value :: names)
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
    // Rule "full names": `Guid` is `System.Guid`. The plugin writes a type as the source does, and the
    // generator writes it in full, as its file has no `open`.
    | SynType.LongIdent (SynLongIdent (id = names)) when List.contains (List.last names).idText opened ->
        path [ List.last names ]
    // F#'s own types are among them.
    | SynType.LongIdent (SynLongIdent (id = [ a ; b ; c ; name ])) when
        [ a.idText ; b.idText ; c.idText ] = [ "Microsoft" ; "FSharp" ; "Core" ]
        ->
        generic (SynType.LongIdent (SynLongIdent ([ name ], [], [ None ])))
    // Rule "generic types": `int list` is `list<int>`.
    | SynType.App (head, _, args, _, _, _, _) -> Node ("generic", ty head :: (args |> List.map ty))
    | t -> generic t

and private pat (p : SynPat) : Node =
    match p with
    | SynPat.Paren (p, _) -> pat p
    // A name on its own is one kind of pattern, and a path is another.
    | SynPat.Named (SynIdent (name, _), false, None, _) -> Node ("name", [ path [ name ] ])
    | SynPat.LongIdent (SynLongIdent (id = names), None, None, SynArgPats.Pats [], None, _) ->
        Node ("name", [ path names ])
    // Rule "unit": a parameter that is said to be F#'s `unit` is one of which nothing is said.
    | SynPat.Typed (p, t, _) when ty t = Node ("LongIdent", [ leafPath [ "Unit" ] ]) ->
        pat p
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

    // Rule "opens": the `open`s are left out. The plugin `JsonSerialize` copies those of the source.
    let withoutOpens (Node (name, parts) : Node) : Node =
        let isOpen (Node (kind, _)) : bool = kind = "Open"

        parts
        |> List.map (fun part ->
            match part with
            | Node ("list", decls) -> many (List.filter (isOpen >> not) decls)
            | part -> part
        )
        |> fun parts -> Node (name, parts)

    match results.ParseTree with
    | ParsedInput.ImplFile (ParsedImplFileInput (contents = contents)) -> contents |> List.map (node >> withoutOpens)
    | ParsedInput.SigFile _ -> failwith $"%s{name} is a signature"

/// Whether `attributes` has the plugin's mark, `name`, and if so the argument of that, if it is `true` or
/// `false`.
let private mark (name : string) (attributes : SynAttributes) : bool option option =
    let rec value (e : SynExpr) : bool option =
        match e with
        | SynExpr.Paren (e, _, _, _) -> value e
        | SynExpr.Const (SynConst.Bool value, _) -> Some value
        | _ -> None

    attributes
    |> List.collect _.Attributes
    |> List.tryPick (fun attribute ->
        let written = (List.last attribute.TypeName.LongIdent).idText

        if written = name || written = name + "Attribute" then
            Some (value attribute.ArgExpr)
        else
            None
    )

/// The types and exceptions in the file that is `text` that have the mark `name`, wherever they
/// are, each with the argument of the mark. If there are several of one name, it is the full name
/// that is given.
let marked (name : string) (text : string) : (string * bool option) list =
    let rec ofDecls (place : string list) (decls : SynModuleDecl list) : (string list * string * bool option option) list =
        decls
        |> List.collect (fun decl ->
            match decl with
            | SynModuleDecl.Types (types, _) ->
                types
                |> List.filter (fun (SynTypeDefn (typeRepr = repr)) ->
                    match repr with
                    | SynTypeDefnRepr.ObjectModel (SynTypeDefnKind.Augmentation _, _, _) -> false
                    | _ -> true
                )
                |> List.map (fun (SynTypeDefn (typeInfo = SynComponentInfo (attributes = attributes ; longId = path))) ->
                    place, (List.last path).idText, mark name attributes
                )
            | SynModuleDecl.Exception (SynExceptionDefn (exnRepr = SynExceptionDefnRepr (attributes = attributes ; caseName = case)), _) ->
                let (SynUnionCase (ident = SynIdent (case, _))) = case
                [ place, case.idText, mark name attributes ]
            | SynModuleDecl.NestedModule (moduleInfo = SynComponentInfo (longId = path) ; decls = decls) ->
                ofDecls (place @ (path |> List.map (fun (word : Ident) -> word.idText))) decls
            | _ -> []
        )

    match (parse text).ParseTree with
    | ParsedInput.ImplFile (ParsedImplFileInput (contents = contents)) ->
        let all =
            contents
            |> List.collect (fun (SynModuleOrNamespace (longId = path ; decls = decls)) -> ofDecls ((path |> List.map (fun (word : Ident) -> word.idText))) decls)

        all
        |> List.choose (fun (place, name, mark) ->
            let isOnly = all |> List.filter (fun (_, other, _) -> other = name) |> List.length = 1
            let name = if isOnly then name else String.concat "." (place @ [ name ])
            mark |> Option.map (fun argument -> name, argument)
        )
    | ParsedInput.SigFile _ -> []

/// The strings that the file that is `text` has as constants in its modules, each by its module and name.
let constants (text : string) : Map<string * string, string> =
    let rec value (e : SynExpr) : string option =
        match e with
        | SynExpr.Const (SynConst.String (text, _, _), _) -> Some text
        | SynExpr.Paren (e, _, _, _) -> value e
        | _ -> None

    let rec ofDecls (place : string) (decls : SynModuleDecl list) : ((string * string) * string) list =
        decls
        |> List.collect (fun decl ->
            match decl with
            | SynModuleDecl.NestedModule (moduleInfo = SynComponentInfo (longId = name) ; decls = decls) ->
                ofDecls (List.last name).idText decls
            | SynModuleDecl.Let (_, bindings, _) ->
                bindings
                |> List.choose (fun (SynBinding (headPat = head ; expr = e)) ->
                    match head, value e with
                    // F# reads a name that starts with a capital letter as a path.
                    | SynPat.Named (ident = SynIdent (name, _)), Some value
                    | SynPat.LongIdent (longDotId = SynLongIdent (id = [ name ])), Some value ->
                        Some ((place, name.idText), value)
                    | _ -> None
                )
            | _ -> []
        )

    match (parse text).ParseTree with
    | ParsedInput.ImplFile (ParsedImplFileInput (contents = contents)) ->
        contents
        |> List.collect (fun (SynModuleOrNamespace (decls = decls)) -> ofDecls "" decls)
        |> Map.ofList
    | ParsedInput.SigFile _ -> Map.empty

/// Rule "constants": where a name is one of `constants`, or strings are added, given a type, or chosen by
/// `true` or `false`, the result is a string. The generator of serializers works that out, and the plugin
/// leaves it to F#.
let rec withConstants (constants : Map<string * string, string>) (Node (kind, parts)) : Node =
    let text (s : string) : Node = Node ("Const", [ Node ("string", [ leaf s ]) ])

    match Node (kind, List.map (withConstants constants) parts) with
    | Node ("path", [ Node (place, []) ; Node (name, []) ]) as node ->
        constants
        |> Map.tryFind (place, name)
        |> Option.map text
        |> Option.defaultValue node
    | Node ("apply",
            [ Node ("infix", [ Node ("path", [ Node ("op_Addition", []) ]) ; Node ("Const", [ Node ("string", [ Node (a, []) ]) ]) ])
              Node ("Const", [ Node ("string", [ Node (b, []) ]) ]) ]) -> text (a + b)
    | Node ("Typed", [ Node ("Const", [ Node ("string", _) ]) as text ; _ ]) -> text
    | Node ("IfThenElse", Node ("Const", [ Node ("Bool", [ Node (choice, []) ]) ]) :: ifTrue :: Node ("Some", [ ifFalse ]) :: _) ->
        if choice = "True" then ifTrue else ifFalse
    | node -> node

/// The name that `node.Add ("name", value)` gives, if this is that.
let private field (node : Node) : string option =
    match node with
    | Node ("apply", [ _ ; Node ("arguments", [ Node ("Const", [ Node ("string", [ Node (name, []) ]) ]) ; _ ]) ]) -> Some name
    | _ -> None

/// The name that `node.Add ("type", JsonValue.Create "name")` gives a case, if this has that in it.
let rec private case (Node (kind, parts)) : string option =
    match kind, parts with
    | "apply",
      [ _
        Node ("arguments",
              [ Node ("Const", [ Node ("string", [ Node ("type", []) ]) ])
                Node ("apply", [ _ ; Node ("Const", [ Node ("string", [ Node (name, []) ]) ]) ]) ]) ] -> Some name
    | _ -> List.tryPick case parts

/// Whether what a serializer writes has two things of one name: two fields of an object, or two cases of a
/// union. The names in it are to be strings, as `withConstants` makes them.
let rec hasTwoOfOneName (Node (kind, parts)) : bool =
    let isRepeated (all : 'a list) : bool = List.distinct all <> all

    let here =
        match kind with
        | "sequence" ->
            parts
            |> List.choose (fun part ->
                match part with
                | Node ("apply", add :: _) -> field part |> Option.map (fun name -> add, name)
                | _ -> None
            )
            |> isRepeated
        | "Match" ->
            parts
            |> List.collect (fun (Node (_, clauses)) -> clauses)
            |> List.filter (fun (Node (kind, _)) -> kind = "SynMatchClause")
            |> List.choose case
            |> isRepeated
        | _ -> false

    here || List.exists hasTwoOfOneName parts

/// The names that each function `toJsonNode` in the file that is `text` gives the fields of a record, or the
/// cases of a union, by the line that it is on.
let written (text : string) : Map<int, string list> =
    let rec functions (decls : SynModuleDecl list) : SynBinding list =
        decls
        |> List.collect (fun decl ->
            match decl with
            | SynModuleDecl.NestedModule (decls = decls) -> functions decls
            | SynModuleDecl.Let (_, bindings, _) -> bindings
            | SynModuleDecl.Types (types, _) ->
                types
                |> List.collect (fun (SynTypeDefn (members = members)) -> members)
                |> List.choose (fun it ->
                    match it with
                    | SynMemberDefn.Member (binding, _) -> Some binding
                    | _ -> None
                )
            | _ -> []
        )

    // The first `do` fills the object that is for a record, and the first `match` is on a union or an enum.
    let rec names (Node (kind, parts)) : string list option =
        match kind, parts with
        | "Do", [ Node ("sequence", statements) ] -> Some (List.choose field statements)
        | "Do", [ statement ] -> Some (List.choose field [ statement ])
        | "Match", _ ->
            parts
            |> List.collect (fun (Node (_, clauses)) -> clauses)
            |> List.filter (fun (Node (kind, _)) -> kind = "SynMatchClause")
            |> List.choose case
            |> Some
        | _ -> List.tryPick names parts

    match (parse text).ParseTree with
    | ParsedInput.ImplFile (ParsedImplFileInput (contents = contents)) ->
        contents
        |> List.collect (fun (SynModuleOrNamespace (decls = decls)) -> functions decls)
        |> List.map (fun (SynBinding (headPat = head) as b) ->
            head.Range.StartLine, binding b |> names |> Option.defaultValue []
        )
        |> Map.ofList
    | ParsedInput.SigFile _ -> Map.empty

/// Whether a section binds a function or a member called `name`.
let rec defines (name : string) (Node (kind, under)) : bool =
    let isNamed (Node (head, parts)) : bool =
        head = "LongIdent" && List.contains (path [ Ident (name, Range.range0) ]) parts

    (kind = "binding" && List.exists isNamed under) || List.exists (defines name) under

/// The tree of a section that has a mock, without what the plugin and the generator write in two ways.
///
/// Rule "public": a type that is said to be `public` is one of which nothing is said.
///
/// Rule "type parameters": `type 'a T` is `type T<'a>`.
///
/// Rule "types": the types that a member of an interface says are left out. F# compares them with the interface's.
///
/// Rule "interface": the interface `I` that a type in the namespace `N` implements is `N.I`, and
/// `IDisposable` is `System.IDisposable`.
let asMock (section : Node) : Node =
    let rec withoutPrefix (prefix : Node list) (names : Node list) : Node list =
        match prefix, names with
        | _, [ _ ] -> names
        | _, [ Node ("System", []) ; Node (("IDisposable" | "IAsyncDisposable"), []) as name ] -> [ name ]
        | a :: prefix, b :: names when a = b -> withoutPrefix prefix names
        | _ -> names

    let rec withoutTypes (Node (kind, parts)) : Node =
        match kind, List.map withoutTypes parts with
        | "Typed", [ pat ; _ ] -> pat
        | "binding", parts ->
            // The type of the result comes before the body, which is the last.
            Node (kind, parts |> List.mapi (fun i part -> if i = parts.Length - 2 then leaf "none" else part))
        | _, parts -> Node (kind, parts)

    let rec inside (space : Node list) (Node (kind, parts)) : Node =
        let parts = List.map (inside space) parts

        match kind, parts with
        | "SynComponentInfo", [ attributes ; typars ; constraints ; name ; doc ; _ ; access ] ->
            // What is left out is whether the type parameters come after the name.
            let access = if access = Node ("Some", [ leaf "Public" ]) then leaf "none" else access
            Node (kind, [ attributes ; typars ; constraints ; name ; doc ; access ])
        | "SinglePrefix", [ typar ] -> Node ("PostfixList", [ many [ typar ] ; many [] ])
        | "PrefixList", [ typars ] -> Node ("PostfixList", [ typars ; many [] ])
        | "Interface", ty :: members ->
            let ty =
                match ty with
                | Node ("LongIdent", [ Node ("path", names) ]) -> Node ("LongIdent", [ Node ("path", withoutPrefix space names) ])
                | Node ("generic", Node ("LongIdent", [ Node ("path", names) ]) :: args) ->
                    Node ("generic", Node ("LongIdent", [ Node ("path", withoutPrefix space names) ]) :: args)
                | ty -> ty

            Node (kind, ty :: List.map withoutTypes members)
        | _ -> Node (kind, parts)

    match section with
    | Node ("SynModuleOrNamespace", Node ("list", space) :: _) -> inside space section
    | section -> inside [] section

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
