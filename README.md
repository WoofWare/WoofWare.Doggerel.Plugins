# WoofWare.Doggerel.Plugins

Source generators for F#, to use with
[WoofWare.Doggerel](https://github.com/WoofWare/borzoi/blob/main/docs/generator-manifest.md).

| Generator | What it generates |
| --- | --- |
| [`interface-mock`](packages/interface-mock/README.md) | A mock for tests, for each interface that you list: a record that implements it, with a function for each member. |
| [`json-parse`](packages/json-parse/README.md) | A function that parses a type from a `System.Text.Json.Nodes.JsonNode`, for each type that you list. |
| [`json-serialize`](packages/json-serialize/README.md) | A function that turns a type into a `System.Text.Json.Nodes.JsonNode`, for each type that you list. |

They began as ports of the plugins of [WoofWare.Myriad](https://github.com/Smaug123/WoofWare.Myriad).

Each generator's README says how to use it.

To work on this repository, see [CONTRIBUTING.md](CONTRIBUTING.md).
