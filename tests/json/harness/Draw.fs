/// Files of types that nobody wrote, each of what is in the tables here.
[<RequireQualifiedAccess>]
module Draw

open System
open System.Text.RegularExpressions

/// Every name that the plugin has a rule for, in each of its spellings, that is a type with no
/// `null`. `true` is a value type's, which `Nullable` takes.
let private leaves : (string * bool) list =
    [
        for number in
            [
                "float32"
                "single"
                "float"
                "double"
                "byte"
                "uint8"
                "sbyte"
                "int8"
                "int16"
                "int"
                "int32"
                "int64"
                "uint16"
                "uint"
                "uint32"
                "uint64"
            ] do
            number, true
            number + "<m>", true
        "decimal", true
        "bool", true
        "char", true
        "string", false
        "``int``", true
        "unit", false
        "FSharp.Core.unit", false
        "Core.Unit", false
        for value in [ "DateOnly" ; "DateTime" ; "DateTimeOffset" ; "Guid" ; "Numerics.BigInteger" ] do
            value, true
            "System." + value, true
        "bigint", true
        "Uri", false
        "System.Uri", false
        "JsonNode", false
        "Json.Nodes.JsonNode", false
        "System.Text.Json.Nodes.JsonNode", false
        "Record", false
        "Union", false
        "Kind", true
        "``a type``", false
        // Types that the plugin has a word for in a message and no way to read: these are the
        // prelude's own, but for one that is extended there.
        "Stream", false
        "FileInfo", false
        "System.TimeSpan", true
        "Hand.Made", false
    ]

let private options : string list = [ "%s option" ; "option<%s>" ; "Option<%s>" ]
let private nullables : string list = [ "%s Nullable" ; "Nullable<%s>" ; "System.Nullable<%s>" ]
let private sequences : string list = [ "%s list" ; "list<%s>" ; "%s array" ; "%s[]" ; "array<%s>" ]

let private dictionaries : string list =
    [
        for name in [ "Dictionary" ; "IDictionary" ; "IReadOnlyDictionary" ] do
            for path in [ "" ; "Generic." ; "Collections.Generic." ; "System.Collections.Generic." ] do
                for key in [ "string" ; "Uri" ; "System.Uri" ] do
                    $"%s{path}%s{name}<%s{key}, %%s>"
        "Map<string, %s>"
    ]

/// Whether a type or a shape is one that needs no `open`. The plugin writes the type of the values
/// of an extension data's dictionary as it is in the source, in a file that has none.
let private isWhole (written : string) : bool =
    let opened =
        Regex
            @"(?<![\w.])(DateOnly|DateTime|DateTimeOffset|Guid|Uri|JsonNode|Json|Numerics|Generic|Collections|Dictionary|IDictionary|IReadOnlyDictionary|Nullable)\b"

    not (opened.IsMatch written)

let private fill (shape : string) (inner : string) : string = shape.Replace ("%s", inner)

let private propertyNames : string list =
    [
        ""
        ""
        ""
        "[<JsonPropertyName \"a-name\">]"
        "[<JsonPropertyName(\"a name\")>]"
        "[<System.Text.Json.Serialization.JsonPropertyName \"full\">]"
        "[<JsonPropertyName \"a\\\"b\">]"
        "[<JsonPropertyName \"\\u00e9 \\x41\">]"
        "[<JsonPropertyName @\"c\\d\">]"
        "[<JsonPropertyName \"\"\"three\\\"\"\">]"
        "[<JsonPropertyName \"%s {0} 'x' é\">]"
        "[<JsonPropertyName(Names.first)>]"
        "[<JsonPropertyName(Names.``the second``)>]"
        "[<JsonPropertyName((\"a\" + Names.first))>]"
        "[<JsonPropertyNameAttribute \"with a suffix\">]"
        "[<System.Text.Json.Serialization.JsonPropertyNameAttribute(\"full, with a suffix\")>]"
        "[<JsonPropertyName(\"typed\" : string)>]"
        "[<JsonPropertyName(Names.first + (\"b\\\\c\" : string))>]"
        "[<JsonPropertyName(if true then \"x\\\\y\" else \"z\")>]"
        "[<JsonPropertyName(if false then \"x\" else (\"y\" + Names.first))>]"
        "[<JsonPropertyName $\"100%% {{a\\\\b}}\">]"
        "[<JsonPropertyName($@\"{{\"\"%%\\\")>]"
        "[<JsonPropertyName($\"\"\"a\"b%%\\\"\"\")>]"
        "[<JsonRequired>]"
        "[<JsonRequired ; JsonPropertyName \"beside\">]"
        "[<JsonPropertyName \"\">]"
        // One that is not the attribute, and ends as it does.
        "[<MyJsonPropertyName \"mine\">]"
        "[<MyJsonPropertyName \"mine\"; JsonPropertyName \"not mine\">]"
    ]

