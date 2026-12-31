module Program

open System
open System.IO

let private stems (directory : string) : string list =
    Directory.GetFiles (directory, "*.in.fs")
    |> Array.map (fun path -> path.Substring (0, path.Length - ".in.fs".Length))
    |> Array.sort
    |> Array.toList

/// The lines that say in a manifest which types to generate parsers for, where the plugin has them
/// marked in the file that is `text`.
let private types (text : string) : string list =
    Tree.marked text
    |> List.map (fun (name, isMember) ->
        let style = if isMember then "extension" else "module"
        $"%s{name} = %s{style}"
    )

/// Writes those lines for each `X.in.fs` of `directory`, as `X.types`.
let private allTypes (directory : string) : int =
    for stem in stems directory do
        File.WriteAllLines (stem + ".types", types (File.ReadAllText (stem + ".in.fs")))

    0

/// The sections of a file that have a function `jsonParse` of their own. What Myriad writes for
/// one source has those of its other plugins too, some of which call it.
let private parsers (path : string) : Tree.Node list =
    Tree.sections path (File.ReadAllText path) |> List.filter (Tree.defines "jsonParse")

/// Holds each file generated in `generated`, `X.out.fs` for `X.in.fs`, to what the plugin wrote
/// for `X.fs` in its own repository, `GeneratedX.fs` in `written`.
let private written (generated : string) (written : string) : int =
    let mutable failures = 0

    for stem in stems generated do
        let name = Path.GetFileName stem
        let theirs = parsers (Path.Combine (written, $"Generated%s{name}.fs"))
        let ours = Tree.sections name (File.ReadAllText (stem + ".out.fs"))

        match Tree.difference theirs ours with
        | None -> printfn $"%s{name}: the same %i{ours.Length} sections"
        | Some difference ->
            failures <- failures + 1
            printfn $"%s{name}: %s{difference}"

    failures

/// Writes to `output` the sections of the file at `path` that have no function `jsonParse` of
/// their own.
let private others (path : string) (output : string) : int =
    let text = File.ReadAllText path
    let texts = text.Split ("\nnamespace ", StringSplitOptions.None) |> Array.toList |> List.tail
    let sections = Tree.sections path text

    List.zip texts sections
    |> List.filter (snd >> Tree.defines "jsonParse" >> not)
    |> List.map (fst >> (+) "namespace ")
    |> String.concat "\n"
    |> fun text -> File.WriteAllText (output, text)

    0

/// What the plugin does with the file at `path`.
type private Outcome =
    | Fails of string
    | GivesNothing
    /// The file that it gives, where, and what F# says is wrong with it.
    | Gives of path : string * errors : (string * string) list

/// What the plugin does with each file of `paths`. If they are `together`, so is what F# says
/// of them, which is quicker, and none is to declare anything that another does.
let private outcomes (together : bool) (paths : string list) : (string * Outcome) list =
    let given =
        paths
        |> List.map (fun path ->
            let output = path.Replace (".in.fs", ".plugin.fs")

            match Plugin.run path with
            | Error why -> path, Error (Fails why)
            | Ok "" -> path, Error GivesNothing
            | Ok text ->
                File.WriteAllText (output, text)
                path, Ok output
        )

    // F# does not check the types of a program that does not parse.
    let whole, broken =
        given
        |> List.choose (fun (path, output) ->
            match output with
            | Ok output -> Some (path, output)
            | Error _ -> None
        )
        |> List.partition (fun (_, output) -> together && Tree.parses (File.ReadAllText output))

    let errors =
        [
            yield! whole |> List.collect (fun (path, output) -> [ path ; output ]) |> Check.errors
            for path, output in broken do
                yield! Check.errors [ path ; output ]
        ]
        |> List.groupBy fst
        |> Map.ofList

    let errors (file : string) : (string * string) list =
        errors |> Map.tryFind file |> Option.defaultValue []

    given
    |> List.map (fun (path, output) ->
        match output with
        | Error outcome -> path, outcome
        | Ok output -> path, Gives (output, errors path @ errors output)
    )

