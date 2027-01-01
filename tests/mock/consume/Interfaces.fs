namespace Consume

open System
open System.Threading.Tasks

module Shapes =
    type Box<'a> = { Inside : 'a }

module Abbreviated = Shapes

/// Arguments of one type, so that F# wouldn't notice if two of them changed places.
type IArguments =
    abstract Tupled : first : int * second : int * int -> int
    abstract Curried : int -> int -> int -> int
    abstract TupledAndCurried : first : int * second : int -> third : int -> int * int -> int
    /// One argument, which is a tuple.
    abstract OneTuple : (int * int) -> int
    abstract TwoTuples : (int * int) -> (int * int) -> int
    abstract Optional : first : int * ?second : int * ?third : int -> int option list
    abstract OnlyOptional : ?first : int -> int option
    abstract Many : first : int * [<ParamArray>] rest : int[] -> int list
    abstract Property : int
    abstract OtherProperty : int

/// Functions, some of which could be taken for a member's own arguments.
type IFunctions =
    abstract Takes : (int -> int -> int) -> int
    abstract TakesTwo : f : (int -> int) * g : (int -> int) -> int
    abstract Gives : int -> (int -> int)
    abstract Property : (int -> int)
    abstract FromUnit : (unit -> int)

/// This is not F#'s `unit`.
type Unit = { Symbol : string }

type IUnits =
    abstract UnitToUnit : unit -> unit
    abstract FromUnit : unit -> int
    abstract ToUnit : int -> unit
    abstract First : unit -> int -> int -> int
    abstract Last : int -> int -> unit -> int
    abstract InTuple : first : int * unit * second : int -> int
    abstract Property : unit

type IPair<'a, 'b> =
    abstract Swap : 'a * 'b -> 'b * 'a
    abstract First : 'a -> 'a -> 'a
    abstract Many : 'a list -> Task<'b>
    abstract Abbreviated : Abbreviated.Box<'a> -> int
    abstract Property : 'b

type IHandle =
    inherit IDisposable

type IAsyncHandle =
    inherit System.IAsyncDisposable
    abstract Number : int

type IBoth<'a> =
    inherit IDisposable
    inherit IAsyncDisposable
    abstract Get : unit -> 'a

type IParent =
    abstract Child : int -> IChild

and [<AllowNullLiteral>] IChild =
    abstract Parent : IParent

/// The names that .NET gives members of every object, and others that are unusual.
type ``I have spaces`` =
    abstract Equals : int -> bool
    abstract ToString : unit -> string
    abstract ``a member`` : ``an argument`` : int -> int
    abstract ``type`` : int
    abstract this : int -> int

/// The mock is internal too.
type internal IHidden =
    abstract Get : int -> int