/// A string literal of any kind that an ordinary program might have, and some that none would.
let private literal (random : Random) : string =
    let pick (items : string list) : string = items.[random.Next items.Length]
    let text (parts : string list) : string = String.concat "" [ for _ in 1 .. random.Next 6 -> pick parts ]
    let plain = [ "a" ; "n" ; "x4" ; "065" ; " " ; "é" ; "Ж" ; "😀" ; "%" ; "{" ; "}" ; "'" ; "/" ]

    let escapes =
        [
            for c in "\\\"'abfnrtv" do
                $"\\%c{c}"
            // These start no escape, so F# keeps the backslash.
            "\\c"
            "\\0"
            "\\u12"
            "\\x4"
            "\\u000a"
            "\\u00e9"
            "\\x41"
            "\\065"
            "\\233"
            "\\000"
            "\\ud83d\\ude00"
            "\\U0001F600"
            "\\\n      "
        ]

    match random.Next 3 with
    | 0 -> "\"" + text (plain @ escapes @ escapes) + "\""
    | 1 -> "@\"" + text (plain @ [ "\\" ; "\"\"" ; "\\n" ; "\n" ]) + "\""
    // It can't end in a quotation mark, or have three together.
    | _ -> "\"\"\"" + text (plain @ [ "\\" ; "\"b" ; "\\n" ; "\n" ; "\"\"c" ]) + "\"\"\""

let private handlings : string list =
    [
        ""
        ""
        ""
        "[<JsonNumberHandling(JsonNumberHandling.AllowReadingFromString)>]"
        "[<JsonNumberHandling(System.Text.Json.Serialization.JsonNumberHandling.AllowReadingFromString)>]"
        "[<JsonNumberHandling(Serialization.JsonNumberHandling.Strict)>]"
        "[<JsonNumberHandling(Json.Serialization.JsonNumberHandling.WriteAsString)>]"
        "[<JsonNumberHandling(System.Text.Json.Serialization.JsonNumberHandling.AllowReadingFromString ||| System.Text.Json.Serialization.JsonNumberHandling.WriteAsString)>]"
        "[<JsonNumberHandlingAttribute(JsonNumberHandling.AllowReadingFromString)>]"
        "[<JsonNumberHandlingAttribute(JsonNumberHandling.Strict)>]"
        "[<MyJsonNumberHandling \"a\"; JsonNumberHandling(JsonNumberHandling.Strict)>]"
        "[<MyJsonNumberHandling(System.Text.Json.Serialization.JsonNumberHandling.Strict ||| System.Text.Json.Serialization.JsonNumberHandling.WriteAsString) ; JsonNumberHandling(JsonNumberHandling.Strict)>]"
    ]

/// The attributes of a number that a file for `plugin` has. The generator of serializers refuses all of .NET's,
/// so there are few, with others that it refuses.
let private handlingsFor (plugin : Plugin.Plugin) : string list =
    match plugin with
    | Plugin.JsonParse -> handlings
    | Plugin.JsonSerialize ->
        List.replicate 60 ""
        @ [
            handlings.[3]
            handlings.[5]
            "[<JsonIgnore>]"
            "[<JsonConverter(typeof<JsonStringEnumConverter>)>]"
            "[<MyJsonNumberHandling \"a\">]"
            "[<MyJsonNumberHandling \"a\">]"
        ]

let private fieldNames : string list =
    [
        "A"
        "b"
        "Cd"
        "URL"
        "_e"
        "X1"
        "Été"
        "Ωmega"
        "Жук"
        "``type``"
        "``a b``"
        "``it's``"
        "``Quoted``"
        "node"
        "``Mixed Case``"
        "params"
        "Key"
    ]

