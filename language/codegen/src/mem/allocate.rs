use std::collections::HashMap;

use common::{
    anyhow::{self, Result, bail, ensure},
    error::{Spanned, codegen::CodeGenError},
    inkwell::{
        builder::Builder,
        context::Context,
        types::{ArrayType, BasicMetadataTypeEnum, BasicTypeEnum},
        values::{
            BasicMetadataValueEnum, BasicValueEnum, InstructionValue, IntValue, PointerValue,
        },
    },
    parser::{StatementVariant, UniqueId},
    ty::Type,
};

pub fn allocate_string<'a>(
    builder: &'a Builder<'_>,
    i8_type: common::inkwell::types::IntType<'a>,
    string_buffer: String,
) -> Result<(PointerValue<'a>, ArrayType<'a>)>
{
    // Create a buffer from the String
    let mut string_bytes = string_buffer.as_bytes().to_vec();

    // If the last byte is not a null byte we automaticly add the null byte
    if let Some(last_byte) = string_bytes.last() {
        // Check if the last byte is not a null byte
        if *last_byte != 0 {
            // Push the \0 byte
            string_bytes.push(0);
        }
    }
    // Create a Sized array type with every element being an i8
    let sized_array_ty = i8_type.array_type(string_bytes.len() as u32);

    // Allocate the Array based on its type
    let buffer_ptr = builder.build_alloca(sized_array_ty, "string_buffer")?;

    // Create a String array from the byte values of the string and the array
    let str_array = i8_type.const_array(
        string_bytes
            .iter()
            .map(|byte| i8_type.const_int(*byte as u64, false))
            .collect::<Vec<IntValue>>()
            .as_slice(),
    );

    // Store the array in the buffer ptr
    builder.build_store(buffer_ptr, str_array)?;

    // Return the buffer's ptr
    Ok((buffer_ptr, sized_array_ty))
}

/// Creates a new variable from a `TypeDiscriminant`.
/// It is UB to access the value of the variable created here before initilazing it with actual data.
pub fn create_new_variable<'a, 'b>(
    ctx: &'a Context,
    builder: &'a Builder<'_>,
    var_name: &str,
    var_type: &Type,
    var_id: Option<UniqueId>,
    allocation_table: &HashMap<UniqueId, PointerValue<'a>>,
) -> Result<(PointerValue<'a>, BasicMetadataTypeEnum<'a>)>
{
    // Turn a `TypeDiscriminant` into an LLVM type
    let var_type = var_type.to_basic_type_enum(ctx)?;

    // Check if we have already pre-allocated the variable
    // If yes, we should return the pointer to the pre-allocated variable
    if let Some(var_id) = var_id
        && let Some(ptr) = allocation_table.get(&var_id)
    {
        return Ok((*ptr, var_type.into()));
    }
    // If no, just allocate a new one
    // This assumes that we are not in a loop.
    // Allocate an instance of the converted type
    let v_ptr = builder.build_alloca(var_type, var_name)?;

    // Return the pointer of the allocation and the type
    Ok((v_ptr, var_type.into()))
}

pub fn create_allocation_table<'ctx>(
    ctx: &'ctx Context,
    builder: &'ctx Builder<'_>,
    parsed_tokens: &[Spanned<StatementVariant>],
) -> anyhow::Result<HashMap<UniqueId, PointerValue<'ctx>>>
{
    // Create allocation table to store the allocation in later
    let mut allocation_table: HashMap<UniqueId, PointerValue> = HashMap::new();

    for tkn_inst in parsed_tokens {
        // Inner token
        let tkn = &tkn_inst.inner;

        // If a NewVariable was created in the loop pre-allocate it
        // We dont need to preallocate variabled for functions called by this since they get deallocated automaticly.
        if let StatementVariant::NewVariable {
            variable_name,
            variable_type,
            variable_value: _,
            variable_id,
            is_mutable: _,
        } = tkn
        {
            // Allocate the variable here
            // We can ignore the initial value of the variable since NewVariables will be interpreted as setvalue for the variables preallocated.
            let variable_pointer = builder.build_alloca(
                variable_type.to_basic_type_enum(ctx)?,
                &format!("alloca_table_{variable_name}"),
            )?;

            // Store the pointer to the allocated variable
            allocation_table.insert(*variable_id, variable_pointer);
        }
    }

    Ok(allocation_table)
}

/// This type represents a variable in the codegen stage.
#[derive(Debug, Clone)]
pub struct VariableInstance<'ctx>
{
    /// The pointer to the allocation where this variable is allocated.
    _inner: VariableInner<'ctx>,
    /// The type of this variable. This is used when writing or reading from this variable.
    ty: BasicTypeEnum<'ctx>,
    /// The name of the variable
    name: &'ctx str,
}

#[derive(Debug, Clone)]
pub enum VariableInner<'ctx>
{
    SSA(BasicValueEnum<'ctx>),
    Memory(PointerValue<'ctx>),
}

impl<'ctx> VariableInstance<'ctx>
{
    pub fn new(_inner: VariableInner<'ctx>, ty: BasicTypeEnum<'ctx>, name: &'ctx str) -> Self
    {
        Self { _inner, ty, name }
    }

    pub fn load(&self, builder: &'ctx Builder<'_>) -> anyhow::Result<BasicValueEnum<'ctx>>
    {
        Ok(match self._inner {
            VariableInner::SSA(inner) => inner,
            VariableInner::Memory(ptr) => builder.build_load(self.ty, ptr, self.name)?,
        })
    }

    pub fn store(
        &self,
        builder: &'ctx Builder<'_>,
        value: BasicValueEnum<'ctx>,
    ) -> anyhow::Result<InstructionValue<'ctx>>
    {
        match self._inner {
            VariableInner::SSA(_) => bail!("Cannot store a value in an SSA value!"),
            VariableInner::Memory(pointer_value) => {
                // Ensure we are storing a value thats compatible with the type of this variable
                if self.ty != value.get_type() {
                    return Err(CodeGenError::InternalVariableStoreTypeMismatch.into());
                }

                Ok(builder.build_store(pointer_value, value)?)
            },
        }
    }
}
