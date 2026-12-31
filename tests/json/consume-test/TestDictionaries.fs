module TestDictionaries

open System
open System.Collections.Generic
open System.Text.Json.Nodes
open Dictionaries
open FsUnitTyped
open NUnit.Framework

let private node (text : string) : JsonNode = JsonNode.Parse text

/// The entries of a dictionary of any kind, by key.
let private entries (items : seq<KeyValuePair<'k, 'v>>) : ('k * 'v) list =
    items |> Seq.map (fun item -> item.Key, item.Value) |> Seq.toList

// The keys are the names of the variables of the generated function, and each number is there once,
// so that a value read from the wrong node is a wrong answer.
[<Test>]
let ``Dictionaries in dictionaries, lists and arrays are read`` () =
    let value =
        Nested.jsonParse (
            node
                """{
    "mapOfMaps": { "node": { "value": 1, "key": 2 }, "value": { "node": 3 }, "empty": {} },
    "threeDeep": { "node": { "node": { "node": 4 }, "value": { "kvp": 5 } }, "key": { "v": {} } },
    "mapOfLists": { "node": [ 6, 7 ], "elt": [] },
    "listOfMaps": [ { "node": 8 }, {}, { "elt": 9, "kvp": 10 } ],
    "arrayOfMapsOfLists": [ { "node": [ "a", "b" ] }, { "node": [ "c" ] } ],
    "mapOfItems": { "node": { "node": "d", "value": 11 }, "value": { "node": "e", "value": 12 } },
    "byUri": { "node": { "https://example.com/": { "node": "f", "value": 13 } } }
}"""
        )

    value.MapOfMaps
    |> shouldEqual (
        Map.ofList
            [
                "node", Map.ofList [ "value", 1 ; "key", 2 ]
                "value", Map.ofList [ "node", 3 ]
                "empty", Map.empty
            ]
    )

    value.ThreeDeep
    |> Map.toList
    |> List.map (fun (key, inner) -> key, entries inner |> List.map (fun (key, inner) -> key, entries inner))
    |> shouldEqual [ "key", [ "v", [] ] ; "node", [ "node", [ "node", 4 ] ; "value", [ "kvp", 5 ] ] ]

    value.MapOfLists |> shouldEqual (Map.ofList [ "node", [ 6 ; 7 ] ; "elt", [] ])

    value.ListOfMaps
    |> shouldEqual [ Map.ofList [ "node", 8 ] ; Map.empty ; Map.ofList [ "elt", 9 ; "kvp", 10 ] ]

    value.ArrayOfMapsOfLists
    |> shouldEqual [| Map.ofList [ "node", [ "a" ; "b" ] ] ; Map.ofList [ "node", [ "c" ] ] |]

    value.MapOfItems
    |> shouldEqual (
        Map.ofList
            [
                "node",
                {
                    Item.Node = "d"
                    Value = 11
                }
                "value",
                {
                    Item.Node = "e"
                    Value = 12
                }
            ]
    )

    value.ByUri
    |> Map.toList
    |> List.map (fun (key, inner) -> key, entries inner)
    |> shouldEqual
        [
            "node",
            [
                Uri "https://example.com/",
                {
                    Item.Node = "f"
                    Value = 13
                }
            ]
        ]

[<Test>]
let ``A null in a dictionary is None where the type says that it may be`` () =
    let value =
        Nullables.jsonParse (
            node
                """{
    "optionalMap": { "node": 1 },
    "mapOfOptions": { "node": 2, "v": null, "value": 3 },
    "mapOfNullables": { "node": null, "v": 4 },
    "mapOfOptionalMaps": { "node": { "node": 5, "v": null }, "v": null }
}"""
        )

    value.OptionalMap |> shouldEqual (Some (Map.ofList [ "node", 1 ]))
    value.MapOfOptions |> shouldEqual (Map.ofList [ "node", Some 2 ; "v", None ; "value", Some 3 ])

    value.MapOfNullables
    |> Map.toList
    |> List.map (fun (key, value) -> key, Option.ofNullable value)
    |> shouldEqual [ "node", None ; "v", Some 4 ]

    value.MapOfOptionalMaps
    |> shouldEqual (Map.ofList [ "node", Some (Map.ofList [ "node", Some 5 ; "v", None ]) ; "v", None ])

    let value =
        Nullables.jsonParse (node """{ "mapOfOptions": {}, "mapOfNullables": {}, "mapOfOptionalMaps": {} }""")

    value.OptionalMap |> shouldEqual None

[<Test>]
let ``Dictionaries in extension data are read, without the named fields`` () =
    let value =
        RestOfMaps.jsonParse (
            node """{ "node": 1, "value": { "node": 2, "v": null }, "key": { "key": 3 }, "result": { "node": 4 } }"""
        )

    value.Node |> shouldEqual 1
    value.Key |> shouldEqual (Map.ofList [ "key", 3 ])

    entries value.Rest
    |> shouldEqual [ "value", Map.ofList [ "node", Some 2 ; "v", None ] ; "result", Map.ofList [ "node", Some 4 ] ]

    let value =
        RestOfOptions.jsonParse (node """{ "node": { "value": 5 }, "value": 6, "key": null }""")

    value.Value |> shouldEqual 6
    entries value.Rest |> shouldEqual [ "node", Some (Map.ofList [ "value", 5 ]) ; "key", None ]

[<Test>]
let ``Dictionaries in the fields of a union's case are read`` () =
    Choice.jsonParse (
        node
            """{ "type": "maps", "data": { "node": { "node": { "data": 1 } }, "data": { "node": 2, "type": null } } }"""
    )
    |> shouldEqual (
        Choice.Maps (Map.ofList [ "node", Map.ofList [ "data", 1 ] ], Map.ofList [ "node", Some 2 ; "type", None ])
    )

    Choice.jsonParse (node """{ "type": "one", "data": { "value": { "data": { "node": "a", "value": 3 } } } }""")
    |> shouldEqual (
        Choice.One (
            Map.ofList
                [
                    "data",
                    {
                        Item.Node = "a"
                        Value = 3
                    }
                ]
        )
    )
