/// F#'s compiler, on files that are given as text.
[<RequireQualifiedAccess>]
module Check

open System
open System.IO
open FSharp.Compiler.CodeAnalysis
open FSharp.Compiler.Diagnostics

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

/// What F# says is wrong with the program of `files`, in their order: for each error, the file
/// that it is in and what it is.
let errors (files : string list) : (string * string) list =
    let arguments =
        [
            "--noframework"
            "--targetprofile:netcore"
            "--target:library"
            "--nowarn:3370"
            for reference in references do
                "-r:" + reference
        ]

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

    results.Diagnostics
    |> Array.toList
    |> List.filter (fun d -> d.Severity = FSharpDiagnosticSeverity.Error)
    |> List.map (fun d -> d.FileName, $"FS%04i{d.ErrorNumber} (%i{d.StartLine},%i{d.StartColumn}): %s{d.Message}")
