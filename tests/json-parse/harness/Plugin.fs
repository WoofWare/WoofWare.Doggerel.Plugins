/// The real plugin, `JsonParse` of WoofWare.Myriad, run on a file as Myriad runs it.
[<RequireQualifiedAccess>]
module Plugin

open System
open Fantomas.Core
open Fantomas.FCS.Syntax
open Myriad.Core
open WoofWare.Myriad.Plugins

/// The text of the file that the plugin gives for the file at `path`, or what it fails with.
let run (path : string) : Result<string, string> =
    let generator = JsonParseGenerator () :> IMyriadGenerator
    let context = GeneratorContext.Create (None, (fun _ -> Seq.empty), path, None, dict [])

    try
        match generator.Generate context with
        | Output.Source text -> Ok text
        | Output.Ast [] -> Ok ""
        | Output.Ast sections ->
            let file =
                ParsedImplFileInput.ParsedImplFileInput (
                    path,
                    false,
                    QualifiedNameOfFile (Ident ("Generated", Fantomas.FCS.Text.Range.range0)),
                    [],
                    [],
                    sections,
                    (true, true),
                    {
                        ConditionalDirectives = []
                        CodeComments = []
                    },
                    Set.empty
                )

            CodeFormatter.FormatASTAsync (ParsedInput.ImplFile file)
            |> Async.RunSynchronously
            |> fun text ->
                // Half a character is in no file.
                Text.UTF8Encoding(false, true).GetByteCount text |> ignore<int>
                Ok text
    with e ->
        Error e.Message
