use std::collections::HashMap;

use common::{
    analyzer::fetch_function_call,
    anyhow,
    codegen::allocate::{self, VariableInstance},
    error::{Spanned, codegen::CodeGenError},
    inkwell::{
        builder::Builder,
        context::Context,
        module::Module,
        types::{BasicMetadataTypeEnum, BasicType, FunctionType},
        values::{BasicMetadataValueEnum, BasicValue, FunctionValue},
    },
    items::OrdMap,
    parser::{
        FunctionArgumentIdentifier, FunctionArguments, FunctionCall, FunctionDefinition,
        FunctionSignature, ItemVisibility, StatementVariant,
    },
};

use crate::{intrinsics::add_compiler_hints_to_fn, items::value::fetch_value_of_statement};

pub fn create_function_type<'ctx>(
    ctx: &'ctx Context,
    sig: &FunctionSignature,
) -> anyhow::Result<FunctionType<'ctx>>
{
    // Check if this function can be stored in advance (ie. doesnt have any generics which makes its arguments need to be generated later)
    if !sig.args.generics.is_empty() {
        return Err(CodeGenError::InternalFunctionGeneratable(sig.name.clone()).into());
    }

    // Store the parsed argument types here in order
    let mut arguments: Vec<BasicMetadataTypeEnum<'_>> = Vec::new();

    // Parse the function's arguments
    for (_, (ty, _)) in sig.args.arguments.iter() {
        arguments.push(
            ty.to_basic_type_enum(ctx)?
                .ok_or(CodeGenError::InternalVoidTypeVariable)?
                .into(),
        );
    }

    Ok(sig
        .return_type
        .to_basic_type_enum(ctx)?
        .map(|ty| ty.fn_type(&arguments, sig.args.ellipsis_present))
        .unwrap_or(
            ctx.void_type()
                .fn_type(&arguments, sig.args.ellipsis_present),
        ))
}

/// Produces LLVM-IR when provided with the function's body. We can assume that the statements are semantically valid.
/// We should still implement a few checks if its important for the rest of the application. (We dont need to check for errors made by the user).
/// None of the errors are corrected since codegen errors should not be recoverable nor should they be corrected by the user.
pub fn generate_fn_body<'ctx>(
    ctx: &'ctx Context,
    builder: &Builder<'ctx>,
    module: &Module<'ctx>,
    signature: &FunctionSignature,
    function: FunctionValue<'ctx>,
    body: &[Spanned<StatementVariant>],
) -> anyhow::Result<()>
{
    // Create a list of the variables available.
    // This list is not for checking for code validness. (Thats the job of the analyzer)
    let mut variables: HashMap<String, VariableInstance> = HashMap::new();

    // Load the arguments into the variable map
    for (idx, (name, (ty, _))) in signature.args.arguments.iter().enumerate() {
        let argument = function
            .get_nth_param(idx as u32)
            .ok_or(CodeGenError::InternalFunctionArgumentCount)?;

        variables.insert(
            name.clone(),
            VariableInstance::new(
                allocate::VariableInner::SSA(argument),
                argument.get_type(),
                Box::new(ty.clone()),
                name,
            ),
        );
    }

    for stmt in body {
        match stmt.get_inner() {
            StatementVariant::NewVariable {
                variable_name,
                variable_type,
                variable_value,
                ..
            } => {
                // Allocate the new variable in the IR
                let llvm_ty = variable_type
                    .to_basic_type_enum(ctx)?
                    .ok_or(CodeGenError::InternalVoidTypeVariable)?;

                let allocation = builder.build_alloca(llvm_ty, variable_name)?;
                builder.build_store(
                    allocation,
                    fetch_value_of_statement(ctx, builder, variable_value.get_inner())?,
                )?;

                // Store the variable in the variable map
                variables.insert(
                    variable_name.clone(),
                    VariableInstance::new(
                        allocate::VariableInner::Memory(allocation),
                        llvm_ty,
                        variable_type.clone(),
                        variable_name,
                    ),
                );
            },
            StatementVariant::ReturnValue { value } => {
                let ret = match &**value {
                    Some(value) => Some(fetch_value_of_statement(ctx, builder, value.get_inner())?),
                    None => None,
                };

                builder.build_return(ret.as_ref().map(|v| v as &dyn BasicValue))?;
            },
            StatementVariant::FunctionCall(FunctionCall {
                identifier,
                arguments,
            }) => {
                // Fetch the function being called
                // Build the actual function call from the signature
                let called_fn = fetch_function_call(&variables, identifier).map_err(|e| e.inner)?;

                let callable_name = called_fn.callable_name(false);

                // Build a list of arguments from the arguments passed in (this is guaranteed to be checked by the analyzer (except when its not lol))
                let args = build_argument_list(ctx, builder, called_fn.args, arguments)?;

                // Build function call
                builder.build_call(module.get_function(&callable_name).unwrap(), &args, "")?;
            },
            _ => (),
        }
    }

    Ok(())
}

