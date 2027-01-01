/// What the mocks of interfaces are, as F# reads them and as they behave.
[<RequireQualifiedAccess>]
module Mocks

open System
open System.Collections.Generic
open System.Reflection
open System.Threading.Tasks
open FSharp.Compiler.CodeAnalysis
open FSharp.Compiler.Symbols

// F#'s compiler service has an `FSharpType` too.
type private Reflected = FSharp.Reflection.FSharpType
type private Value = FSharp.Reflection.FSharpValue

/// The interfaces that F# gives every record.
let private ofEveryRecord : string list =
    [
        "System.IEquatable"
        "System.IComparable"
        "System.Collections.IStructuralEquatable"
        "System.Collections.IStructuralComparable"
    ]

let private fullName (entity : FSharpEntity) : string =
    entity.TryFullName |> Option.defaultValue entity.DisplayName

/// Whether `entity` is marked `[<GenerateMock>]`, and if so whether its mock is to be internal.
let private isInternal (entity : FSharpEntity) : bool option =
    entity.Attributes
    |> Seq.tryFind (fun given -> given.AttributeType.FullName = "WoofWare.Myriad.Plugins.GenerateMockAttribute")
    |> Option.map (fun given ->
        match Seq.toList given.ConstructorArguments with
        | [ _, value ] -> unbox<bool> value
        | _ -> true
    )

/// What is wrong with the field of a mock that is for `slot`, a member of its interface. `known` has the type
/// that each of the interface's parameters is in the mock.
let private wrongField
    (known : (FSharpGenericParameter * FSharpType) list)
    (slot : FSharpMemberOrFunctionOrValue)
    (field : FSharpField)
    : string option
    =
    let is (ty : FSharpType) (given : FSharpType) : bool = ty.Instantiate known = given

    let isUnit (given : FSharpType) : bool =
        let rec definition (ty : FSharpType) : FSharpType =
            if ty.IsAbbreviation then definition ty.AbbreviatedType else ty

        let given = definition given
        given.HasTypeDefinition && given.TypeDefinition.TryFullName = Some "Microsoft.FSharp.Core.Unit"

    let rec check (groups : FSharpType list list) (field : FSharpType) : bool =
        match groups with
        | [] -> is slot.ReturnParameter.Type field
        | group :: groups when field.IsFunctionType ->
            let domain = field.GenericArguments.[0]

            let isGroup =
                match group with
                | [] -> isUnit domain
                | [ ty ] -> is ty domain
                | types ->
                    domain.IsTupleType
                    && not domain.IsStructTupleType
                    && domain.GenericArguments.Count = types.Length
                    && Seq.forall2 is types domain.GenericArguments

            isGroup && check groups field.GenericArguments.[1]
        | _ -> false

    let groups =
        if slot.IsProperty then
            [ [] ]
        else
            slot.CurriedParameterGroups |> Seq.map (Seq.map _.Type >> Seq.toList) |> Seq.toList

    if check groups field.FieldType then
        None
    else
        Some $"%s{field.Name} is a field of type %O{field.FieldType} for %O{slot.FullType}"

