/// Files of interfaces that nobody wrote, each of what is in the tables here.
[<RequireQualifiedAccess>]
module DrawMocks

open System

/// The types that a member can name, each with none of its own parameters. The prelude has the last ones.
let private leaves : string list =
    [
        "int"
        "string"
        "bool"
        "char"
        "float"
        "decimal"
        "int64"
        "obj"
        "exn"
        "Guid"
        "System.DateTime"
        "TimeSpan"
        "Uri"
        "CancellationToken"
        "System.Threading.CancellationToken"
        "IDisposable"
        "int<m>"
        "int<m * m>"
        "``int``"
        "Record"
        "Union"
        "Kind"
        "``a type``"
        "Inner.Nested"
        "Box<int>"
    ]

/// The types that are made from another.
let private shapes : string list =
    [
        "%s option"
        "option<%s>"
        "%s list"
        "%s[]"
        "%s array"
        "%s[,]"
        "%s seq"
        "seq<%s>"
        "Task<%s>"
        "%s Async"
        "Dictionary<string, %s>"
        "Map<int, %s>"
        "Result<%s, string>"
        "Box<%s>"
        "System.Collections.Generic.List<%s>"
        "(%s -> int)"
        "(int -> %s -> string)"
        "(int * %s -> unit)"
        "(unit -> %s)"
        "(%s * int)"
    ]

let private units : string list = [ "unit" ; "unit" ; "(unit)" ; "Unit" ; "FSharp.Core.unit" ; "Microsoft.FSharp.Core.Unit" ]

let private memberNames : string list =
    [
        "Get"
        "Count"
        "lower"
        "``a b``"
        "``type``"
        "Été"
        "this"
        "arg_0_0"
        "raise"
        "System"
        "Microsoft"
        "Item"
        "Mock"
        "Dispose"
        "get_It"
        "M1"
        "M2"
        "M3"
    ]

let private interfaceNames : string list =
    [ "IStore" ; "Store" ; "I" ; "Ink" ; "I2" ; "``I b``" ; "IÉté" ; "IIx" ; "``IType``" ; "iPhone" ; "Curried" ]

/// The start of each file, whose namespace is `space`. The mark is not one of its `open`s: the generator's file
/// has those too.
let private prelude (space : string) : string =
    $"namespace %s{space}

open System
open System.Collections.Generic
open System.Threading
open System.Threading.Tasks

[<Measure>]
type m

type Record = {{ A : int ; B : string }}

type Union =
    | First of int
    | Second

type Kind =
    | One = 1
    | Two = 2

type ``a type`` = {{ C : int }}

type Box<'t> = {{ Inside : 't }}

module Inner =
    type Nested = {{ D : int }}
"

