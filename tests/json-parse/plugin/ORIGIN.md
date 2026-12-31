The files in this directory and in `../consume-test/Upstream` are unchanged copies from
[WoofWare.Myriad](https://github.com/Smaug123/WoofWare.Myriad), at commit
`40409121cd2b67935994bc8707bfdac9ad78e8f5`. They are under its licence, MIT (see `LICENSE`).

| Here | There |
| --- | --- |
| `JsonRecord.fs`, `SerializationAndDeserialization.fs`, `Vault.fs`, `PureGymDto.fs` | `ConsumePlugin/` (the inputs of its plugins) |
| `GeneratedJson.fs`, `GeneratedSerde.fs`, `GeneratedVault.fs`, `GeneratedPureGymDto.fs` | `ConsumePlugin/` (the output of all of its plugins, not only `JsonParse`) |
| `../consume-test/Upstream/PureGymDtos.fs` | `WoofWare.Myriad.Plugins.Test/` |
| `../consume-test/Upstream/Test{ExtensionMethod,JsonParse,PureGymJson}.fs` | `WoofWare.Myriad.Plugins.Test/TestJsonParse/` |
| `../consume-test/Upstream/TestJsonSerde.fs` | `WoofWare.Myriad.Plugins.Test/TestJsonSerialize/` |