/// What is wrong with `mock`, as the mock of `of'`, which is marked as one whose mock is to be internal, or not.
let private wrongMock (of' : FSharpEntity) (isInternal : bool) (mock : FSharpEntity) : string option =
    let inherited = of'.AllInterfaces |> Seq.map (fun ty -> fullName ty.TypeDefinition) |> Set.ofSeq

    let implemented =
        mock.DeclaredInterfaces
        |> Seq.filter (fun ty -> not (List.contains (fullName ty.TypeDefinition) ofEveryRecord))
        |> Seq.toList

    let interfaces, others = implemented |> List.partition (fun ty -> ty.TypeDefinition = of')
    let others = others |> List.map (fun ty -> fullName ty.TypeDefinition) |> Set.ofList

    let accessOf (entity : FSharpEntity) : int =
        if entity.Accessibility.IsPrivate then 2
        elif entity.Accessibility.IsInternal then 1
        else 0

    match interfaces with
    | [ it ] ->
        let args = Seq.toList it.GenericArguments

        let isParameter (parameter : FSharpGenericParameter) (arg : FSharpType) : bool =
            arg.IsGenericParameter && arg.GenericParameter = parameter

        let known = List.zip (Seq.toList of'.GenericParameters) args

        let slots =
            of'.MembersFunctionsAndValues
            |> Seq.filter (fun slot -> not slot.IsPropertyGetterMethod)
            |> Seq.map (fun slot -> slot.DisplayNameCore, slot)
            |> Map.ofSeq

        let fields = mock.FSharpFields |> Seq.map (fun field -> field.Name, field) |> Map.ofSeq

        let expected =
            [
                yield! Map.keys slots
                for name in others do
                    (if name.EndsWith ".IDisposable" then "Dispose" else "DisposeAsync")
            ]
            |> Set.ofList

        if Set.remove (fullName of') inherited <> others then
            Some $"implements %A{others}"
        elif args.Length <> mock.GenericParameters.Count || not (Seq.forall2 isParameter mock.GenericParameters args) then
            Some "has other type parameters than its interface"
        elif accessOf mock <> max (accessOf of') (if isInternal then 1 else 0) then
            Some "has the wrong accessibility"
        elif Set.ofSeq (Map.keys fields) <> expected then
            Some $"has the fields %A{Map.keys fields}"
        else
            slots
            |> Map.toList
            |> List.tryPick (fun (name, slot) -> wrongField known slot fields.[name])
    | _ -> Some $"implements %A{implemented}"

/// What is wrong with the mocks in `output`, which the generator gave for `source`, as F# reads them in the program that
/// `results` is of. Each interface that is marked in `source` is to have one mock: a record that
/// implements that interface, and no other of the same name, with a field of the right type for each member.
let misread (results : FSharpCheckProjectResults) (source : string, output : string) : string option =
    let entitiesIn (file : string) : FSharpEntity list =
        let rec below (entity : FSharpEntity) : FSharpEntity list =
            entity :: (entity.NestedEntities |> Seq.collect below |> Seq.toList)

        results.AssemblySignature.Entities
        |> Seq.collect below
        |> Seq.filter (fun entity -> not entity.IsNamespace && entity.DeclarationLocation.FileName = file)
        |> Seq.toList

    let marked =
        entitiesIn source
        |> List.choose (fun entity -> isInternal entity |> Option.map (fun isInternal -> entity, isInternal))

    let mocks = entitiesIn output

    let mockOf (name : string) : FSharpEntity list =
        let isMock (mock : FSharpEntity) : bool =
            mock.DisplayNameCore = name + "Mock" || "I" + mock.DisplayNameCore = name + "Mock"

        mocks |> List.filter isMock

    if marked.Length <> mocks.Length || marked.IsEmpty then
        Some $"has %i{mocks.Length} mocks for %i{marked.Length} interfaces"
    else
        marked
        |> List.tryPick (fun (entity, isInternal) ->
            match mockOf entity.DisplayNameCore with
            | [ mock ] -> wrongMock entity isInternal mock
            | mocks -> Some $"has %i{mocks.Length} mocks"
            |> Option.map (fun why -> $"%s{entity.DisplayNameCore}: %s{why}")
        )

let private everything : BindingFlags =
    BindingFlags.Public ||| BindingFlags.NonPublic ||| BindingFlags.Instance ||| BindingFlags.Static

/// Gives a value of any type that the drawn interfaces have, and a new one each time.
type private Values () =
    let mutable count = 0

    member this.Of (ty : Type) : obj =
        count <- count + 1

        let isOf (generic : Type) : bool = ty.IsGenericType && ty.GetGenericTypeDefinition () = generic

        if ty = typeof<unit> || ty = typeof<Void> then
            null
        elif ty.IsEnum then
            Enum.ToObject (ty, count)
        elif ty.IsPrimitive && ty <> typeof<bool> then
            Convert.ChangeType (count, ty)
        elif ty = typeof<bool> then
            box (count % 2 = 0)
        elif ty = typeof<string> then
            box $"text %i{count}"
        elif ty = typeof<decimal> then
            box (decimal count)
        elif ty = typeof<DateTime> then
            box (DateTime (int64 count))
        elif ty = typeof<TimeSpan> then
            box (TimeSpan (int64 count))
        elif ty = typeof<Guid> then
            box (Guid (count, 0s, 0s, Array.zeroCreate 8))
        elif ty = typeof<Threading.CancellationToken> then
            box (new Threading.CancellationTokenSource ()).Token
        elif ty = typeof<ValueTask> then
            box (ValueTask (TaskCompletionSource().Task))
        elif isOf typedefof<Nullable<_>> then
            this.Of (Nullable.GetUnderlyingType ty)
        elif ty.IsArray then
            let array = Array.CreateInstance (ty.GetElementType (), Array.create (ty.GetArrayRank ()) 1)
            array.SetValue (this.Of (ty.GetElementType ()), (Array.zeroCreate (ty.GetArrayRank ()) : int[]))
            box array
        elif isOf typedefof<IEnumerable<_>> then
            this.Of (ty.GetGenericArguments().[0].MakeArrayType ())
        elif Reflected.IsTuple ty then
            Value.MakeTuple (Reflected.GetTupleElements ty |> Array.map this.Of, ty)
        elif Reflected.IsFunction ty then
            Value.MakeFunction (ty, fun _ -> failwith "this is only passed on")
        elif Reflected.IsUnion ty && not (isOf typedefof<list<_>>) then
            let case = Reflected.GetUnionCases ty |> Array.find (fun case -> case.GetFields().Length = 1)
            Value.MakeUnion (case, [| this.Of (case.GetFields().[0].PropertyType) |])
        elif ty = typeof<IDisposable> then
            box (new IO.MemoryStream ())
        elif ty.IsValueType || ty.IsAbstract then
            failwith $"no value of %O{ty}"
        else
            Runtime.CompilerServices.RuntimeHelpers.GetUninitializedObject ty

/// The values that are in `value`, of the type `ty`: of each part if that is a tuple, and none for `unit`.
let rec private leaves (ty : Type) (value : obj) : obj list =
    if ty = typeof<unit> then
        []
    elif Reflected.IsTuple ty && not ty.IsValueType then
        Array.map2 leaves (Reflected.GetTupleElements ty) (Value.GetTupleFields value)
        |> List.concat
    else
        [ value ]

let private isSame (a : obj) (b : obj) : bool =
    obj.ReferenceEquals (a, b)
    || (not (isNull a) && (a.GetType().IsValueType || a :? string) && a.Equals b)

/// A function of the type `ty`, which takes curried arguments until it gives a `result`. Then it is what `body` says
/// of the leaves of them all.
let rec private functionOf (ty : Type) (result : Type) (body : obj list -> obj) : obj =
    if ty = result then
        body []
    else
        let domain, range = Reflected.GetFunctionElements ty

        Value.MakeFunction (ty, fun arg -> functionOf range result (fun rest -> body (leaves domain arg @ rest)))

/// What is wrong with how the mock `mock` of the interface `of'` behaves. Each has its type arguments.
let private misbehaves (of' : Type) (mock : Type) : string list =
    let values = Values ()

    /// Each member with its name.
    let membersOf (ty : Type) : (string * MethodInfo) list =
        let properties = ty.GetProperties everything |> Array.toList
        let getters = properties |> List.map (fun property -> property.Name, property.GetGetMethod true)

        let methods =
            ty.GetMethods everything
            |> Array.toList
            |> List.filter (fun method -> getters |> List.forall (fun (_, getter) -> getter <> method))

        getters @ (methods |> List.map (fun method -> method.Name, method))

    // The only interfaces that one with a mock inherits are for disposing of something.
    let disposers = of'.GetInterfaces () |> Array.toList |> List.collect membersOf
    let members = membersOf of' @ disposers

    let resultOf (method : MethodInfo) : Type =
        if method.ReturnType = typeof<Void> then typeof<unit> else method.ReturnType

    /// What `method` of `it` gives when it is called, and the leaves of its arguments.
    let call (it : obj) (method : MethodInfo) : Result<obj, exn> * obj list =
        let types = method.GetParameters () |> Array.map _.ParameterType
        let args = types |> Array.map values.Of

        let result =
            try
                Ok (method.Invoke (it, args))
            with :? TargetInvocationException as e ->
                Error e.InnerException

        result, Array.map2 leaves types args |> List.concat

    let empty =
        match mock.GetProperty ("Empty", everything) with
        | null -> mock.GetMethod("Empty", everything).Invoke (null, [||])
        | property -> property.GetValue null

    let ofEmpty =
        members
        |> List.choose (fun (name, method) ->
            let isDisposer = disposers |> List.exists (fun (_, disposer) -> disposer = method)

            match call empty method with
            | Ok _, _ when isDisposer -> None
            | Error (:? NotImplementedException as e), _ when
                not isDisposer && e.Message = $"Unimplemented mock function: %s{name}"
                ->
                None
            | result, _ -> Some $"Empty gives %O{result} for %s{name}"
        )

    let calls = List<string * obj list * obj> ()

    let fields =
        Reflected.GetRecordFields (mock, everything)
        |> Array.map (fun field ->
            let _, method =
                members
                |> List.tryFind (fun (name, _) -> name = field.Name)
                |> Option.defaultWith (fun () -> failwith $"%O{mock} has a field for %s{field.Name}, which %O{of'} doesn't have")


            let result = resultOf method

            functionOf field.PropertyType result (fun args ->
                let result = values.Of result
                calls.Add (field.Name, args, result)
                result
            )
        )

    let recorder = Value.MakeRecord (mock, fields, everything)

    let ofRecorder =
        members
        |> List.choose (fun (name, method) ->
            calls.Clear ()
            let result, args = call recorder method

            match result, Seq.toList calls with
            | Ok result, [ called, given, expected ] when
                called = name
                && isSame result expected
                && given.Length = args.Length
                && List.forall2 isSame given args
                ->
                None
            | result, calls -> Some $"%s{name} of %A{args} gives %O{result}, and calls %A{calls}"
        )

    ofEmpty @ ofRecorder
    |> List.map (fun why -> $"%s{mock.FullName}: %s{why}")

/// Holds the mock of each interface that is marked in `assembly` to what a mock is to do, and says how many there are and
/// what is wrong. Each member is to call the field of its name, once, with the arguments that it is given in their
/// order, and to give what that gives. In `Empty`, each is to throw, and to say its name, but for those
/// that dispose, which do nothing.
let misbehaving (assembly : Assembly) : int * string list =
    let types = assembly.GetTypes ()

    let withArguments (ty : Type) : Type =
        if ty.IsGenericTypeDefinition then
            ty.MakeGenericType (ty.GetGenericArguments () |> Array.map (fun _ -> typeof<int>))
        else
            ty

    let marked =
        types
        |> Array.filter (fun ty ->
            ty.GetCustomAttributes false
            |> Array.exists (fun given -> given.GetType().Name = "GenerateMockAttribute")
        )
        |> Array.toList

    let wrong =
        marked
        |> List.collect (fun marked ->
            let of' = withArguments marked

            let mocks =
                types
                |> Array.filter (fun ty ->
                    Reflected.IsRecord (ty, everything)
                    && ty.GetGenericArguments().Length = marked.GetGenericArguments().Length
                    && Array.contains of' ((withArguments ty).GetInterfaces ())
                )

            match mocks with
            | [| mock |] -> misbehaves of' (withArguments mock)
            | mocks -> [ $"%s{marked.FullName} has %i{mocks.Length} mocks" ]
        )

    marked.Length, wrong
