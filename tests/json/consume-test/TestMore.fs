module TestMore

open System
open System.Collections.Generic
open System.Text.Json.Nodes
open ConsumePlugin
open FsUnitTyped
open NUnit.Framework
open PureGym

let private node (text : string) : JsonNode = JsonNode.Parse text

/// What `f` fails with, which is to be an `'e`.
let private message<'e when 'e :> exn> (f : unit -> obj) : string =
    Assert.Throws<'e>(fun () -> f () |> ignore<obj>).Message

let private secret (data3 : string) : JsonNode =
    node
        $$"""{
    "request_id": "r", "lease_id": "l", "renewable": true, "lease_duration": 3,
    "data": { "a": "1" }, "data2": { "b": "2" }, "data3": {{data3}}, "data4": { "d": "4" },
    "data5": { "https://example.com/5": "5" }, "data6": { "https://example.com/6": "6" },
    "data7": { "g": 7 }, "data8": { "h": "https://example.com/8" }
}"""

[<Test>]
let ``Each kind of dictionary is read`` () =
    let value = JwtSecretResponse.jsonParse (secret """{ "c": "3" }""")
    value.Data |> Seq.toList |> shouldEqual [ KeyValuePair ("a", "1") ]
    value.Data2 |> Seq.toList |> shouldEqual [ KeyValuePair ("b", "2") ]
    value.Data3 |> Seq.toList |> shouldEqual [ KeyValuePair ("c", "3") ]
    value.Data4 |> shouldEqual (Map.ofList [ "d", "4" ])
    value.Data5 |> Seq.toList |> shouldEqual [ KeyValuePair (Uri "https://example.com/5", "5") ]
    value.Data6 |> Seq.toList |> shouldEqual [ KeyValuePair (Uri "https://example.com/6", "6") ]
    value.Data7 |> shouldEqual (Map.ofList [ "g", 7 ])
    value.Data8 |> Seq.toList |> shouldEqual [ KeyValuePair ("h", Uri "https://example.com/8") ]

[<Test>]
let ``A null in a dictionary is said`` () =
    message<ArgumentNullException> (fun () -> JwtSecretResponse.jsonParse (secret """{ "c": null }"""))
    |> shouldContainText "Expected dictionary value of type string to be non-null, but it was null"

[<Test>]
let ``A null in a list is said`` () =
    message<ArgumentNullException> (fun () ->
        GymOpeningHours.jsonParse (node """{ "isAlwaysOpen": true, "openingHours": [ null ] }""")
    )
    |> shouldContainText
        "Expected element of array (element type string) to be non-null, but found a null element"

[<Test>]
let ``A missing property is said`` () =
    message<KeyNotFoundException> (fun () -> InnerType.jsonParse (node "{}"))
    |> shouldEqual "Required key 'something' not found on JSON object"

[<Test>]
let ``A number is read from a string where the field says so`` () =
    let expected : GymLocation =
        {
            Longitude = 1.5
            Latitude = -2.0<PureGym.measure>
        }

    GymLocation.jsonParse (node """{ "longitude": "1.5", "latitude": -2 }""")
    |> shouldEqual expected

    message<InvalidOperationException> (fun () ->
        VisitGym.jsonParse (node """{ "Id": "1", "Name": "n", "Status": "s" }""")
    )
    |> shouldContainText "cannot be converted to"

[<Test>]
let ``An enum is read from a number, and from nothing else`` () =
    SomeEnum.jsonParse (node "1") |> shouldEqual SomeEnum.Blah

    message<Exception> (fun () -> SomeEnum.jsonParse (node "true"))
    |> shouldEqual "Unrecognised kind for enum of type: SomeEnum"

    message<Exception> (fun () -> SomeEnum.jsonParse (node "\"X\""))
    |> shouldEqual "Unrecognised value for enum: x"

[<Test>]
let ``A union says a case that it does not have`` () =
    message<Exception> (fun () -> FirstDu.jsonParse (node """{ "type": "other" }"""))
    |> shouldEqual "Unrecognised 'type' field value: other"

    message<KeyNotFoundException> (fun () -> FirstDu.jsonParse (node """{ "type": "case1" }"""))
    |> shouldEqual "Required key 'data' not found on JSON object"
