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

/// The source opens `System`, which has a type of this name.
type Version =
    {
        Major : int
    }

module Constants =
    [<Literal>]
    let Outer = "the "

module Uses =
    module Names =
        [<Literal>]
        let First = "first \\ \"one\""

    /// A module that is in this one, and one that this is in.
    type UsesConstants =
        {
            [<JsonPropertyName(Names.First)>]
            One : int
            [<JsonPropertyName((Constants.Outer + "two") : string)>]
            Two : unit
        }

module Enums =
    type Kinds =
        | Zero = 0
        /// F# would warn of a pattern for this after the one for `Zero`.
        | Also = 0
        | One = 1

    type HasKinds =
        {
            First : Kinds
            /// F# would warn of an upcast of what the serializer of an enum gives.
            Second : Nullable<Kinds>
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
