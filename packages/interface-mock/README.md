# WoofWare.Doggerel.Plugins.InterfaceMock

A source generator for F#, to use with
[WoofWare.Doggerel](https://www.nuget.org/packages/WoofWare.Doggerel). It generates a mock of each interface
that you choose: a record that implements the interface, with a function for each member. In a test, you
write only the functions that the test needs.

**This is an early version.** It only works with versions of WoofWare.Doggerel that use the same
formats. If yours doesn't, Doggerel reports an error.

## Getting started

Add the packages to your project:

```xml
<PackageReference Include="WoofWare.Doggerel" Version="…" PrivateAssets="all" />
<PackageReference Include="WoofWare.Doggerel.Plugins.InterfaceMock" Version="…" PrivateAssets="all" />
```

Suppose that you want a mock of this interface, in `Types.fs`:

```fsharp
namespace MyProject

type IStore =
    abstract Get : key : string -> string option
    abstract Count : int
```

Next to `MyProject.fsproj`, create a manifest called `MyProject.fsproj.doggerel.toml`:

```toml
version = 1
directory = "Generated"

[[output]]
file = "Mocks.fs"
generator = { package = "WoofWare.Doggerel.Plugins.InterfaceMock" }

[output.inputs]
source = "Types.fs"

[output.parameters.types]
IStore = "internal"
```

Under `types`, list each interface that you want to mock from the input file (which here is `Types.fs`).

Then add the generated file to the project, after the file with the interface:

```xml
<Compile Include="Types.fs" />
<Compile Include="Generated/Mocks.fs" />
```

After `dotnet build`, you can use the mock:

```fsharp
let store : IStore =
    { StoreMock.Empty with
        Get = fun key -> Some (key + "!")
    }
```

`store.Get "a"` gives `Some "a!"`. This test didn't say what `Count` is, so `store.Count` raises a
`NotImplementedException` with the message `Unimplemented mock function: Count`.

If your tests are in a project of their own, you can generate the mocks there. Put the manifest next to that
project, and give the path to the interface from there, such as `source = "../MyProject/Types.fs"`.

## What a mock looks like

- The mock of `IStore` is `StoreMock`. It is in the same namespace as the interface.
- A property, such as `Count`, is a function from `unit`, and is called each time that something reads the property.
- An optional argument, such as `?limit : int`, is an `int option`.
- If the interface has type parameters, `Empty` is a function. Write `{ StoreMock.Empty () with … }`.
- If the interface inherits `IDisposable`, the mock has a function called `Dispose`. In `Empty`, it does nothing.
  `IAsyncDisposable` is the same, with `DisposeAsync`.

## Choosing who can use the mock

`IStore = "internal"` makes the mock internal to the project that it is generated in, and
`IStore = "public"` makes it public. If the interface itself is internal or private, then so is its mock,
whichever you choose.

If a file has several interfaces with the same name, give more of the full name, in quotation marks:

```toml
[output.parameters.types]
"MyProject.Admin.IStore" = "internal"
```

## What you can't mock

You get an error if an interface

- is inside a module, or in no namespace;
- inherits any interface except `IDisposable` and `IAsyncDisposable`;
- has a member that is generic, static or an event, or two members with the same name;
- has a type parameter with a constraint;
- uses a byref, `Span` or `ReadOnlySpan` in a member's type;
- uses a struct tuple, an anonymous record or `| null` in a member's type.

The generator can't tell if a property has a setter or is an indexer. F# refuses the mock of an
interface with one of these, so the project doesn't build.

It also can't see doc comments, so the mock doesn't have those of the members.

## Coming from WoofWare.Myriad

This generator began as a port of the `GenerateMock` plugin in
[WoofWare.Myriad.Plugins](https://www.nuget.org/packages/WoofWare.Myriad.Plugins), and the mocks are used in the
same way. However, it ignores the attribute `[<GenerateMock>]`. List each interface in the
manifest instead: use `"internal"` for `[<GenerateMock>]`, and `"public"` for `[<GenerateMock false>]`.

There is no equivalent of `[<GenerateCapturingMock>]`.

## More information

The comment at the top of the
[generator's source](https://github.com/WoofWare/WoofWare.Doggerel.Plugins/blob/main/generators/interface-mock/src/lib.rs)
has all the details, including everything that the generator refuses.
