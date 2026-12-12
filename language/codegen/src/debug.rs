use common::{
    anyhow::{self, Result},
    error::codegen::CodeGenError,
    get_unique_id,
    indexmap::IndexMap,
    inkwell::{
        context::Context,
        debug_info::{
            AsDIScope, DICompileUnit, DIFile, DIFlagsConstants, DIScope, DIType, DWARFEmissionKind,
            DWARFSourceLanguage, DebugInfoBuilder,
        },
        llvm_sys::{
            core::LLVMDisposeMessage,
            error::LLVMDisposeErrorMessage,
            target::{LLVMABIAlignmentOfType, LLVMDisposeTargetData, LLVMStoreSizeOfType},
            target_machine::{
                LLVMCodeGenOptLevel, LLVMCodeModel, LLVMCreateTargetDataLayout,
                LLVMCreateTargetMachine, LLVMDisposeTargetMachine, LLVMGetDefaultTargetTriple,
                LLVMGetTargetFromTriple, LLVMRelocMode,
            },
        },
        module::Module,
        types::AsTypeRef,
        values::BasicValue,
    },
    items::Type,
    parser::{CustomItem, FunctionDefinition, FunctionSignature},
};
use std::{
    ffi::{CStr, CString},
    ptr,
    rc::Rc,
};

/// Stores the DebugInformation type equivalents of the passed in [`Type`]s.
pub fn generate_debug_inforamtion_types<'ctx>(
    ctx: &'ctx Context,
    module: &Module<'ctx>,
    types_buffer: &mut Vec<common::inkwell::debug_info::DIType<'ctx>>,
    debug_info_builder: &DebugInfoBuilder<'ctx>,
    type_discriminants: Vec<Type>,
    custom_types: Rc<IndexMap<String, CustomItem>>,
    scope: DIScope<'ctx>,
    file: DIFile<'ctx>,
    unique_id_source: &mut usize,
) -> Result<()>
{
    for type_disc in type_discriminants {
        let di_ty = generate_debug_type_from_type_disc(
            ctx,
            module,
            debug_info_builder,
            custom_types.clone(),
            type_disc,
            scope,
            file,
            unique_id_source,
        )?;

        types_buffer.push(di_ty);
    }

    Ok(())
}

/// Generates a debug type from a [`Type`].
/// This can be used to generate debug information, which can be added into the llvm-ir.
pub fn generate_debug_type_from_type_disc<'ctx>(
    ctx: &'ctx Context,
    module: &Module<'ctx>,
    debug_info_builder: &DebugInfoBuilder<'ctx>,
    custom_types: Rc<IndexMap<String, CustomItem>>,
    type_disc: Type,
    scope: DIScope<'ctx>,
    file: DIFile<'ctx>,
    unique_id_source: &mut usize,
) -> Result<DIType<'ctx>>
{
    let debug_type = match type_disc.clone() {
        Type::Array { ty, len } => {
            let inner_ty_disc = *ty;

            let inner_type = get_basic_debug_type_from_ty(
                debug_info_builder,
                custom_types.clone(),
                inner_ty_disc.clone(),
            )?;

            debug_info_builder
                .create_array_type(
                    inner_type.as_type(),
                    (inner_ty_disc.sizeof() * len) as u64,
                    inner_type.as_type().get_align_in_bits(),
                    &[0..len as i64],
                )
                .as_type()
        },
        Type::Struct {
            name,
            fields,
            attributes: _,
        } => {
            let mut struct_field_types: Vec<DIType> = Vec::new();

            let type_discs = fields
                .iter()
                .map(|(_, val)| val.clone())
                .collect::<Vec<Type>>();

            // Call the function recursively
            generate_debug_inforamtion_types(
                ctx,
                module,
                &mut struct_field_types,
                debug_info_builder,
                type_discs,
                custom_types.clone(),
                scope,
                file,
                unique_id_source,
            )?;

            let struct_type = type_disc
                .to_basic_type_enum(ctx)
                .unwrap()
                .ok_or(CodeGenError::InternalVoidTypeVariable)?
                .into_struct_type();

            let (size_bits, align_bits) = unsafe {
                let target_triple = LLVMGetDefaultTargetTriple();

                let mut target = ptr::null_mut();
                let mut error_message = ptr::null_mut();

                // Get target from triple
                let target_triple_result =
                    LLVMGetTargetFromTriple(target_triple, &mut target, &mut error_message);

                if target_triple_result != 0 {
                    // Failed to get target
                    let c_str = CStr::from_ptr(error_message);

                    LLVMDisposeMessage(error_message);
                    LLVMDisposeMessage(target_triple);

                    return Err(anyhow::Error::msg(format!(
                        "An error occured while getting the target: {}",
                        c_str.to_string_lossy()
                    )));
                }

                let features = CString::new("").unwrap();
                let generic = CString::new("generic").unwrap();

                let target_machine = LLVMCreateTargetMachine(
                    target,
                    target_triple,
                    generic.as_ptr(),
                    features.as_ptr(),
                    LLVMCodeGenOptLevel::LLVMCodeGenLevelDefault,
                    LLVMRelocMode::LLVMRelocDefault,
                    LLVMCodeModel::LLVMCodeModelDefault,
                );

                let layout = LLVMCreateTargetDataLayout(target_machine);

                let struct_type = struct_type.as_type_ref();

                let ty_size = LLVMStoreSizeOfType(layout, struct_type);
                let alignment = LLVMABIAlignmentOfType(layout, struct_type);

                // Free memory allocated by unsafe calls
                LLVMDisposeMessage(target_triple);
                LLVMDisposeErrorMessage(error_message);
                LLVMDisposeTargetMachine(target_machine);
                LLVMDisposeTargetData(layout);

                (ty_size, alignment)
            };

            debug_info_builder
                .create_struct_type(
                    scope,
                    &name,
                    file,
                    69,
                    size_bits,
                    align_bits,
                    DIFlagsConstants::ZERO,
                    None,
                    &struct_field_types,
                    DWARFSourceLanguage::C as u32,
                    None,
                    &get_unique_id(unique_id_source).to_string(),
                )
                .as_type()
        },
        _ => {
            get_basic_debug_type_from_ty(debug_info_builder, custom_types.clone(), type_disc)?
                .as_type()
        },
    };

    Ok(debug_type)
}