/// Holds what the generator gave for each file of `directory` to what the plugin gives, and to
/// F#. A file that is given is to be the plugin's and to compile; and where one is refused the
/// plugin is to fail, or to give what does not. That the files given compile is what takes the
/// time, and is left out unless they are `checked'`.
let private drawn (checked' : bool) (directory : string) : int =
    let mutable failures = 0

    let fail (name : string) (why : string) : unit =
        failures <- failures + 1
        printfn $"%s{Path.GetFileName name}: %s{why}"

    let given, refused = stems directory |> List.partition (fun stem -> File.Exists (stem + ".out.fs"))

    let compared =
        given
        |> List.filter (fun stem ->
            match Plugin.run (stem + ".in.fs") with
            | Error why ->
                fail stem $"is given, and the plugin fails: %s{why}"
                false
            | Ok theirs ->
                File.WriteAllText (stem + ".plugin.fs", theirs)
                let ours = File.ReadAllText (stem + ".out.fs")

                match Tree.difference (Tree.sections stem theirs) (Tree.sections stem ours) with
                | None -> true
                | Some difference ->
                    fail stem difference
                    false
        )

    if checked' then
        for file, error in given |> List.collect (fun stem -> [ stem + ".in.fs" ; stem + ".out.fs" ]) |> Check.errors do
            fail file error

    let reasons =
        refused
        |> List.map (fun stem -> stem + ".in.fs")
        |> outcomes true
        |> List.map (fun (path, outcome) ->
            let ours = File.ReadAllText (path.Replace (".in.fs", ".refused"))

            match outcome with
            | Gives (_, []) -> fail path $"is refused, and what the plugin gives compiles: %s{ours}"
            | Gives (_, errors) when errors |> List.exists (fun (file, _) -> file.EndsWith (".in.fs", StringComparison.Ordinal)) ->
                fail path $"does not compile itself: %A{errors}"
            | _ -> ()

            match outcome with
            | Fails _ -> "the plugin fails"
            | GivesNothing -> "the plugin gives nothing"
            | Gives _ -> "the plugin's file does not compile"
        )

    printfn $"%i{compared.Length} of %i{given.Length} given are the plugin's"

    for reason, all in reasons |> List.countBy id do
        printfn $"%i{all} refused where %s{reason}"

    failures

/// Holds the table of refusals to what the plugin does, which each says: that it fails, and how;
/// that it gives nothing; or the errors of the file that it gives, which may be none. The types that
/// each gives to the generator are to be those that are marked for the plugin, if the file is F#.
let private refusals (table : string) (directory : string) : int =
    let mutable failures = 0

    let expected =
        File.ReadAllText(table).Split ("\n=== ", StringSplitOptions.None)
        |> Array.skip 1
        |> Array.map (fun entry ->
            let lines = entry.Split '\n'
            let field (name : string) : string =
                let line = lines |> Array.find (fun line -> line.StartsWith (name + ": ", StringComparison.Ordinal))
                line.Substring (name.Length + 2)

            let source = lines |> Array.skipWhile (fun line -> line <> "---") |> Array.skip 1 |> String.concat "\n"
            let path = Path.Combine (directory, lines.[0] + ".in.fs")
            File.WriteAllText (path, source.TrimEnd '\n' + "\n")
            let marked = types source |> String.concat ", "

            if Tree.parses source && marked <> field "types" then
                failures <- failures + 1
                printfn $"%s{lines.[0]}: the plugin's types are %s{marked}"

            path, field "plugin"
        )
        |> Array.toList

    let actual = outcomes false (List.map fst expected)

    for (path, expected), (_, outcome) in List.zip expected actual do
        let actual =
            match outcome with
            | Fails why -> "fails: " + why.Replace("\r", "").Split('\n').[0]
            | GivesNothing -> "gives nothing"
            | Gives (_, []) -> "compiles"
            | Gives (output, errors) ->
                let ofSource = errors |> List.filter (fun (file, _) -> file <> output)
                let codes = errors |> List.map (fun (_, error) -> error.Substring (0, 6)) |> List.distinct
                let place = if ofSource.Length = errors.Length then " of the source" else ""
                "does not compile: " + String.concat " " codes + place

        if not (actual.StartsWith (expected, StringComparison.Ordinal)) then
            failures <- failures + 1
            printfn $"%s{Path.GetFileName path}: the plugin %s{actual}, and not %s{expected}"

    printfn $"%i{expected.Length} refusals"
    failures

/// Holds the generator's table of lower-case letters, each `X x` in a line of `table`, to
/// .NET's.
let private letters (table : string) : int =
    let mutable failures = 0
    let mutable known = 0

    for line in File.ReadAllLines table do
        match line.Split ' ' |> Array.map (fun hex -> Convert.ToInt32 (hex, 16)) with
        | [| c ; lower |] ->
            known <- known + 1

            if int (Char.ToLowerInvariant (char c)) <> lower then
                failures <- failures + 1
                printfn $"U+%04X{c}: not U+%04X{lower}"
        | _ -> failwith $"no pair: %s{line}"

    printfn $"%i{known} letters"
    failures

[<EntryPoint>]
let main (args : string[]) : int =
    let failures =
        match args with
        | [| "written" ; generated ; theirs |] -> written generated theirs
        | [| "others" ; path ; output |] -> others path output
        | [| "draw" ; count ; seed ; directory |] ->
            Draw.files (int count) (int seed)
            |> List.iteri (fun i text -> File.WriteAllText (Path.Combine (directory, $"%05i{i}.in.fs"), text))

            0
        | [| "types" ; directory |] -> allTypes directory
        | [| "drawn" ; directory |] -> drawn true directory
        | [| "compared" ; directory |] -> drawn false directory
        | [| "refusals" ; table ; directory |] -> refusals table directory
        | [| "letters" ; table |] -> letters table
        | _ -> failwith "written GENERATED WRITTEN | others FILE OUTPUT | draw COUNT SEED DIR | types DIR | drawn DIR | compared DIR | refusals TABLE DIR | letters TABLE"

    if failures > 0 then
        printfn $"%i{failures} failures"

    min failures 1