pub fn build_argument_list<'ctx>(
    ctx: &'ctx Context,
    builder: &Builder<'ctx>,
    functions_sig_arguments: FunctionArguments,
    argument_values: &OrdMap<
        FunctionArgumentIdentifier<String, usize>,
        Box<Spanned<StatementVariant>>,
    >,
) -> anyhow::Result<Vec<BasicMetadataValueEnum<'ctx>>>
{
    let argument_list = &functions_sig_arguments.arguments;

    // We should initalize the list with a bunch of None-s symbolizing that an argument has not been passed into that specific slot
    let mut passed_argument_list: Vec<Option<BasicMetadataValueEnum>> =
        vec![None; functions_sig_arguments.arguments.len()];

    for (ident, value) in argument_values.iter() {
        let idx_query = match ident {
            FunctionArgumentIdentifier::Identifier(name) => {
                argument_list.get_full(name).map(|(idx, _, _)| idx)
            },
            FunctionArgumentIdentifier::Order(_) => {
                passed_argument_list
                    .iter_mut()
                    .position(|arg| arg.is_none())
            },
        };

        // Fetch a mutable reference to the slot in the codegen
        // If the index is not found that means that the argument is not present in the function signature
        // this means that there is an invalid amount of arguments or there is an ellipsis present
        let slot: &mut Option<BasicMetadataValueEnum> = {
            if let Some(idx) = idx_query {
                &mut passed_argument_list[idx]
            }
            else if functions_sig_arguments.ellipsis_present {
                passed_argument_list.push(None);
                passed_argument_list.last_mut().unwrap()
            }
            else {
                return Err(CodeGenError::InternalFunctionArgumentCount.into());
            }
        };

        // Enter a value for the slot
        *slot = Some(fetch_value_of_statement(ctx, builder, value)?.into());
    }

    // Iter over all the arguments and unwrap them, if its a None then we should return an error since we failed setting a value to all of the arguments
    Ok(passed_argument_list
        .into_iter()
        .map(|arg| arg.ok_or(CodeGenError::InternalFunctionArgumentCount))
        .collect::<Result<Vec<_>, _>>()?)
}

pub fn store_fn_in_module<'ctx>(
    ctx: &'ctx Context,
    builder: &Builder<'ctx>,
    definition: &FunctionDefinition,
    signature: &FunctionSignature,
    module: &Module<'ctx>,
    is_main: bool,
) -> Result<(), anyhow::Error>
{
    let fn_name = signature.callable_name(is_main);

    // let function = add_function_to_module(ctx, path, name, signature, module, is_main)?;
    let function = module
        .get_function(&fn_name)
        .ok_or(CodeGenError::InternalFunctionNotFound(fn_name))?;

    // Add hints to the compiler
    add_compiler_hints_to_fn(ctx, &definition.compiler_instructions, function)?;

    // Create a basic body for the function
    let entry = ctx.append_basic_block(function, "main");

    // Set the position of the builder
    builder.position_at_end(entry);

    // Parse the function's body
    generate_fn_body(ctx, builder, module, signature, function, &definition.body)?;

    Ok(())
}

pub fn add_function_to_module<'ctx>(
    ctx: &'ctx Context,
    signature: &FunctionSignature,
    module: &Module<'ctx>,
    is_main: bool,
) -> Result<FunctionValue<'ctx>, anyhow::Error>
{
    Ok(module.add_function(
        &signature.callable_name(is_main),
        create_function_type(ctx, signature)?,
        Some({
            match signature.visibility {
                ItemVisibility::Private => common::inkwell::module::Linkage::Internal,
                ItemVisibility::Public => common::inkwell::module::Linkage::External,
                ItemVisibility::Branch => {
                    return Err(CodeGenError::InternalInvalidStructReference.into());
                },
            }
        }),
    ))
}
