/// What the serializers write is what the parsers read, for types that WoofWare.Myriad's tests don't cover.
module TestSerialize

open System
open System.Text.Json.Nodes
open Dictionaries
open FsUnitTyped
open Modules
open NUnit.Framework

/// Reading `text` and writing the result gives the same JSON.
let private isKept (parse : JsonNode -> 'a) (write : 'a -> JsonNode) (text : string) : unit =
    let written = (JsonNode.Parse text |> parse |> write).ToJsonString ()

    if not (JsonNode.DeepEquals (JsonNode.Parse text, JsonNode.Parse written)) then
        failwith $"%s{text} became %s{written}"

let private person =
    """{
    "leaf": { "inner": 1 }, "weight": 2, "shapes": [
        { "type": "dot" },
        { "type": "around", "data": { "leaf": { "inner": 3 }, "kind": 1 } }
    ],
    "byName": { "a": { "inner": 4 }, "b": null }
}"""

[<Test>]
let ``Types in modules are written`` () =
    isKept Bar.Person.jsonParse Bar.Person.toJsonNode person
    isKept Household.jsonParse Household.toJsonNode $"""{{ "head": {{ "name": "Bob" }}, "best": %s{person} }}"""

    """{ "rest": { "leaf": { "inner": 1 }, "x": { "inner": 2 } }, "children": [
        { "rest": { "leaf": { "inner": 3 } }, "children": [] }
    ] }"""
    |> isKept Bar.Deep.Tree.jsonParse Bar.Deep.Tree.toJsonNode

    """{ "items": [ { "value": 1 }, { "value": 2 } ] }"""
    |> isKept Named.Person.jsonParse Named.Person.toJsonNode

[<Test>]
let ``A type can have the name of one of .NET's`` () =
    let value : Modules.Version =
        {
            Major = 3
        }

    (Modules.Version.toJsonNode value).ToJsonString () |> shouldEqual """{"major":3}"""

[<Test>]
let ``The names that attributes have for constants are worked out`` () =
    let value : Uses.UsesConstants =
        {
            One = 1
            Two = ()
        }

    let node = Uses.UsesConstants.toJsonNode value
    node.AsObject () |> Seq.map _.Key |> Seq.toList |> shouldEqual [ "first \\ \"one\"" ; "the two" ]

[<Test>]
let ``A union can have cases called None and Some`` () =
    (Options.Choice.toJsonNode (Options.Choice.Some (Option.Some 3))).ToJsonString ()
    |> shouldEqual """{"type":"some","data":{"it":3}}"""

    (Options.Choice.toJsonNode Options.Choice.None).ToJsonString ()
    |> shouldEqual """{"type":"none"}"""

[<Test>]
let ``Types can have the names of what generated code uses`` () =
    let value : Options.Named =
        {
            Bytes = 4L<Options.byte>
            Sizes = Map.ofList [ "a", 3<Options.Guid> ]
            When = Some (DateTimeOffset (2026, 12, 31, 1, 2, 3, TimeSpan.FromHours 1.0))
        }

    (Options.Named.toJsonNode value).ToJsonString ()
    |> shouldEqual """{"bytes":4,"sizes":{"a":3},"when":"2026-12-31T01:02:03.0000000\u002B01:00"}"""

[<Test>]
let ``Enums with two names for a value, and Nullable enums, are written`` () =
    let value : Enums.HasKinds =
        {
            First = Enums.Kinds.Also
            Second = Nullable Enums.Kinds.One
        }

    (Enums.HasKinds.toJsonNode value).ToJsonString ()
    |> shouldEqual """{"first":0,"second":1}"""

[<Test>]
let ``Dictionaries in other types are written`` () =
    """{
    "mapOfMaps": { "node": { "value": 1, "key": 2 }, "value": { "node": 3 }, "empty": {} },
    "threeDeep": { "node": { "node": { "node": 4 }, "value": { "kvp": 5 } }, "key": { "v": {} } },
    "mapOfLists": { "node": [ 6, 7 ], "elt": [] },
    "listOfMaps": [ { "node": 8 }, {}, { "elt": 9, "kvp": 10 } ],
    "arrayOfMapsOfLists": [ { "node": [ "a", "b" ] }, { "node": [ "c" ] } ],
    "mapOfItems": { "node": { "node": "d", "value": 11 }, "value": { "node": "e", "value": 12 } },
    "byUri": { "node": { "https://example.com/a%20": { "node": "f", "value": 13 } } }
}"""
    |> isKept Nested.jsonParse Nested.toJsonNode

    """{
    "optionalMap": null,
    "mapOfOptions": { "a": 1, "b": null },
    "mapOfNullables": { "a": null, "b": 2 },
    "mapOfOptionalMaps": { "a": { "b": null, "c": 3 }, "d": null }
}"""
    |> isKept Nullables.jsonParse Nullables.toJsonNode

    """{ "node": 1, "key": { "a": 2 }, "b": { "c": null, "d": 3 }, "e": {} }"""
    |> isKept RestOfMaps.jsonParse RestOfMaps.toJsonNode

    """{ "value": 1, "a": null, "b": { "c": 2 } }"""
    |> isKept RestOfOptions.jsonParse RestOfOptions.toJsonNode

    """{ "type": "maps", "data": { "node": { "a": { "b": 1 } }, "data": { "c": null } } }"""
    |> isKept Choice.jsonParse Choice.toJsonNode

[<Test>]
let ``A value that a type does not allow is an exception, and not null in the JSON`` () =
    let item : Item =
        {
            Node = Unchecked.defaultof<string>
            Value = 1
        }

    let error = Assert.Throws<ArgumentNullException> (fun () -> Item.toJsonNode item |> ignore<JsonNode>)
    error.Message |> shouldContainText "Expected type string to be non-null"

module OpensOptions =
    open Options

    [<Test>]
    let ``A type can have the name of one that is in a module below it`` () =
        let value : Outer.Twice =
            {
                First = 1
            }

        (Outer.Twice.toJsonNode value).ToJsonString () |> shouldEqual """{"first":1}"""

    [<Test>]
    let ``Parsers and serializers agree on types with the names of what generated code uses`` () =
        for text in [ """{"type":"none"}""" ; """{"type":"some","data":{"it":3}}""" ; """{"type":"some","data":{"it":null}}""" ] do
            isKept Options.Choice.jsonParse Options.Choice.toJsonNode text

        for text in
            [
                """{"bytes":4,"sizes":{"a":3},"when":"2026-12-31T01:02:03.0000000\u002B01:00"}"""
                """{"bytes":4,"sizes":{},"when":null}"""
            ] do
            isKept Named.jsonParse Named.toJsonNode text