/// Makes random choices. A file that is `isPlain` has nothing that the plugin can't read or writes wrongly, which
/// are an argument of a generic type with no name beside others, a result that is a function, and a name of an interface that
/// needs backticks.
type private Chooser (random : Random, isPlain : bool) =
    member _.IsPlain : bool = isPlain
    member _.Chance (percent : int) : bool = random.Next 100 < percent
    member _.Pick (items : 'a list) : 'a = items.[random.Next items.Length]
    member _.Next (below : int) : int = random.Next below

    member this.Some (most : int) (items : 'a list) : 'a list =
        items |> List.sortBy (fun _ -> random.Next ()) |> List.truncate (1 + random.Next most)

/// A type with parameters that are some of `typars`, such as `'a`.
let rec private ty (choose : Chooser) (typars : string list) (depth : int) : string =
    if depth > 0 && choose.Chance 40 then
        (choose.Pick shapes).Replace ("%s", ty choose typars (depth - 1))
    elif not typars.IsEmpty && choose.Chance 40 then
        choose.Pick typars
    else
        choose.Pick leaves

/// One of a method's curried arguments. The names in it start with `a`.
let private group (choose : Chooser) (typars : string list) (mayBeOptional : bool) (a : string) : string =
    let one () : string = ty choose typars 2

    let atom () : string =
        leaves @ typars
        |> List.filter (fun name -> not (choose.IsPlain && name.Contains '<'))
        |> choose.Pick

    match choose.Next 10 with
    | 0
    | 1 -> choose.Pick units
    | 2
    | 3 ->
        // One argument that is a tuple.
        "(" + String.concat " * " [ for _ in 0 .. 1 + choose.Next 2 -> atom () ] + ")"
    | 4
    | 5
    | 6 ->
        let count = 2 + choose.Next 3
        // An optional argument comes after all the others.
        let optional = if mayBeOptional && choose.Chance 40 then 1 + choose.Next count else 0

        [
            for i in 0 .. count - 1 do
                if i >= count - optional then
                    $"?%s{a}%i{i} : %s{one ()}"
                elif choose.Chance 60 then
                    $"%s{a}%i{i} : %s{one ()}"
                elif not choose.IsPlain && choose.Chance 20 then
                    one ()
                elif choose.Chance 10 then
                    choose.Pick units
                else
                    atom ()
        ]
        |> String.concat " * "
    | 7 when mayBeOptional -> $"?%s{a} : %s{one ()}"
    | 8 -> $"%s{a} : %s{one ()}"
    | _ -> one ()

/// A member with the name `name`, which one in `strange` is one that no mock can have.
let private slot (choose : Chooser) (typars : string list) (strange : int) (name : string) : string =
    let start = choose.Pick [ "abstract" ; "abstract" ; "abstract member" ]
    let result = if choose.Chance 20 then choose.Pick units else ty choose typars 2
    let result = if choose.IsPlain && result.StartsWith "(" && result.EndsWith ")" then "int" else result

    if choose.Next strange = 0 then
        choose.Pick
            [
                "abstract Empty : int -> int"
                $"abstract %s{name} : 'z -> int"
                $"abstract %s{name}<'z> : int -> 'z"
                $"abstract %s{name} : struct (int * string) -> int"
                $"abstract %s{name} : {{| A : int |}} -> int"
                $"abstract %s{name} : int -> #seq<int>"
                $"abstract %s{name} : int -> int\n    abstract %s{name} : string -> int"
                $"abstract %s{name} : byref<int> -> int"
                $"abstract %s{name} : int -> ReadOnlySpan<char>"
                $"[<CLIEvent>]\n    abstract %s{name} : IEvent<int>"
                $"static abstract %s{name} : int -> int"
            ]
    elif choose.Chance 30 then
        let getter = choose.Pick [ "" ; "" ; " with get" ]
        $"%s{start} %s{name} : %s{result}%s{getter}"
    else
        let attribute =
            if choose.Chance 10 then
                "[<System.Obsolete \"old\">]\n    "
            else
                ""

        // F# refuses an optional argument of a method with curried ones, and two arguments of one name.
        let curried = choose.Pick [ 0 ; 0 ; 0 ; 1 ; 2 ]
        let names = [ "a" ; "b" ; "c" ]
        let groups = [ for i in 0..curried -> group choose typars (curried = 0) names.[i] ]
        $"%s{attribute}%s{start} %s{name} : " + String.concat " -> " (groups @ [ result ])

/// An interface that is marked, and called `name`. Of its members, one in `strange` is one that no mock can have.
let private interface' (choose : Chooser) (strange : int) (keyword : string) (name : string) : string =
    let mark = choose.Pick [ "[<GenerateMock>]" ; "[<GenerateMock false>]" ; "[<GenerateMock(true)>]" ]
    let mark = mark.Replace ("GenerateMock", "WoofWare.Myriad.Plugins.GenerateMock")
    let access = choose.Pick [ "" ; "" ; "internal " ; "private " ; "public " ]
    let attribute = choose.Pick [ "" ; "" ; "[<Interface>]\n" ; "[<AllowNullLiteral>]\n" ; "[<RequireQualifiedAccess>]\n" ]

    let typars, named =
        match choose.Next 10 with
        | 0
        | 1 -> [ "'a" ], $"%s{name}<'a>"
        | 2 -> [ "'a" ], $"'a %s{name}"
        | 3 -> [ "'a" ; "'b" ], $"%s{name}<'a, 'b>"
        | 4 -> [ "'key" ; "'b2" ], $"('key, 'b2) %s{name}"
        | 5 when choose.Next strange < 3 ->
            choose.Pick
                [
                    [ "'a" ], $"%s{name}<'a when 'a : equality>"
                    [ "'a" ], $"%s{name}<[<EqualityConditionalOn>] 'a>"
                ]
        | _ -> [], name

    let bases =
        match choose.Next 10 with
        | 0 -> [ "IDisposable" ]
        | 1 -> [ "System.IAsyncDisposable" ]
        | 2 -> [ "IAsyncDisposable" ; "System.IDisposable" ]
        | 3 when choose.Next strange = 0 -> [ "IComparable" ]
        | _ -> []

    let members = choose.Some 6 memberNames |> List.map (slot choose typars strange)
    let members = (bases |> List.map (fun name -> "inherit " + name)) @ members
    let keywordAndName = if keyword = "and" then $"and %s{mark} %s{access}%s{named}" else $"%s{mark}\n%s{attribute}type %s{access}%s{named}"

    if choose.Chance 10 && attribute = "" then
        let members = members |> List.map (fun text -> "        " + text.Replace ("\n", "\n    ") + "\n")
        $"\n%s{keywordAndName} =\n    interface\n%s{String.Concat members}    end\n"
    else
        let members = members |> List.map (fun text -> $"    %s{text}\n")
        $"\n%s{keywordAndName} =\n%s{String.Concat members}"

/// The files, of which each has one interface or a few.
let files (count : int) (seed : int) : string list =
    let random = Random seed

    [
        for i in 0 .. count - 1 do
            let choose = Chooser (random, i % 4 <> 0)
            let space = if i % 5 = 0 then $"Drawn%i{i}.``b c``" else $"Drawn%i{i}"
            let names = interfaceNames |> List.filter (fun name -> not (choose.IsPlain && name.Contains ' '))
            let names = choose.Some 3 names

            // `IStore` and `Store` have mocks of one name.
            let names =
                if choose.Chance 90 then
                    List.filter (fun name -> name <> "Store" || not (List.contains "IStore" names)) names
                else
                    names

            let first, others = names.Head, names.Tail
            let others = others |> List.map (interface' choose 40 (choose.Pick [ "type" ; "and" ]))
            let text = prelude space + interface' choose 40 "type" first + String.Concat others

            if choose.Chance 10 then
                // The namespace comes again, and has another `open`.
                $"%s{text}\nnamespace %s{space}\n\nopen System.Text\n\ntype Last = {{ It : StringBuilder }}\n"
            elif choose.Chance 3 then
                $"%s{text}\ntype StoreMock = {{ It : int }}\n"
            else
                text
    ]

/// Members of an interface with the names that .NET and F# give members of a record or of every object.
let private namesOfMembers : string list =
    [
        "Equals"
        "GetHashCode"
        "ToString"
        "GetType"
        "ReferenceEquals"
        "MemberwiseClone"
        "Finalize"
        "CompareTo"
        "Tags"
    ]

/// Files in which a member takes or gives a `T` of the source's own, and the source opens a module with another `T`. F#
/// converts some types to others: the own one is `own` and the other is `other`.
let private converted : string list =
    let withConversion (from : string) : string =
        $"{{ Converted : int }} with static member op_Implicit (x : %s{from}) : T = {{ Converted = 3 }}"

    [
        for own, other in [ "int", "int64" ; "int", "obj" ; "string", "obj" ; "int", withConversion "int" ; withConversion "int", "int" ] do
            for slot in [ "abstract Get : T -> int" ; "abstract Get : int -> T" ; "abstract Get : T" ; "abstract Get : int * ?x : T -> int" ] do
                $"\nmodule Other =\n    type T = %s{other}\n\nopen Other\n\ntype T = %s{own}\n\n[<WoofWare.Myriad.Plugins.GenerateMock>]\ntype IStore =\n    %s{slot}\n"
    ]
    |> List.mapi (fun i text -> $"namespace Converted%i{i}\n%s{text}")

/// Files in which a name has several meanings, so that what the generator gives might be about the wrong one.
let clashing (count : int) (seed : int) : string list =
    let random = Random seed

    [
        yield! converted

        for i in 0 .. count - 1 do
            let choose = Chooser (random, false)
            let space = if choose.Chance 20 then $"Clash%i{i}.Deep" else $"Clash%i{i}"

            // Each declares something that has the name of something that the interface or its mock names.
            let declared (kind : int) : string =
                let isOpened = choose.Pick [ "[<AutoOpen>]\n" ; "" ]
                let name = $"Second%i{kind}"
                let opened = if isOpened = "" && choose.Chance 70 then $"\nopen %s{name}\n" else ""

                let inside : string =
                    choose.Pick
                        [
                            "type IStore = abstract Get : T -> int"
                            "type IStore = abstract Get : int -> int"
                            "type IStore = interface end"
                            "type T = { Other : int }"
                            "type T = int64"
                            "type T = obj"
                            "type Box<'t> = { Another : 't }"
                            "type IDisposable = interface end"
                            "type IDisposable = abstract Dispose : unit -> unit"
                            "type IAsyncDisposable = interface end"
                            "type unit = int"
                            "type Unit = { Unit : int }"
                            "type option<'t> = { Maybe : 't }"
                            "type string = int"
                            "type StoreMock = { It : int }"
                            "module System =\n        type NotImplementedException (x : string) =\n            inherit System.Exception (x)\n"
                            "module System =\n        type IDisposable = interface end\n        type IAsyncDisposable = interface end"
                            "module Microsoft =\n        module FSharp =\n            module Core =\n                type unit = int"
                            "let raise (x : exn) : int = 3"
                            // F# converts an `int` or a `T` to this, where it needs to.
                            "type T = { Converted : int } with static member op_Implicit (x : int) : T = { Converted = x + 1 }"
                            "type string = { Converted : int } with static member op_Implicit (x : int) : string = { Converted = x + 1 }"
                            "module StoreMock =\n        let x = 3"
                            "type Cases =\n        | System\n        | Microsoft\n        | IStore\n        | StoreMock"
                            "module NAMESPACE =\n        type IStore = abstract Get : int -> int"
                            "module Target =\n        type IStore = abstract Get : int -> int\n\n    module NAMESPACE = Target"
                            "module Microsoft =\n        module FSharp =\n            module Core =\n                module Operators =\n                    let raise (x : exn) : 'a = Unchecked.defaultof<'a>"
                        ]

                let inside = inside.Replace ("NAMESPACE", space.Split('.').[0])

                // These would be beside another of the same name.
                let isRepeated =
                    [ "type IStore" ; "type T " ; "type Box" ] |> List.exists inside.StartsWith

                if choose.Chance 50 && not isRepeated && not (inside.StartsWith "let") then
                    "\n" + inside.Replace ("\n    ", "\n") + "\n"
                else
                    $"\n%s{isOpened}module %s{name} =\n    %s{inside}\n%s{opened}"

            let declared (kinds : int list) : string =
                kinds
                |> List.filter (fun _ -> choose.Chance 35)
                |> List.map declared
                |> String.Concat

            let first = if choose.Chance 50 then "\ntype T = { A : int }\n" else "\ntype T = int\n"

            // Another namespace can have one of the same name as this in it.
            let before =
                if choose.Chance 15 then
                    let members = choose.Pick [ "interface end" ; "abstract Get : int -> int" ; "abstract Get : int -> unit" ]
                    $"namespace Outer%i{i}.%s{space}\n\ntype IStore = %s{members}\n\n"
                else
                    ""

            let opened = if before <> "" then $"open Outer%i{i}\n" else ""

            let bases =
                choose.Pick
                    [
                        []
                        []
                        [ "inherit IDisposable" ]
                        [ "inherit System.IDisposable" ]
                        [ "inherit IAsyncDisposable" ]
                    ]

            let slot (name : string) : string =
                let arg = choose.Pick [ "T" ; "int" ; "unit" ; "Unit" ; "UNIT" ; "string" ; "T option" ; "Box<T>" ; "T * b : int" ; "?a : T" ; "obj" ]
                let result = choose.Pick [ "T" ; "int" ; "unit" ; "obj" ; "string" ; "bool" ]
                if choose.Chance 20 then $"abstract %s{name} : %s{result}" else $"abstract %s{name} : %s{arg} -> %s{result}"

            let names = if choose.Chance 40 then choose.Some 2 namesOfMembers else []
            let members = bases @ (List.map slot ("Get" :: names)) |> List.map (fun text -> $"    %s{text}\n")

            let another =
                if choose.Chance 20 then
                    $"\nnamespace %s{space}\n" + declared [ 7 ; 8 ]
                else
                    ""

            $"%s{before}namespace %s{space}\n\nopen System\n%s{opened}\ntype Box<'t> = {{ Inside : 't }}\n"
            + (if choose.Chance 50 then first + declared [ 1 ; 2 ] else declared [ 1 ; 2 ] + first)
            + "\ntype UNIT = { Loud : int }\n"
            + $"\n[<WoofWare.Myriad.Plugins.GenerateMock>]\ntype IStore =\n%s{String.Concat members}"
            + declared [ 3 ; 4 ]
            + another
    ]
