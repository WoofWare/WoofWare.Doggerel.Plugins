module Program

open System
open System.IO

let private stems (directory : string) : string list =
    Directory.GetFiles (directory, "*.in.fs")
    |> Array.map (fun path -> path.Substring (0, path.Length - ".in.fs".Length))
    |> Array.sort
    |> Array.toList

/// The lines that say in a manifest which types to generate functions for, where the plugin has them
/// marked in the file that is `text`.
let private types (plugin : Plugin.Plugin) (text : string) : string list =
    Tree.marked plugin.Mark text
    |> List.map (fun (name, isMember) ->
        let style = if isMember then "extension" else "module"
        $"%s{name} = %s{style}"
    )

/// Writes those lines for each `X.in.fs` of `directory`, as `X.types`.
let private allTypes (plugin : Plugin.Plugin) (directory : string) : int =
    for stem in stems directory do
        File.WriteAllLines (stem + ".types", types plugin (File.ReadAllText (stem + ".in.fs")))

    0

/// The sections of a file that have a function of the plugin's. What Myriad writes for one source
/// has those of its other plugins too, some of which call it.
let private ofPlugin (plugin : Plugin.Plugin) (path : string) : Tree.Node list =
    Tree.sections path (File.ReadAllText path) |> List.filter (Tree.defines plugin.Function)

/// The first place where what the plugin gave for the source that is `text`, and what the generator gave,
/// differ.
let private difference
    (plugin : Plugin.Plugin)
    (text : string)
    (theirs : Tree.Node list)
    (ours : Tree.Node list)
    : string option
    =
    match plugin with
    | Plugin.JsonParse -> Tree.difference theirs ours
    | Plugin.JsonSerialize ->
        let known = List.map (Tree.withConstants (Tree.constants text))
        Tree.difference (known theirs) (known ours)

/// Whether `generated`, which is from the source that is `text`, writes two things of one name.
let private hasTwoOfOneName (plugin : Plugin.Plugin) (stem : string) (text : string) (generated : string) : bool =
    plugin = Plugin.JsonSerialize
    && Tree.sections stem generated
       |> List.map (Tree.withConstants (Tree.constants text))
       |> List.exists Tree.hasTwoOfOneName

/// Holds each file generated in `generated`, `X.out.fs` for `X.in.fs`, to what the plugin wrote
/// for `X.fs` in its own repository, `GeneratedX.fs` in `written`.
let private written (plugin : Plugin.Plugin) (generated : string) (written : string) : int =
    let mutable failures = 0

    for stem in stems generated do
        let name = Path.GetFileName stem
        let theirs = ofPlugin plugin (Path.Combine (written, $"Generated%s{name}.fs"))
        let ours = Tree.sections name (File.ReadAllText (stem + ".out.fs"))

        match difference plugin (File.ReadAllText (stem + ".in.fs")) theirs ours with
        | None -> printfn $"%s{name}: the same %i{ours.Length} sections"
        | Some difference ->
            failures <- failures + 1
            printfn $"%s{name}: %s{difference}"

    failures

/// What the plugin does with the file at `path`.
type private Outcome =
    | Fails of string
    | GivesNothing
    /// The file that it gives, where, what F# says is wrong with it, and what F# makes of it and of the source.
    | Gives of path : string * errors : (string * string) list * source : Check.Meaning * output : Check.Meaning

