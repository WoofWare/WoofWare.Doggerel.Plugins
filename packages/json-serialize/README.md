# WoofWare.Doggerel.Plugins.JsonSerialize

A source generator for F#, to use with
[WoofWare.Doggerel](https://www.nuget.org/packages/WoofWare.Doggerel). It generates a function that
turns a value into a `System.Text.Json.Nodes.JsonNode`, for each record, union and enum that you
choose. Its companion
[WoofWare.Doggerel.Plugins.JsonParse](https://www.nuget.org/packages/WoofWare.Doggerel.Plugins.JsonParse)
generates parsers that read the same JSON.

**This is an early version.** It only works with versions of WoofWare.Doggerel that use the same
formats. If yours doesn't, Doggerel reports an error.

## Getting started

Add the packages to your project:

```xml
<PackageReference Include="WoofWare.Doggerel" Version="…" PrivateAssets="all" />
<PackageReference Include="WoofWare.Doggerel.Plugins.JsonSerialize" Version="…" PrivateAssets="all" />
```

Suppose that you want to serialize this type, in `Types.fs`:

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
generator = { package = "WoofWare.Doggerel.Plugins.JsonSerialize" }

[output.inputs]
source = "Types.fs"

[output.parameters.types]
Person = "module"
```

Under `types`, list each type that you want to serialize from the input file (which here is
`Types.fs`).

Then add the generated file to the project, after the file with the types:

```xml
<Compile Include="Types.fs" />
<Compile Include="Generated/Json.fs" />
```

After `dotnet build`, you can call the generated function:

```fsharp
let json = Person.toJsonNode { Name = "Ada" ; Age = None }
let text = json.ToJsonString ()
```

This gives `{"name":"Ada","age":null}`.

## Choosing where the function goes

`Person = "module"` defines `toJsonNode` in a module called `Person`. If you already have a module with
that name, if the type contains itself, or if the type is inside a module, write
`Person = "extension"` instead. This makes `toJsonNode` a static member of the type. Either way, you
call it as `Person.toJsonNode`. To call an extension, you have to open the type's namespace.

To have both a parser and a serializer for a type, list it for both generators, and make at least one
of them an extension.

If a file has several types with the same name, give more of the full name, in quotation marks:

```toml
[output.parameters.types]
"MyProject.Person" = "module"
"MyProject.Admin.Person" = "extension"
```

## Changing how a type is written

By default, a field is written as the property with the same name, starting with a lower-case letter.
You can change this with .NET's own attributes from `System.Text.Json.Serialization`:

- `[<JsonPropertyName "…">]` gives the name of the property.
- `[<JsonExtensionData>]` writes each entry of a dictionary as a property of its own.

The generator doesn't support `JsonConverter`, `JsonIgnore` or `JsonNumberHandling`. If a type or one of its
fields has one of these, you get an error. So an enum is always written as a number, and can't have a
`JsonStringEnumConverter`.

The generator only reads the text of your file, so it recognises an attribute by its name. It doesn't notice
one that you use under another name, as in `type Name = JsonPropertyNameAttribute`.

## Trimmed applications

The generated code uses parts of `System.Text.Json` that need reflection. It raises an exception in an
application that turns that off, by setting `JsonSerializerIsReflectionEnabledByDefault` to `false`. .NET
does this for you if you publish with `PublishTrimmed`.

## Coming from WoofWare.Myriad

This generator began as a port of the `JsonSerialize` plugin in
[WoofWare.Myriad.Plugins](https://www.nuget.org/packages/WoofWare.Myriad.Plugins), and writes the same
JSON. However, it ignores the attribute `[<JsonSerialize>]`. List each type in the manifest instead: use
`"module"` for `[<JsonSerialize>]`, and `"extension"` for `[<JsonSerialize true>]`.

## More information

The comment at the top of the
[generator's source](https://github.com/WoofWare/WoofWare.Doggerel.Plugins/blob/main/generators/json-serialize/src/lib.rs)
says what each type looks like in JSON, and what the generator refuses.
