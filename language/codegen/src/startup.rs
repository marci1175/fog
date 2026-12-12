use std::collections::HashMap;

use common::{
    anyhow::{self, Result},
    error::codegen::CodeGenError,
    inkwell::{builder::Builder, context::Context, module::Module, targets::TargetMachine},
    parser::GlobalContext,
    tracing::info,
};

use crate::{
    debug::{DebugInformation, create_debug_information},
    items::function::{add_function_to_module, store_fn_in_module},
};

fn get_or_create_module<'a, 'ctx>(
    ctx: &'ctx Context,
    modules: &'a mut HashMap<String, (Module<'ctx>, DebugInformation<'ctx>)>,
    module_name: &str,
    is_optimized: bool,
    target_machine: &TargetMachine,
) -> Result<&'a Module<'ctx>>
{
    if !modules.contains_key(module_name) {
        let module = ctx.create_module(module_name);
        let debug_information = create_debug_information(&module, ctx, is_optimized)?;

        module.set_data_layout(&target_machine.get_target_data().get_data_layout());
        module.set_triple(&target_machine.get_triple());

        modules.insert(module_name.to_string(), (module, debug_information));
    }

    Ok(&modules.get(module_name).unwrap().0)
}

fn declare_imports<'ctx>(
    ctx: &'ctx Context,
    module: &Module<'ctx>,
    global_context: &GlobalContext,
    context_path: &[String],
) -> Result<()>
{
    if let Some(imports) = global_context.ctx_imports.get(context_path) {
        for (name, import) in imports {
            if let common::imports::ImportType::Dependency(path) = import {
                let sig = global_context
                    .function_signatures
                    .get_item(path, name)
                    .ok_or(CodeGenError::InternalImportNotFound(
                        path.clone(),
                        name.clone(),
                    ))?;

                add_function_to_module(ctx, sig, module, false)?;
            }
        }
    }

    Ok(())
}

/// This function is solely for generating the LLVM-IR from the main sourec file.
pub fn start_codegen<'ctx>(
    ctx: &'ctx Context,
    builder: &'ctx Builder<'ctx>,
    global_context: &GlobalContext,
    is_optimized: bool,
    target_machine: &TargetMachine,
    root_path: &[String],
) -> Result<HashMap<String, (Module<'ctx>, DebugInformation<'ctx>)>>
{
    info!("Generating LLVM IR...");

    // Create a map of the available modules.
    // A module is created if its not found in the map. A module contains every function which has the module name as its first item in its path. (ie. module: `foo` contains foo::bar, foo::bar::baz, etc.)
    let mut modules: HashMap<String, (Module, DebugInformation<'ctx>)> = HashMap::new();

    // Create function declerations for the functions present in the global context
    // These work sort of like a promise to the linker / llvm generator, a promise that that function will be defined correctly later
    // currently this only creates a signature definition of the function.
    // This inserts the decleration of the functions into the module.
    for (path, name, sig) in global_context.function_signatures.iter() {
        // Lookup module in module map
        let module_name = path
            .first()
            .ok_or(CodeGenError::InternalItemPathEmpty(name.clone()))?;

        let is_main = path == root_path && name == "main";

        let module =
            get_or_create_module(ctx, &mut modules, module_name, is_optimized, target_machine)?;

        add_function_to_module(ctx, sig, module, is_main)?;
    }

    // Declares external imports in the binary which are linked later. (By clang) These can be used to call ffi functions or from static libraries.
    for (path, name, decl) in global_context.external_declerations.iter() {
        // Lookup module in module map
        let module_name = path
            .first()
            .ok_or(CodeGenError::InternalItemPathEmpty(name.clone()))?;

        match decl {
            common::imports::ExternalDeclerationType::Static(_) => todo!(),
            common::imports::ExternalDeclerationType::Function(sig) => {
                let module = get_or_create_module(
                    ctx,
                    &mut modules,
                    module_name,
                    is_optimized,
                    target_machine,
                )?;

                add_function_to_module(ctx, sig, module, false)?;
            },
        }
    }

    // The function has its appropriate module found, then the function is parsed as a whole.
    // Every function's name must follow a common rule as following.
    // All functions must have their full paths in their name. (ie. foo::bar::baz => define i32 @"foo::bar::baz"...) This helps the linking process later.
    for (path, name, definition) in global_context.function_definitions.iter() {
        // Lookup module in module map
        let module_name = path
            .first()
            .ok_or(CodeGenError::InternalItemPathEmpty(name.clone()))?;

        // This is verified to exist, therefor we can safely unwrap here.
        let signature = global_context
            .function_signatures
            .get_item(path, name)
            .unwrap();

        let is_main = path == root_path && name == "main";

        let module =
            get_or_create_module(ctx, &mut modules, module_name, is_optimized, target_machine)?;

        // Fetch all the imports for this specific context, and if there are any declare the imported functions so that they can be referred to later.
        declare_imports(ctx, module, global_context, path)?;

        // Store function in module when the module is first created
        store_fn_in_module(ctx, builder, definition, signature, module, is_main)?;
    }

    Ok(modules)
}

use common::inkwell::targets::{InitializationConfig, RelocMode, Target};

pub fn initalize_llvm() -> Result<TargetMachine, anyhow::Error>
{
    info!("Initalizing LLVM...");

    // Initalize all target so that they can generate llvm ir
    Target::initialize_all(&InitializationConfig::default());

    let target_triple = TargetMachine::get_default_triple();

    let target = Target::from_triple(&target_triple)
        .map_err(|_| common::anyhow::Error::from(CodeGenError::FaliedToAcquireTargetTriple))?;

    let target_machine = target
        .create_target_machine(
            &target_triple,
            &TargetMachine::get_host_cpu_name().to_string(),
            &TargetMachine::get_host_cpu_features().to_string(),
            common::inkwell::OptimizationLevel::Aggressive,
            RelocMode::Default,
            common::inkwell::targets::CodeModel::Default,
        )
        .unwrap();

    Ok(target_machine)
}
