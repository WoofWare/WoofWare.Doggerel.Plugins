module TestMore

open System
open System.Threading.Tasks
open Consume
open FsUnitTyped
open NUnit.Framework

/// Checks that `f` calls a member of an `Empty` mock that is called `name`.
let private isUnimplemented (name : string) (f : unit -> unit) : unit =
    Assert.Throws<NotImplementedException>(f).Message
    |> shouldEqual $"Unimplemented mock function: %s{name}"

/// The number with the digits `digits`, so that each argument shows in its own place.
let private number (digits : int list) : int =
    digits |> List.fold (fun before digit -> 10 * before + digit) 0

[<Test>]
let ``Each argument goes to its own parameter`` () =
    let mock : IArguments =
        { ArgumentsMock.Empty with
            Tupled = fun (a, b, c) -> number [ a ; b ; c ]
            Curried = fun a b c -> number [ a ; b ; c ]
            TupledAndCurried = fun (a, b) c (d, e) -> number [ a ; b ; c ; d ; e ]
            OneTuple = fun (a, b) -> number [ a ; b ]
            TwoTuples = fun (a, b) (c, d) -> number [ a ; b ; c ; d ]
        }

    mock.Tupled (1, 2, 3) |> shouldEqual 123
    mock.Curried 1 2 3 |> shouldEqual 123
    mock.TupledAndCurried (1, 2) 3 (4, 5) |> shouldEqual 12345
    mock.OneTuple ((1, 2)) |> shouldEqual 12
    let tuple = 3, 4
    mock.OneTuple tuple |> shouldEqual 34
    mock.TwoTuples (1, 2) tuple |> shouldEqual 1234

[<Test>]
let ``Optional arguments are options`` () =
    let mock : IArguments =
        { ArgumentsMock.Empty with
            Optional = fun (first, second, third) -> [ Some first ; second ; third ]
            OnlyOptional = id
            Many = fun (first, rest) -> first :: List.ofArray rest
        }

    mock.Optional 1 |> shouldEqual [ Some 1 ; None ; None ]
    mock.Optional (1, 2) |> shouldEqual [ Some 1 ; Some 2 ; None ]
    mock.Optional (1, third = 3) |> shouldEqual [ Some 1 ; None ; Some 3 ]
    mock.OnlyOptional () |> shouldEqual None
    mock.OnlyOptional 1 |> shouldEqual (Some 1)
    mock.Many (1, 2, 3) |> shouldEqual [ 1 ; 2 ; 3 ]
    mock.Many 1 |> shouldEqual [ 1 ]

[<Test>]
let ``A property calls its function each time`` () =
    let mutable count = 0

    let mock : IArguments =
        { ArgumentsMock.Empty with
            Property =
                fun () ->
                    count <- count + 1
                    count
            OtherProperty = fun () -> -1
        }

    count |> shouldEqual 0
    mock.Property |> shouldEqual 1
    mock.OtherProperty |> shouldEqual -1
    mock.Property |> shouldEqual 2

[<Test>]
let ``Functions are passed on`` () =
    let mock : IFunctions =
        { FunctionsMock.Empty with
            Takes = fun f -> f 1 2
            TakesTwo = fun (f, g) -> f (g 1)
            Gives = fun a b -> number [ a ; b ]
            Property = fun () -> (+) 1
            FromUnit = fun () () -> 7
        }

    mock.Takes (fun a b -> number [ a ; b ]) |> shouldEqual 12
    mock.TakesTwo ((fun x -> 10 * x), (fun x -> x + 1)) |> shouldEqual 20
    (mock.Gives 1) 2 |> shouldEqual 12
    mock.Property 1 |> shouldEqual 2
    mock.FromUnit () |> shouldEqual 7

[<Test>]
let ``unit can be anywhere`` () =
    let calls = ResizeArray<string> ()

    let mock : IUnits =
        { UnitsMock.Empty with
            UnitToUnit = fun () -> calls.Add "UnitToUnit"
            FromUnit = fun () -> 3
            ToUnit = fun i -> calls.Add $"ToUnit %i{i}"
            First = fun () a b -> number [ a ; b ]
            Last = fun a b () -> number [ a ; b ]
            InTuple = fun (a, (), b) -> number [ a ; b ]
            Property = fun () -> calls.Add "Property"
        }

    mock.UnitToUnit ()
    mock.ToUnit 4
    mock.Property
    calls |> Seq.toList |> shouldEqual [ "UnitToUnit" ; "ToUnit 4" ; "Property" ]
    mock.FromUnit () |> shouldEqual 3
    mock.First () 1 2 |> shouldEqual 12
    mock.Last 1 2 () |> shouldEqual 12
    mock.InTuple (1, (), 2) |> shouldEqual 12

