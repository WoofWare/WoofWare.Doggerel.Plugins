/// The real plugins of WoofWare.Myriad, run on a file as Myriad runs them.
[<RequireQualifiedAccess>]
module Plugin

open System
open Fantomas.Core
open Fantomas.FCS.Syntax
open Myriad.Core
open WoofWare.Myriad.Plugins

type Plugin =
    | JsonParse
    | JsonSerialize

    /// The name that a type is marked with, but for the suffix `Attribute`.
    member this.Mark : string =
        match this with
        | JsonParse -> "JsonParse"
        | JsonSerialize -> "JsonSerialize"

    /// The function that it gives each type.
    member this.Function : string =
        match this with
        | JsonParse -> "jsonParse"
        | JsonSerialize -> "toJsonNode"

    /// The plugin that the generator called `generator` is a port of.
    static member Parse (generator : string) : Plugin =
        match generator with
        | "json-parse" -> JsonParse
        | "json-serialize" -> JsonSerialize
        | generator -> failwith $"no plugin for %s{generator}"

/// The text of the file that `plugin` gives for the file at `path`, or what it fails with.
let run (plugin : Plugin) (path : string) : Result<string, string> =
    let generator =
        match plugin with
        | JsonParse -> JsonParseGenerator () :> IMyriadGenerator
        | JsonSerialize -> JsonSerializeGenerator () :> IMyriadGenerator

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
