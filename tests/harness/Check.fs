/// F#'s compiler, on files that are given as text.
[<RequireQualifiedAccess>]
module Check

open System
open System.IO
open FSharp.Compiler.CodeAnalysis
open FSharp.Compiler.Diagnostics
open FSharp.Compiler.Symbols

/// The assemblies that a file is checked against: those of the runtime, F#'s, and the
/// attributes'.
let private references : string list =
    let isManaged (path : string) : bool =
        try
            Reflection.AssemblyName.GetAssemblyName path |> ignore
            true
        with :? BadImageFormatException ->
            false

    let runtime =
        Directory.GetFiles (Path.GetDirectoryName typeof<obj>.Assembly.Location, "*.dll")
        |> Array.filter isManaged
        |> Array.toList

    typeof<list<int>>.Assembly.Location
    :: typeof<WoofWare.Myriad.Plugins.JsonParseAttribute>.Assembly.Location
    :: runtime

// F#'s transparent compiler would check the files side by side, and does not say that a module and
// a namespace of two files clash (FS0247, FS0250).
let private checker = FSharpChecker.Create ()

let private arguments : string list =
    [
        "--noframework"
        "--targetprofile:netcore"
        "--target:library"
        "--nowarn:3370"
        for reference in references do
            "-r:" + reference
    ]

/// The assembly that the program of `files` is, in their order. It is to have no errors.
let assembly (files : string list) : Reflection.Assembly =
    let path = Path.Combine (Path.GetTempPath (), $"Compiled%O{Guid.NewGuid ()}.dll")
    let diagnostics, error = checker.Compile (Array.ofList ("fsc" :: "-o" :: path :: arguments @ files)) |> Async.RunSynchronously

    match error with
    | Some error -> failwith $"%O{diagnostics |> Array.tryFind (fun d -> d.Severity = FSharpDiagnosticSeverity.Error)} %O{error}"
    | None -> ()

    let assembly = Reflection.Assembly.Load (File.ReadAllBytes path)
    File.Delete path
    assembly

/// What F# makes of the program of `files`, in their order.
let check (files : string list) : FSharpCheckProjectResults =
    let options =
        checker.GetProjectOptionsFromCommandLineArgs (
            Path.Combine (Path.GetTempPath (), "Checked.fsproj"),
            List.toArray arguments
        )

    let options =
        { options with
            SourceFiles = List.toArray files
        }

    let results = checker.ParseAndCheckProject options |> Async.RunSynchronously

    if results.HasCriticalErrors && results.Diagnostics.Length = 0 then
        failwith "F# gave up and did not say why"

    results

/// What F# says is wrong in `results`: for each error, the file that it is in and what it is.
let errorsOf (results : FSharpCheckProjectResults) : (string * string) list =
    results.Diagnostics
    |> Array.toList
    |> List.filter (fun d -> d.Severity = FSharpDiagnosticSeverity.Error)
    |> List.map (fun d -> d.FileName, $"FS%04i{d.ErrorNumber} (%i{d.StartLine},%i{d.StartColumn}): %s{d.Message}")

/// What F# says is wrong with the program of `files`, in their order: for each error, the file
/// that it is in and what it is.
let errors (files : string list) : (string * string) list = errorsOf (check files)

/// A type that is marked `[<JsonSerialize>]`, as F# reads it.
type Marked =
    {
        Type : FSharpEntity
        /// What .NET calls its fields in JSON, or its cases, in their order: the attributes are those that F#
        /// finds, with the values that it gives their arguments.
        Names : string list
        /// The full name of an attribute, on it or in it, that the generator says that it doesn't support.
        Unsupported : string option
    }

/// A function `toJsonNode`: the line that it is on, and the type that it takes.
type Serializer =
    {
        Line : int
        Of : FSharpEntity
    }

/// What a file has.
type Meaning =
    {
        Marked : Marked list
        Serializers : Serializer list
    }

let private unsupported : string list =
    [ "JsonConverter" ; "JsonIgnore" ; "JsonNumberHandling" ]
    |> List.map (fun name -> $"System.Text.Json.Serialization.%s{name}Attribute")

let private marked (entity : FSharpEntity) : Marked option =
    let names (attributes : FSharpAttribute seq) : string list =
        attributes |> Seq.map _.AttributeType.FullName |> Seq.toList

    let ofField (field : FSharpField) : FSharpAttribute list =
        Seq.append field.PropertyAttributes field.FieldAttributes |> Seq.toList

    let nameOf (name : string) (attributes : FSharpAttribute list) : string option =
        let given (full : string) : FSharpAttribute option =
            attributes |> List.tryFind (fun given -> given.AttributeType.FullName = "System.Text.Json.Serialization." + full)

        match given "JsonExtensionDataAttribute", given "JsonPropertyNameAttribute" with
        | Some _, _ -> None
        | None, Some given -> Some (given.ConstructorArguments |> Seq.head |> snd |> unbox<string>)
        | None, None -> Some (string (Char.ToLowerInvariant name.[0]) + name.Substring 1)

    if names entity.Attributes |> List.contains "WoofWare.Myriad.Plugins.JsonSerializeAttribute" then
        let parts =
            if entity.IsFSharpRecord then
                entity.FSharpFields |> Seq.map (fun field -> field.Name, ofField field) |> Seq.toList
            elif entity.IsFSharpUnion then
                entity.UnionCases |> Seq.map (fun case -> case.Name, Seq.toList case.Attributes) |> Seq.toList
            else
                entity.FSharpFields |> Seq.map (fun case -> case.Name, ofField case) |> Seq.toList

        let all = Seq.append entity.Attributes (Seq.collect snd parts)

        {
            Type = entity
            Names = if entity.IsEnum then [] else parts |> List.choose (fun (name, attributes) -> nameOf name attributes)
            Unsupported = names all |> List.tryFind (fun name -> List.contains name unsupported)
        }
        |> Some
    else
        None

/// What F# says is wrong with the program of `files`, and what each of the files has.
let meanings (files : string list) : (string * string) list * Map<string, Meaning> =
    let results = check files

    let rec below (entity : FSharpEntity) : FSharpEntity list =
        entity :: (entity.NestedEntities |> Seq.collect below |> Seq.toList)

    let entities = results.AssemblySignature.Entities |> Seq.collect below |> Seq.toList

    let rec definition (ty : FSharpType) : FSharpEntity =
        if ty.IsAbbreviation then
            definition ty.AbbreviatedType
        else
            ty.TypeDefinition

    let types =
        entities
        |> List.choose (fun entity -> marked entity |> Option.map (fun marked -> entity.DeclarationLocation.FileName, marked))

    let serializers =
        entities
        |> List.collect (fun entity -> Seq.toList entity.MembersFunctionsAndValues)
        |> List.filter (fun value -> value.DisplayName = "toJsonNode")
        |> List.map (fun value ->
            let at = value.DeclarationLocation

            at.FileName,
            {
                Line = at.StartLine
                Of = definition value.CurriedParameterGroups.[0].[0].Type
            }
        )

    let types = types |> List.groupBy fst |> Map.ofList
    let serializers = serializers |> List.groupBy fst |> Map.ofList

    let find (all : Map<string, (string * 'a) list>) (file : string) : 'a list =
        all |> Map.tryFind file |> Option.defaultValue [] |> List.map snd

    errorsOf results,
    files
    |> List.map (fun file ->
        file,
        {
            Marked = find types file
            Serializers = find serializers file
        }
    )
    |> Map.ofList