[<Test>]
let ``An interface can have type parameters`` () =
    let mock : IPair<int, string> =
        { PairMock.Empty () with
            Swap = fun (a, b) -> b, a
            First = fun a _ -> a
            Many = fun all -> Task.FromResult $"%i{all.Length}"
            Abbreviated = fun box -> box.Inside
            Property = fun () -> "property"
        }

    mock.Swap (1, "one") |> shouldEqual ("one", 1)
    mock.First 1 2 |> shouldEqual 1
    (mock.Many [ 1 ; 2 ; 3 ]).Result |> shouldEqual "3"
    mock.Abbreviated { Inside = 2 } |> shouldEqual 2
    mock.Property |> shouldEqual "property"

    // A type parameter can be `unit`, or a tuple.
    let mock : IPair<unit, int * int> =
        { PairMock.Empty () with
            Swap = fun ((), pair) -> pair, ()
            First = fun () () -> ()
        }

    mock.Swap ((), (1, 2)) |> shouldEqual ((1, 2), ())
    mock.First () ()

[<Test>]
let ``Dispose does nothing by default, and can be replaced`` () =
    let empty : IHandle = HandleMock.Empty
    empty.Dispose ()
    let mutable disposed = 0

    (use mock : IHandle =
        { Dispose = fun () -> disposed <- disposed + 1 }

     ignore<IHandle> mock
     disposed |> shouldEqual 0)

    disposed |> shouldEqual 1

[<Test>]
let ``DisposeAsync does nothing by default, and can be replaced`` () =
    let empty : IAsyncHandle = AsyncHandleMock.Empty
    empty.DisposeAsync().IsCompletedSuccessfully |> shouldEqual true
    let source = TaskCompletionSource ()

    let mock : IAsyncHandle =
        { AsyncHandleMock.Empty with
            DisposeAsync = fun () -> ValueTask source.Task
        }

    let disposing = mock.DisposeAsync ()
    disposing.IsCompleted |> shouldEqual false
    source.SetResult ()
    disposing.IsCompletedSuccessfully |> shouldEqual true

[<Test>]
let ``Dispose and DisposeAsync are different`` () =
    let calls = ResizeArray<string> ()

    let mock : IBoth<int> =
        { BothMock.Empty () with
            Dispose = fun () -> calls.Add "Dispose"
            DisposeAsync =
                fun () ->
                    calls.Add "DisposeAsync"
                    ValueTask ()
            Get = fun () -> 3
        }

    mock.DisposeAsync().AsTask().Wait ()
    (mock :> IDisposable).Dispose ()
    calls |> Seq.toList |> shouldEqual [ "DisposeAsync" ; "Dispose" ]
    mock.Get () |> shouldEqual 3

[<Test>]
let ``Interfaces can use each other`` () =
    let child = ref Unchecked.defaultof<IChild>
    let parent : IParent = { Child = fun _ -> child.Value }
    child.Value <- { Parent = fun () -> parent }
    Object.ReferenceEquals ((parent.Child 1).Parent, parent) |> shouldEqual true

[<Test>]
let ``Members can have the names of an object's`` () =
    let mock : ``I have spaces`` =
        { ``I have spacesMock``.Empty with
            Equals = fun i -> i = 3
            ToString = fun () -> "five"
            ``a member`` = fun i -> i + 1
            ``type`` = fun () -> 6
            this = fun i -> i + 2
        }

    mock.Equals 3 |> shouldEqual true
    mock.Equals 4 |> shouldEqual false
    mock.ToString () |> shouldEqual "five"
    mock.``a member`` 1 |> shouldEqual 2
    mock.``type`` |> shouldEqual 6
    mock.this 1 |> shouldEqual 3

[<Test>]
let ``Empty says the name of the member that is called`` () =
    let arguments : IArguments = ArgumentsMock.Empty
    isUnimplemented "Tupled" (fun () -> arguments.Tupled (1, 2, 3) |> ignore<int>)
    isUnimplemented "Curried" (fun () -> arguments.Curried 1 2 3 |> ignore<int>)
    isUnimplemented "Property" (fun () -> arguments.Property |> ignore<int>)
    let units : IUnits = UnitsMock.Empty
    isUnimplemented "UnitToUnit" units.UnitToUnit
    let odd : ``I have spaces`` = ``I have spacesMock``.Empty
    isUnimplemented "a member" (fun () -> odd.``a member`` 1 |> ignore<int>)
    isUnimplemented "type" (fun () -> odd.``type`` |> ignore<int>)

[<Test>]
let ``A mock is as accessible as the manifest says, and no more than its interface`` () =
    typeof<ArgumentsMock>.IsPublic |> shouldEqual true
    typeof<FunctionsMock>.IsPublic |> shouldEqual false
    typeof<HiddenMock>.IsPublic |> shouldEqual false
