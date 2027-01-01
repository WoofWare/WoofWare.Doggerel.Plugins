/// Dictionaries inside other types, and other types inside dictionaries. WoofWare.Myriad's own
/// tests only read dictionaries of simple values.
namespace Dictionaries

open System
open System.Collections.Generic
open System.Text.Json.Serialization

type Item =
    {
        Node : string
        Value : int
    }

type Nested =
    {
        MapOfMaps : Map<string, Map<string, int>>
        ThreeDeep : Map<string, IReadOnlyDictionary<string, Dictionary<string, int>>>
        MapOfLists : Map<string, int list>
        ListOfMaps : Map<string, int> list
        ArrayOfMapsOfLists : Map<string, string list>[]
        MapOfItems : Map<string, Item>
        ByUri : Map<string, IDictionary<Uri, Item>>
    }

type Nullables =
    {
        OptionalMap : Map<string, int> option
        MapOfOptions : Map<string, int option>
        MapOfNullables : Map<string, Nullable<int>>
        MapOfOptionalMaps : Map<string, Map<string, int option> option>
    }

type RestOfMaps =
    {
        Node : int
        Key : Map<string, int>
        [<JsonExtensionData>]
        Rest : Dictionary<string, Map<string, int option>>
    }

type RestOfOptions =
    {
        Value : int
        [<JsonExtensionData>]
        Rest : Dictionary<string, Map<string, int> option>
    }

type Choice =
    | Maps of node : Map<string, Map<string, int>> * data : Map<string, int option>
    | One of value : Map<string, Item>
