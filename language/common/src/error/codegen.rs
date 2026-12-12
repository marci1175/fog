use std::path::PathBuf;
use thiserror::Error;

use crate::{
    items::Type,
    parser::{CompilerInstruction, ItemVisibility, StatementVariant, UniqueId},
};

#[derive(Debug, Error)]
pub enum CodeGenError
{
    #[error(
        "[INTERNAL ERROR] Import function `{1}` at path `{0:?}` was not found at codegen. Check analyzer import resolver."
    )]
    InternalImportNotFound(Vec<String>, String),
    #[error("[INTERNAL ERROR] An invalid named argument has been passed into a function call.")]
    InternalInvalidNamedArgument,
    #[error("[INTERNAL ERRROR] A variable or argument cannot be of type `void`.")]
    InternalVoidTypeVariable,
    #[error("[INTERNAL ERROR] Cannot store a value into a variable with a different type.")]
    InternalVariableStoreTypeMismatch,
    #[error(
        "[INTERNAL ERROR] The generated function's argument count is mismatching from the function's signature."
    )]
    InternalFunctionArgumentCount,
    #[error("[INTERNAL ERROR] Function `{0}` needs to be generated when the function is called.")]
    InternalFunctionGeneratable(String),
    #[error(
        "[INTERNAL ERROR] Unresolved type `{0}` encountered at codegen. Check type resolver output."
    )]
    InternalUnresolvedType(String),
    #[error("[INTERNAL ERROR] Type `{0}` cannot be represented as a `BasicTypeEnum`.")]
    InternalTypeNonRepresentable(Type),
    #[error("[INTERNAL ERROR] This item cannot have the visibility `{0}` in this context.")]
    InternalInvalidItemVisiblity(ItemVisibility),
    #[error("[INTERNAL ERROR] Item `{0}`'s path is empty.")]
    InternalItemPathEmpty(String),
    #[error("Source file referenced at `{0}` is not found or inaccessible in the host system.")]
    SrcFileNotFound(PathBuf),
    #[error("Trait objects are not determined types as they are function interfaces.")]
    TraitObjectOpaqueType,
    #[error("Output path `{0}` is unavailable.")]
    InvalidOutPath(PathBuf),
    #[error(
        "[INTERNAL ERROR] Function's decleration `{0}` was not found in the module at codegen."
    )]
    InternalFunctionNotFound(String),
    #[error("[INTERNAL ERROR] Function did not return anything when the returned type was {0}.")]
    InternalFunctionReturnedVoid(Type),
    #[error("[INTERNAL ERROR] Variable `{0}` was not found in Variable map.")]
    InternalVariableNotFound(String),
    #[error("Type `{0}` mismatches type `{1}`.")]
    VariableTypeMismatch(Type, Type),
    #[error("[INTERNAL ERROR] The automatic optimizer has failed after the code generation.")]
    InternalOptimisationPassFailed,
    #[error("[INTERNAL ERROR] Failed to get TargetTriple for host.")]
    FaliedToAcquireTargetTriple,
    #[error(
        "The main entrypoint to the binary is not found (`src/main.f`). If you want to create a library, configure `config.toml` accordingly."
    )]
    NoMain,
    #[error(
        "The main entrypoint to the binary is found, but the signature is invalid. No arguments should be taken and `int` is returned."
    )]
    InvalidMain,
    #[error("[INTERNAL ERROR] A struct's field was not found at codegen.")]
    InternalStructFieldNotFound,
    #[error("[INTERNAL ERROR] A variable type mismatch has occurred.")]
    InternalTypeMismatch,
    #[error("A type mismatch has occurred at codegen. Type `{0}` mismatches type `{1}`.")]
    CodegenTypeMismatch(Type, Type),
    #[error("[INTERNAL ERROR] A reference to an inexistent struct / field has been provided.")]
    InternalInvalidStructReference,
    #[error("Comparsions are not implemented for type `{0}`.")]
    ComparisonIncompatibility(Type),
    #[error("Type `{0}` cannot be casted to type `{1}`.")]
    InvalidTypeCast(Type, Type),
    #[error(
        "The if statement contains an invalid condition. The condition has to return a boolean value."
    )]
    InvalidIfCondition,
    #[error("Codegen has encountered a parsing error.")]
    InternalParsingError,
    #[error(
        "[INTERNAL ERROR] The codegen encountered a missing variable preallocation on UniqueId(`{0}`)."
    )]
    InternalMissingPreAllocation(UniqueId),
    #[error("A `null` value is used in the mathematical expression.")]
    InvalidMathematicalValue,
    #[error(
        "A value or argument of type `Void` is invalid. `Void` is solely for defining function return types."
    )]
    InvalidVoidValue,
    #[error(
        "Control flow keyword used in a non-iteration environment. Flow control keywords can only be used in iterator bodies."
    )]
    InvalidControlFlowUsage,

    /// The first value is the length of the original array, the second is the length of the array it was initalized with.
    #[error("An array of length `{0}` was initalized with an array with the length of `{1}`.")]
    ArrayLengthMismatch(usize, usize),

    #[error("Cannot index into a list with type `{0}`.")]
    NonIndexType(Type),
    #[error("Value `{0}` cannot be indexed with.")]
    InvalidIndexValue(StatementVariant),
    #[error("ParsedToken `{0}` is not a valid variable reference.")]
    InvalidVariableReference(StatementVariant),

    /// This error can only be returned when an error occured thorugh LLVM-SYS itself.
    #[error("An error has occured while generating LLVM-IR: `{0}`.")]
    LibraryLLVMError(String),

    #[error(
        "CompilerHint `{0}` should be handled elsewhere. (If this a feature, then it should've been handled at the `CompilerHint` list creation.)"
    )]
    InternalFunctionCompilerHintParsingError(CompilerInstruction),
    #[error("Could not retrieve reference to `{0}`. Pointers can only be returned from values.")]
    GetReferenceToFailed(StatementVariant),
    #[error("Cannot dereference value `{0}`, only a reference can be dereferenced.")]
    InvalidValueDereference(StatementVariant),
    #[error("A dereferencing must have a desired type to dereference to.")]
    VagueDereference,
    #[error("Cannot cast inner value of enum with inner type of `{0}` to `{1}`.")]
    EnumInnerTypeMismatch(Type, Type),
    #[error("Traits are not valid types.")]
    TraitIsNotType,
}
