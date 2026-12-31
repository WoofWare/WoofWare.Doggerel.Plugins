/// Types inside modules, and types that have the same name.
module TestModules

open System.Text.Json.Nodes
open FsUnitTyped
open NUnit.Framework
open Modules

let private node (text : string) : JsonNode = JsonNode.Parse text

let private person =
    """{
    "leaf": { "inner": 1 }, "weight": 2, "shapes": [
        { "type": "dot" },
        { "type": "around", "data": { "leaf": { "inner": 3 }, "kind": "high" } }
    ],
    "byName": { "a": { "inner": 4 }, "b": null }
}"""

let private expected : Bar.Person =
    {
        Leaf =
            {
                Inner = 1
            }
        Weight = 2<Bar.kg>
        Shapes =
            [
                Bar.Shape.Dot
                Bar.Shape.Around (
                    {
                        Inner = 3
                    },
                    Bar.Kind.High
                )
            ]
        ByName =
            Map.ofList
                [
                    "a",
                    Some
                        {
                            Inner = 4
                        }
                    "b", None
                ]
    }

[<Test>]
let ``A type in a module is read, and names the other types in the module as the source does`` () =
    Bar.Person.jsonParse (node person) |> shouldEqual expected

[<Test>]
let ``A type can use one in a module before it`` () =
    let value = Household.jsonParse (node $"""{{ "head": {{ "name": "Bob" }}, "best": %s{person} }}""")
    value.Head.Name |> shouldEqual "Bob"
    value.Best |> shouldEqual (Some expected)

[<Test>]
let ``A type in a module in a module finds those of the outer one`` () =
    let tree =
        node """{ "rest": { "leaf": { "inner": 1 }, "x": { "inner": 2 } }, "children": [
            { "rest": { "leaf": { "inner": 3 } }, "children": [] }
        ] }"""
        |> Bar.Deep.Tree.jsonParse

    tree.Rest.Leaf.Inner |> shouldEqual 1
    tree.Rest.Others.["x"].Inner |> shouldEqual 2
    let child = List.exactlyOne tree.Children
    child.Rest.Leaf.Inner |> shouldEqual 3

[<Test>]
let ``Types with the same name are told apart by their namespaces`` () =
    let value = Modules.Other.Person.jsonParse (node """{ "age": 3, "parent": { "name": "Bob" } }""")
    value.Age |> shouldEqual 3

    value.Parent
    |> shouldEqual (
        Some
            {
                Name = "Bob"
            }
    )

    (Modules.Person.jsonParse (node """{ "name": "Ada" }""")).Name |> shouldEqual "Ada"

[<Test>]
let ``The types of a file that is one module are read`` () =
    let value = Named.Person.jsonParse (node """{ "items": [ { "value": 1 }, { "value": 2 } ] }""")
    value.Items |> Array.map _.Value |> shouldEqual [| 1 ; 2 |]