let private marks (extension : bool) : string list =
    if extension then
        [ "[<JsonParse true>]" ; "[<JsonParse(true)>]" ; "[<WoofWare.Myriad.Plugins.JsonParseAttribute true>]" ]
    else
        [
            "[<JsonParse>]"
            "[<JsonParse()>]"
            "[<JsonParse false>]"
            "[<JsonParseAttribute>]"
            "[<Obsolete(\"x\") ; WoofWare.Myriad.Plugins.JsonParse((false))>]"
        ]

/// What each drawn file starts with: the opens, what the types name, and a type of each kind
/// that has a `jsonParse`.
let private prelude (space : string) : string =
    $"""namespace %s{space}

#nowarn "44"

open System
open System.Collections
open System.Collections.Generic
open System.Text
open System.Text.Json
open System.Text.Json.Nodes
open System.Text.Json.Serialization
open WoofWare.Myriad.Plugins

[<Measure>]
type m

type MyJsonPropertyNameAttribute (_name : string) =
    inherit Attribute ()

type MyJsonNumberHandlingAttribute (_value : obj) =
    inherit Attribute ()

module Names =
    [<Literal>]
    let first = "the first"

    [<Literal>]
    let ``the second`` = "the second"

module Hand =
    type Made =
        | ByHand
        static member jsonParse (_ : JsonNode) : Made = ByHand

[<AutoOpen>]
module TimeSpans =
    type System.TimeSpan with
        static member jsonParse (_ : JsonNode) : System.TimeSpan = System.TimeSpan.Zero

[<JsonParse true>]
type Record = {{ Of : int }}

[<JsonParse>]
type Union =
    | One
    | Two of it : string

[<JsonParse true>]
type Kind =
    | P = 0
    | Q = 1

[<JsonParse>]
type ``a type`` = {{ ``a field`` : int }}

[<JsonParse>]
type Stream = {{ Bytes : byte[] }}

[<JsonParse true>]
type FileInfo = {{ Length : int64 }}
"""

let private record (mark : string) (name : string) (fields : (string * string * string) list) : string =
    let fields =
        fields
        |> List.map (fun (attributes, field, ty) ->
            if attributes = "" then
                $"        %s{field} : %s{ty}\n"
            else
                $"        %s{attributes}\n        %s{field} : %s{ty}\n"
        )
        |> String.concat ""

    $"\n%s{mark}\ntype %s{name} =\n    {{\n%s{fields}    }}\n"

/// Every type of the tables in every shape of one level, with and without a number's handling.
let private every (plugin : Plugin.Plugin) (space : int -> string) : string list =
    [
        "%s", (fun _ -> true)
        for shape in options do
            shape, (fun _ -> true)
        for shape in nullables do
            shape, id
        for shape in sequences do
            shape, (fun _ -> true)
        for shape in dictionaries do
            shape, (fun _ -> true)
        for shape in sequences do
            fill shape options.[0], (fun _ -> true)
            fill shape nullables.[2], id
        // Each dictionary of each key, in one spelling, of values that may be missing.
        for shape in dictionaries do
            if shape.StartsWith ("System.", StringComparison.Ordinal) || shape.StartsWith ("Map", StringComparison.Ordinal) then
                fill shape options.[0], (fun _ -> true)
                fill shape nullables.[2], id
    ]
    |> List.collect (fun shape ->
        match plugin with
        | Plugin.JsonParse -> [ shape, "" ; shape, handlings.[3] ]
        | Plugin.JsonSerialize -> [ shape, "" ]
    )
    |> List.mapi (fun i ((shape, takes), handling) ->
        let fields =
            leaves
            |> List.filter (snd >> takes)
            |> List.mapi (fun i (leaf, _) -> handling, $"F%i{i}", fill shape leaf)

        prelude (space i) + record "[<JsonParse>]" "R" fields
    )

