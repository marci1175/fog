use common::{
    anyhow,
    inkwell::{attributes::Attribute, context::Context, values::FunctionValue},
    items::OrdSet,
    parser::CompilerInstruction,
};

pub fn add_compiler_hints_to_fn(
    context: &Context,
    compiler_hints: &OrdSet<CompilerInstruction>,
    function: FunctionValue<'_>,
) -> anyhow::Result<()>
{
    for hint in compiler_hints.iter() {
        function.add_attribute(
            common::inkwell::attributes::AttributeLoc::Function,
            hint.into_llvm_attribute(&context)?,
        );
    }

    Ok(())
}