/// What the plugin does with each file of `paths`. If they are `together`, so is what F# says
/// of them, which is quicker, and none is to declare anything that another does.
let private outcomes (plugin : Plugin.Plugin) (together : bool) (paths : string list) : (string * Outcome) list =
    let given =
        paths
        |> List.map (fun path ->
            let output = path.Replace (".in.fs", ".plugin.fs")

            match Plugin.run plugin path with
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

    let checks =
        (whole |> List.collect (fun (path, output) -> [ path ; output ]))
        :: (broken |> List.map (fun (path, output) -> [ path ; output ]))
        |> List.filter (List.isEmpty >> not)
        |> List.map Check.meanings

    let errors = checks |> List.collect fst |> List.groupBy fst |> Map.ofList

    let errors (file : string) : (string * string) list =
        errors |> Map.tryFind file |> Option.defaultValue []

    let meanings = checks |> List.collect (snd >> Map.toList) |> Map.ofList

    given
    |> List.map (fun (path, output) ->
        match output with
        | Error outcome -> path, outcome
        | Ok output -> path, Gives (output, errors path @ errors output, meanings.[path], meanings.[output])
    )

/// What is wrong with the functions of `output`, which is the text of a file, as F# reads it and its source:
/// the types that they are for are to be those that are marked, and the names that they write are to be .NET's.
let private misread (source : Check.Meaning) (output : Check.Meaning) (text : string) : string option =
    let written = Tree.written text

    let unsupported = source.Marked |> List.tryPick _.Unsupported

    let isFor (marked : Check.Marked) (serializer : Check.Serializer) : bool = serializer.Of = marked.Type

    let another =
        output.Serializers
        |> List.tryFind (fun serializer -> source.Marked |> List.forall (fun marked -> not (isFor marked serializer)))

    match unsupported, another with
    | Some name, _ -> Some $"has %s{name}"
    | None, Some serializer -> Some $"has a function for %s{serializer.Of.FullName}, which isn't marked"
    | None, None ->
        source.Marked
        |> List.tryPick (fun marked ->
            match output.Serializers |> List.filter (isFor marked) with
            | [ serializer ] when written.[serializer.Line] = marked.Names -> None
            | [ serializer ] ->
                Some $"writes %A{written.[serializer.Line]} for %s{marked.Type.FullName}, and .NET %A{marked.Names}"
            | serializers -> Some $"has %i{serializers.Length} functions for %s{marked.Type.FullName}"
        )

/// Holds what the generator gave for each file of `directory` to what the plugin gives, and to
/// F#. A file that is given is to be the plugin's and to compile; and where one is refused the
/// plugin is to fail or to give what does not, or there is to be some other reason, which `excuse` has. That the files given compile is what takes the
/// time, and is left out unless they are `checked'`.
let private drawn (plugin : Plugin.Plugin) (checked' : bool) (directory : string) : int =
    let mutable failures = 0

    let fail (name : string) (why : string) : unit =
        failures <- failures + 1
        printfn $"%s{Path.GetFileName name}: %s{why}"

    let given, refused = stems directory |> List.partition (fun stem -> File.Exists (stem + ".out.fs"))

    let compared =
        given
        |> List.filter (fun stem ->
            match Plugin.run plugin (stem + ".in.fs") with
            | Error why ->
                fail stem $"is given, and the plugin fails: %s{why}"
                false
            | Ok theirs ->
                File.WriteAllText (stem + ".plugin.fs", theirs)
                let ours = File.ReadAllText (stem + ".out.fs")

                let source = File.ReadAllText (stem + ".in.fs")

                match difference plugin source (Tree.sections stem theirs) (Tree.sections stem ours) with
                | None when hasTwoOfOneName plugin stem source ours ->
                    fail stem "is given, and writes two things of one name"
                    false
                | None -> true
                | Some difference ->
                    fail stem difference
                    false
        )

    if checked' then
        let errors, meanings =
            given
            |> List.collect (fun stem -> [ stem + ".in.fs" ; stem + ".out.fs" ])
            |> Check.meanings

        for file, error in errors do
            fail file error

        if plugin = Plugin.JsonSerialize then
            for stem in given do
                let output = stem + ".out.fs"

                match misread meanings.[stem + ".in.fs"] meanings.[output] (File.ReadAllText output) with
                | Some why -> fail stem $"is given, and %s{why}"
                | None -> ()

            let functions = given |> List.sumBy (fun stem -> meanings.[stem + ".out.fs"].Serializers.Length)
            printfn $"%i{functions} functions are for the types that F# says, and write the names that .NET does"

    let reasons =
        refused
        |> List.map (fun stem -> stem + ".in.fs")
        |> outcomes plugin true
        |> List.map (fun (path, outcome) ->
            let ours = File.ReadAllText (path.Replace (".in.fs", ".refused"))

            // Why it is right to refuse a file that the plugin gives something for that compiles.
            let excuse (output : string) (source : Check.Meaning) (meaning : Check.Meaning) : string option =
                let theirs = File.ReadAllText output

                if plugin = Plugin.JsonParse then
                    None
                elif source.Marked |> List.exists _.Unsupported.IsSome then
                    Some "the source has an attribute that the plugin ignores"
                elif
                    meaning.Serializers
                    |> List.exists (fun serializer -> source.Marked |> List.forall (fun marked -> marked.Type <> serializer.Of))
                then
                    Some "the plugin's function is for another type"
                // What the plugin gives then throws, or can't be read back.
                elif hasTwoOfOneName plugin path (File.ReadAllText path) theirs then
                    Some "the plugin's file writes two things of one name"
                elif ours.Contains ("this generator can't tell what that is", StringComparison.Ordinal) then
                    Some "the generator can't tell what a name is"
                else
                    None

            match outcome with
            | Fails _ -> "the plugin fails"
            | GivesNothing -> "the plugin gives nothing"
            | Gives (output, [], source, meaning) ->
                match excuse output source meaning with
                | Some why -> why
                | None ->
                    fail path $"is refused, and what the plugin gives compiles: %s{ours}"
                    "nothing is wrong"
            | Gives (errors = errors) ->
                if errors |> List.exists (fun (file, _) -> file.EndsWith (".in.fs", StringComparison.Ordinal)) then
                    fail path $"does not compile itself: %A{errors}"

                "the plugin's file does not compile"
        )

    printfn $"%i{compared.Length} of %i{given.Length} given are the plugin's"

    for reason, all in reasons |> List.countBy id do
        printfn $"%i{all} refused where %s{reason}"

    failures

/// Holds the table of refusals to what the plugin does, which each says: that it fails, and how;
/// that it gives nothing; or the errors of the file that it gives, which may be none. The types that
/// each gives to the generator are to be those that are marked for the plugin, if the file is F#.
let private refusals (plugin : Plugin.Plugin) (table : string) (directory : string) : int =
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
            let marked = types plugin source |> String.concat ", "

            if Tree.parses source && marked <> field "types" then
                failures <- failures + 1
                printfn $"%s{lines.[0]}: the plugin's types are %s{marked}"

            path, field "plugin"
        )
        |> Array.toList

    let actual = outcomes plugin false (List.map fst expected)

    for (path, expected), (_, outcome) in List.zip expected actual do
        let actual =
            match outcome with
            | Fails why -> "fails: " + why.Replace("\r", "").Split('\n').[0]
            | GivesNothing -> "gives nothing"
            | Gives (errors = []) -> "compiles"
            | Gives (output, errors, _, _) ->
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
        | [| "written" ; generator ; generated ; theirs |] -> written (Plugin.Plugin.Parse generator) generated theirs
        | [| "draw" ; generator ; count ; seed ; directory |] ->
            Draw.files (Plugin.Plugin.Parse generator) (int count) (int seed)
            |> List.iteri (fun i text -> File.WriteAllText (Path.Combine (directory, $"%05i{i}.in.fs"), text))

            0
        | [| "types" ; generator ; directory |] -> allTypes (Plugin.Plugin.Parse generator) directory
        | [| "drawn" ; generator ; directory |] -> drawn (Plugin.Plugin.Parse generator) true directory
        | [| "compared" ; generator ; directory |] -> drawn (Plugin.Plugin.Parse generator) false directory
        | [| "refusals" ; generator ; table ; directory |] -> refusals (Plugin.Plugin.Parse generator) table directory
        | [| "letters" ; table |] -> letters table
        | _ -> failwith "written GENERATOR GENERATED WRITTEN | draw GENERATOR COUNT SEED DIR | types GENERATOR DIR | drawn GENERATOR DIR | compared GENERATOR DIR | refusals GENERATOR TABLE DIR | letters TABLE"

    if failures > 0 then
        printfn $"%i{failures} failures"

    min failures 1