/// A file of what `random` chooses.
let private drawn (plugin : Plugin.Plugin) (random : Random) (space : string) : string =
    let pick (items : 'a list) : 'a = items.[random.Next items.Length]
    let chance (percent : int) : bool = random.Next 100 < percent

    /// Some of `items`, each once, in some order.
    let some (atMost : int) (items : 'a list) : 'a list =
        let count = 1 + random.Next atMost

        items
        |> List.map (fun item -> random.Next (), item)
        |> List.sortBy fst
        |> List.map snd
        |> List.truncate count

    let rec ty (depth : int) : string =
        if depth = 0 || chance 25 then
            fst (pick leaves)
        else
            let isDictionary = chance 50
            let shape = pick (if isDictionary then dictionaries else sequences)

            let inner =
                if chance 35 then
                    if chance 50 then
                        fill (pick options) (ty (depth - 1))
                    else
                        fill (pick nullables) (leaves |> List.filter snd |> pick |> fst)
                else
                    ty (depth - 1)

            fill shape inner

    let fieldType () : string =
        match random.Next 10 with
        | 0
        | 1
        | 2 -> fill (pick options) (ty 2)
        | 3 ->
            let value = leaves |> List.filter snd |> pick |> fst
            fill (pick nullables) value
        | _ -> ty 3

    let rec wholeType () : string =
        let ty = fieldType ()
        if isWhole ty then ty else wholeType ()

    let propertyName () : string =
        if chance 30 then
            $"[<JsonPropertyName(%s{literal random})>]"
        else
            pick propertyNames

    let attributes () : string =
        [ propertyName () ; pick (handlingsFor plugin) ]
        |> List.filter (fun attribute -> attribute <> "")
        |> String.concat " "

    let extension = chance 50

    let mark =
        (if plugin = Plugin.JsonSerialize && chance 4 then
             "[<JsonConverter(typeof<JsonStringEnumConverter>)>]\n"
         else
             "")
        + (if chance 20 then "[<CompiledName \"Other\">]\n" else "") + pick (marks extension)

    let name = pick [ "R" ; "``type``" ; "Aé" ; "``R2``" ; "r" ]
    let name = if chance 10 then "``b c``" else name
    let access = pick [ "" ; "" ; "" ; "internal " ; "private " ; "public " ]

    let body =
        match random.Next 10 with
        | 0
        | 1 ->
            // What `JsonParse` writes is for an `int32` alone, and so are both generators.
            let suffix = if chance 5 then pick [ "y" ; "L" ; "u" ] else ""
            let suffix = if plugin = Plugin.JsonParse then suffix else ""

            let cases =
                some 5 [ "A" ; "bc" ; "``C d``" ; "ÉTÉ" ; "Fg" ; "ЖУК" ; "``to``" ]
                |> List.mapi (fun i case ->
                    let value =
                        if suffix <> "" then
                            $"%i{i}%s{suffix}"
                        else
                            pick
                                [
                                    $"%i{i}"
                                    $"0x%x{i}"
                                    $"-%i{i + 100}"
                                    $"%i{i + 2}00_0"
                                    $"0b1%i{i % 2}000%i{i / 2}l"
                                    $"0o7%i{i}"
                                ]

                    let attribute =
                        if plugin = Plugin.JsonSerialize && chance 2 then
                            pick [ "[<JsonIgnore>] " ; "[<JsonConverter(typeof<JsonStringEnumConverter>)>] " ]
                        else
                            ""

                    $"    | %s{attribute}%s{case} = %s{value}\n"
                )
                |> String.concat ""

            $"\n%s{mark}\ntype %s{access}%s{name} =\n%s{cases}"
        | 2
        | 3
        | 4 ->
            let cases =
                some 5 [ "A" ; "Bc" ; "``C d``" ; "Été" ; "Fg" ; "ЖУК" ; "Node" ]
                |> List.map (fun case ->
                    let fields =
                        if chance 30 then
                            ""
                        else
                            some 3 fieldNames
                            |> List.map (fun field -> $"%s{field} : %s{fieldType ()}")
                            |> String.concat " * "
                            |> (+) " of "

                    $"    | %s{propertyName ()} %s{case}%s{fields}\n"
                )
                |> String.concat ""

            let inside = pick [ "" ; "" ; "internal" ; "private" ]
            $"\n%s{mark}\n[<RequireQualifiedAccess>]\ntype %s{access}%s{name} =\n    %s{inside}\n%s{cases}"
        | _ ->
            let fields =
                some 5 fieldNames
                |> List.map (fun field -> attributes (), field, fieldType ())

            let fields =
                if chance 30 then
                    let of' = if chance 10 then "IDictionary" else "Dictionary"
                    let of' = $"%s{of'}<string, %s{wholeType ()}>"
                    fields @ [ "[<JsonExtensionData>] " + pick (handlingsFor plugin), "Rest", of' ]
                else
                    fields

            let inside = pick [ "" ; "" ; "internal " ; "private " ]
            let text = record mark (access + name) fields
            let text = text.Replace ("=\n    {", $"=\n    %s{inside}{{")
            if chance 20 then text + "\n    member _.Member = 3\n" else text

    // A type that names itself is read by a member alone, and one that names a later type is not.
    let after =
        if chance 15 then
            let mark = pick (marks (chance 80))
            record mark "Itself" [ "", "Under", "Itself list" ; "", "Of", "Record" ]
        elif chance 5 then
            record "[<JsonParse>]" "Before" [ "", "It", "After" ]
            + record "[<JsonParse>]" "After" [ "", "It", "int" ]
            |> fun text -> text.Replace ("\n[<JsonParse>]\ntype After", "\nand [<JsonParse>] After")
        else
            ""

    // What another meaning of a name comes from. The plugin of parsers would take some of these for the type.
    let clash =
        // Names that generated code has from F#.
        let cases =
            "\ntype Cases =\n    | None\n    | Some of int\n    | KeyValue of int\n    | Option\n    | Seq\n    | Unchecked\n    | Microsoft\n    | System\n"

        if chance 60 then
            ""
        elif plugin = Plugin.JsonParse then
            cases
        else
            let opened = pick [ "[<AutoOpen>]\n" ; "" ]
            let other = pick [ name ; name ; "Another" ]

            pick
                [
                    $"\n%s{opened}module Second =\n    type %s{other} = {{ Other : int }}\n"
                    $"\n%s{opened}module Second =\n    %s{opened}    module Third =\n        type %s{other} = {{ Other : int }}\n"
                    $"\n%s{opened}module Second =\n    module Names =\n        [<Literal>]\n        let first = \"another\"\n\n        [<Literal>]\n        let ``the second`` = \"another second\"\n"
                    "\nmodule Unrelated =\n    [<Literal>]\n    let first = \"unrelated\"\n"
                    "\nopen System.Threading\n"
                    cases
                ]

    // A namespace come back to.
    let between =
        if chance 15 then
            $"\nnamespace %s{space}.Other\n\n[<WoofWare.Myriad.Plugins.JsonParse>]\ntype O = {{ A : int }}\n\nnamespace %s{space}\n\n"
            + "open System\nopen System.Collections\nopen System.Collections.Generic\nopen System.Text\nopen System.Text.Json\nopen System.Text.Json.Nodes\nopen System.Text.Json.Serialization\nopen WoofWare.Myriad.Plugins\n"
        else
            ""

    if chance 50 then
        prelude space + between + clash + body + after
    else
        prelude space + between + body + after + clash

/// `text`, which is a file for `JsonParse`, as one for `plugin`.
let private forPlugin (plugin : Plugin.Plugin) (text : string) : string =
    match plugin with
    | Plugin.JsonParse -> text
    | Plugin.JsonSerialize ->
        text
            .Replace("JsonParse", "JsonSerialize")
            .Replace("jsonParse (_ : JsonNode) : Made = ByHand", "toJsonNode (_ : Made) : JsonNode = JsonObject ()")
            .Replace("jsonParse (_ : JsonNode) : System.TimeSpan = System.TimeSpan.Zero", "toJsonNode (_ : System.TimeSpan) : JsonNode = JsonObject ()")

/// The files for `plugin`, in the order of their numbers: every type, and then `count` that are drawn.
let files (plugin : Plugin.Plugin) (count : int) (seed : int) : string list =
    let random = Random seed
    let every = every plugin (fun i -> $"Every%i{i}")

    every
    @ [
        for i in 0 .. count - 1 ->
            drawn plugin random (if i % 5 = 0 then $"Drawn%i{i}.``b c``" else $"Drawn%i{i}")
    ]
    |> List.map (forPlugin plugin)
