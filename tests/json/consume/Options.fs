/// Types with names that generated code has from F# or .NET.
namespace Options

/// A union whose cases have the names of an option's.
type Choice =
    | None
    | Some of it : int option

type Entry = KeyValue of string * int

[<Measure>]
type Guid

[<Measure>]
type byte

type Named =
    {
        Bytes : int64<byte>
        Sizes : Map<string, int<Guid>>
        When : System.DateTimeOffset option
    }

module Outer =
    type Twice =
        {
            First : int
        }

    /// F# opens this where `Outer` is open, which it isn't in generated code.
    [<AutoOpen>]
    module Inner =
        type Twice =
            {
                Second : int
            }
