/// Types inside modules, and types that have the same name. WoofWare.Myriad reads none of them.
namespace Modules

open System
open System.Collections.Generic
open System.Text.Json.Serialization

type Person =
    {
        Name : string
    }

/// A type with the name of one that a type in a module below has beside it.
type Leaf =
    {
        Outer : int
    }

module Bar =
    [<Measure>]
    type kg

    type Leaf =
        {
            Inner : int
        }

    type Kind =
        | Low = 0
        | High = 1

    type Shape =
        | Dot
        | Around of leaf : Leaf * kind : Kind

    type Person =
        {
            Leaf : Leaf
            Weight : int<kg>
            Shapes : Shape list
            ByName : Map<string, Leaf option>
        }

    [<RequireQualifiedAccess>]
    module Deep =
        type Rest =
            {
                Leaf : Leaf
                [<JsonExtensionData>]
                Others : Dictionary<string, Leaf>
            }

        type Tree =
            {
                Rest : Rest
                Children : Tree list
            }

module internal Hidden =
    type Person =
        {
            Id : Guid
            /// This module has no `Leaf`, so it is the namespace's.
            Leaf : Leaf
        }

type Household =
    {
        Head : Person
        Best : Bar.Person option
    }

namespace Modules.Other

type Person =
    {
        Age : int
        Parent : Modules.Person option
    }
