# WoofWare.Doggerel.Plugins.JsonParse

A source generator for F#, to use with
[WoofWare.Doggerel](https://www.nuget.org/packages/WoofWare.Doggerel). It generates a function that
parses a type from a `System.Text.Json.Nodes.JsonNode`, for each record, union and enum that you
choose.

**This is an early version.** It only works with versions of WoofWare.Doggerel that use the same
formats. If yours doesn't, Doggerel reports an error.

## Getting started

Add the packages to your project:

```xml
<PackageReference Include="WoofWare.Doggerel" Version="…" PrivateAssets="all" />
<PackageReference Include="WoofWare.Doggerel.Plugins.JsonParse" Version="…" PrivateAssets="all" />
```

Suppose that you want to parse this type, in `Types.fs`:

```fsharp
namespace MyProject

type Person =
    {
        Name : string
        Age : int option
    }
```

Next to `MyProject.fsproj`, create a manifest called `MyProject.fsproj.doggerel.toml`:

```toml
version = 1
directory = "Generated"

[[output]]
file = "Json.fs"
generator = { package = "WoofWare.Doggerel.Plugins.JsonParse" }

[output.inputs]
source = "Types.fs"

[output.parameters.types]
Person = "module"
```

Under `types`, list each type that you want to parse from the input file (which here is `Types.fs`).

Then add the generated file to the project, after the file with the types:

```xml
<Compile Include="Types.fs" />
<Compile Include="Generated/Json.fs" />
```

After `dotnet build`, you can call the generated function:

```fsharp
let person = Person.jsonParse (System.Text.Json.Nodes.JsonNode.Parse """{ "name": "Ada" }""")
```

## Choosing where the function goes

`Person = "module"` defines `jsonParse` in a module called `Person`. If you already have a module with
that name, if the type contains itself, or if the type is inside a module, write
`Person = "extension"` instead. This makes `jsonParse` a static member of the type. Either way, you
call it as `Person.jsonParse`. To call an extension, you have to open the type's namespace.

If a file has several types with the same name, give more of the full name, in quotation marks:

```toml
[output.parameters.types]
"MyProject.Person" = "module"
"MyProject.Admin.Person" = "extension"
```

## Changing how a type is parsed

By default, a field is read from the property with the same name, starting with a lower-case letter.
You can change this with .NET's own attributes from `System.Text.Json.Serialization`:

- `[<JsonPropertyName "…">]` gives the name of the property.
- `[<JsonNumberHandling(JsonNumberHandling.AllowReadingFromString)>]` also accepts a number that is
  written as a string.
- `[<JsonExtensionData>]` collects every property that isn't another field.

## Coming from WoofWare.Myriad

This generator began as a port of the `JsonParse` plugin in
[WoofWare.Myriad.Plugins](https://www.nuget.org/packages/WoofWare.Myriad.Plugins), and generates the
same parsers. However, it ignores the attribute `[<JsonParse>]`. List each type in the manifest
instead: use `"module"` for `[<JsonParse>]`, and `"extension"` for `[<JsonParse true>]`.

## More information

The comment at the top of the
[generator's source](https://github.com/WoofWare/WoofWare.Doggerel.Plugins/blob/main/generators/json-parse/src/lib.rs)
lists the types that it supports, and what it refuses.