/// Creates a basic debug type from a simple type.
/// A simple type is basically any primitive which encoding is int or uint.
fn get_basic_debug_type_from_ty<'ctx>(
    debug_info_builder: &DebugInfoBuilder<'ctx>,
    _custom_types: Rc<IndexMap<String, CustomItem>>,
    type_disc: Type,
) -> Result<common::inkwell::debug_info::DIBasicType<'ctx>>
{
    let debug_type = debug_info_builder.create_basic_type(
        &type_disc.to_string(),
        type_disc.sizeof() as u64,
        type_disc.get_dwarf_encoding(),
        DIFlagsConstants::ZERO,
    )?;

    Ok(debug_type)
}

/// Creates a subprogram from a [`FunctionDefinition`] which can be used later to create a debug signatures and information.
/// Please note that this function should only really be used when compiling a debug build by the user.
pub fn create_subprogram_debug_information<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    custom_types: Rc<IndexMap<String, CustomItem>>,
    is_optimized: bool,
    debug_info_builder: &DebugInfoBuilder<'ctx>,
    debug_info_file: DIFile<'ctx>,
    debug_scope: DIScope<'ctx>,
    unique_id_source: &mut usize,
    function_name: &str,
    _function_definition: &FunctionDefinition,
    function_sig: &FunctionSignature,
    return_type: Type,
) -> Result<common::inkwell::debug_info::DISubprogram<'ctx>>
{
    let debug_return_type = if return_type == Type::Void {
        None
    }
    else {
        Some(generate_debug_type_from_type_disc(
            context,
            module,
            debug_info_builder,
            custom_types.clone(),
            return_type,
            debug_scope,
            debug_info_file,
            unique_id_source,
        )?)
    };

    let mut param_types: Vec<common::inkwell::debug_info::DIType<'ctx>> = Vec::new();

    generate_debug_inforamtion_types(
        context,
        module,
        &mut param_types,
        debug_info_builder,
        function_sig
            .args
            .arguments
            .iter()
            .map(|(_key, value)| value.0.clone())
            .collect::<Vec<Type>>(),
        custom_types.clone(),
        debug_scope,
        debug_info_file,
        unique_id_source,
    )?;

    let debug_subroutine_type: common::inkwell::debug_info::DISubroutineType<'_> =
        debug_info_builder.create_subroutine_type(
            debug_info_file,
            debug_return_type,
            &param_types,
            DIFlagsConstants::ZERO,
        );

    Ok(debug_info_builder.create_function(
        debug_scope,
        function_name,
        None,
        debug_info_file,
        69,
        debug_subroutine_type,
        true,
        true,
        69,
        DIFlagsConstants::ZERO,
        is_optimized,
    ))
}

#[derive(Debug)]
pub struct DebugInformation<'ctx>
{
    pub scope: DIScope<'ctx>,
    pub file: DIFile<'ctx>,
    pub info_builder: DebugInfoBuilder<'ctx>,
    pub info_compile_unit: DICompileUnit<'ctx>,
}

pub fn create_debug_information<'ctx>(
    module: &Module<'ctx>,
    context: &'ctx Context,
    is_optimized: bool,
) -> Result<DebugInformation<'ctx>, anyhow::Error>
{
    let (debug_info_builder, debug_info_compile_uint) = module.create_debug_info_builder(
        false,
        DWARFSourceLanguage::C,
        module.get_name().to_str()?,
        "<UNUSED>",
        &format!(
            "Fog (ver.: {}) with LLVM {}",
            env!("CARGO_PKG_VERSION"),
            env!("LLVM_VERSION")
        ),
        is_optimized,
        "",
        1,
        "",
        {
            if is_optimized {
                DWARFEmissionKind::LineTablesOnly
            }
            else {
                DWARFEmissionKind::Full
            }
        },
        0,
        false,
        !is_optimized,
        "",
        "",
    );
    let dbg_version = context.i32_type().const_int(1, false);
    let dbg_version_md = context.metadata_node(&[dbg_version.as_basic_value_enum().into()]);

    module
        .add_global_metadata("llvm.debug.version", &dbg_version_md)
        .unwrap();

    let debug_info_file = debug_info_compile_uint.get_file();
    let debug_scope = debug_info_file.as_debug_info_scope();

    Ok(DebugInformation {
        scope: debug_scope,
        file: debug_info_file,
        info_builder: debug_info_builder,
        info_compile_unit: debug_info_compile_uint,
    })
}
