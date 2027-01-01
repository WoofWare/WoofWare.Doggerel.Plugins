//! The full names of what generated code uses of F#'s.
//!
//! F# opens the modules that these are in by itself. But a type or a module in the source's namespace can take
//! a short name, as a union with cases called `None` and `Some` does.

pub const ARRAY_OF_SEQ: &str = "Microsoft.FSharp.Collections.Array.ofSeq";
pub const BOX: &str = "Microsoft.FSharp.Core.Operators.box";
pub const DEFAULT_OF: &str = "Microsoft.FSharp.Core.Operators.Unchecked.defaultof";
pub const DICT: &str = "Microsoft.FSharp.Core.ExtraTopLevelOperators.dict";
pub const ENUM: &str = "Microsoft.FSharp.Core.Operators.enum";
pub const FAILWITH: &str = "Microsoft.FSharp.Core.Operators.failwith";
pub const INT: &str = "Microsoft.FSharp.Core.int";
pub const KEY_VALUE: &str = "Microsoft.FSharp.Core.Operators.KeyValue";
pub const LIST_OF_SEQ: &str = "Microsoft.FSharp.Collections.List.ofSeq";
pub const MAP_OF_SEQ: &str = "Microsoft.FSharp.Collections.Map.ofSeq";
pub const NONE: &str = "Microsoft.FSharp.Core.Option.None";
/// The type `t option`, by the name that takes `t` after it.
pub const OPTION: &str = "Microsoft.FSharp.Core.option";
pub const OPTION_OF_OBJ: &str = "Microsoft.FSharp.Core.Option.ofObj";
pub const OPTION_TO_OBJ: &str = "Microsoft.FSharp.Core.Option.toObj";
pub const RAISE: &str = "Microsoft.FSharp.Core.Operators.raise";
pub const READ_ONLY_DICT: &str = "Microsoft.FSharp.Core.ExtraTopLevelOperators.readOnlyDict";
pub const RERAISE: &str = "Microsoft.FSharp.Core.Operators.reraise";
pub const SEQ_MAP: &str = "Microsoft.FSharp.Collections.Seq.map";
pub const SOME: &str = "Microsoft.FSharp.Core.Option.Some";
pub const SPRINTF: &str = "Microsoft.FSharp.Core.ExtraTopLevelOperators.sprintf";
pub const STRING: &str = "Microsoft.FSharp.Core.string";
pub const UNIT: &str = "Microsoft.FSharp.Core.Unit";
