use std::{collections::HashMap, ops::Add};

use common::{
    analyzer::fetch_function_call, anyhow, codegen::allocate::{self, VariableInstance}, error::{Spanned, codegen::CodeGenError}, inkwell::{
        builder::Builder,
        context::Context,
        module::Module,
        types::{AnyType, BasicMetadataTypeEnum, BasicType, FunctionType},
        values::{BasicValue, FunctionValue},
    }, parser::{
        FunctionCall, FunctionDefinition, FunctionSignature, ItemVisibility, StatementVariant,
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
    signature: &FunctionSignature,
    function: FunctionValue<'ctx>,
    body: &[Spanned<StatementVariant>],
) -> anyhow::Result<()>
{
    // Create a list of the variables available.
    // This list is not for checking for code validness. (Thats the job of the analyzer)
    let mut variables: HashMap<String, VariableInstance> = HashMap::new();

    // Load the arguments into the variable map
    for (idx, (name, _)) in signature.args.arguments.iter().enumerate() {
        let argument = function
            .get_nth_param(idx as u32)
            .ok_or(CodeGenError::InternalFunctionArgumentCount)?;

        variables.insert(
            name.clone(),
            VariableInstance::new(
                allocate::VariableInner::SSA(argument),
                argument.get_type(),
                &*name,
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
                let variable_type = variable_type
                    .to_basic_type_enum(&ctx)?
                    .ok_or(CodeGenError::InternalVoidTypeVariable)?;
                let allocation = builder.build_alloca(variable_type, *&variable_name)?;
                builder.build_store(
                    allocation,
                    fetch_value_of_statement(&ctx, builder, variable_value.get_inner())?,
                )?;

                // Store the variable in the variable map
                variables.insert(
                    variable_name.clone(),
                    VariableInstance::new(
                        allocate::VariableInner::Memory(allocation),
                        variable_type,
                        &*variable_name,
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
                // fetch_function_call(&variables, &*identifier);
            },
            _ => (),
        }
    }

    Ok(())
}

pub fn store_fn_in_module<'ctx>(
    ctx: &'ctx Context,
    builder: &Builder<'ctx>,
    path: &[String],
    name: &str,
    definition: &FunctionDefinition,
    signature: &FunctionSignature,
    module: &Module<'ctx>,
    is_main: bool,
) -> Result<(), anyhow::Error>
{
    let function = module.add_function(
        &if is_main {
            String::from("main")
        }
        else {
            path.join("::").add(&format!("::{name}"))
        },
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
    );

    // Add hints to the compiler
    add_compiler_hints_to_fn(ctx, &definition.compiler_instructions, function)?;

    // Create a basic body for the function
    let entry = ctx.append_basic_block(function, "main");

    // Set the position of the builder
    builder.position_at_end(entry);

    // Parse the function's body
    generate_fn_body(ctx, builder, signature, function, &definition.body)?;

    Ok(())
}
