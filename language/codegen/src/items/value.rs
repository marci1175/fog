use common::{
    anyhow,
    inkwell::{
        builder::Builder,
        context::Context,
        values::{BasicValue, BasicValueEnum},
    },
    parser::{FunctionCall, StatementVariant},
};

/// This function allocated a new value and stores the value in the allocation.
/// After the write this allocation is read and returned.
pub fn fetch_value_of_statement<'ctx>(
    ctx: &'ctx Context,
    builder: &Builder<'ctx>,
    stmt: &StatementVariant,
) -> anyhow::Result<BasicValueEnum<'ctx>>
{
    match stmt {
        StatementVariant::InternalCheckedReference {
            identifier,
            referenced_item,
        } => todo!(),
        StatementVariant::NewVariable {
            variable_name,
            variable_type,
            variable_value,
            variable_id,
            is_mutable,
        } => todo!(),
        StatementVariant::BasicReference { identifier } => todo!(),
        StatementVariant::ArrayReference {
            variable_reference,
            index,
        } => todo!(),
        StatementVariant::FieldAccess {
            variable_reference,
            field_name,
        } => todo!(),
        StatementVariant::Value(value) => value.into_inkwell_value(builder, ctx),
        StatementVariant::TypeCast(spanned, _) => todo!(),
        StatementVariant::MathematicalExpression { lhs, symbol, rhs } => todo!(),
        StatementVariant::NegateValue(spanned) => todo!(),
        StatementVariant::FunctionCall(FunctionCall {
            identifier,
            arguments,
        }) => todo!(),
        StatementVariant::SetValue { receiver, value } => todo!(),
        StatementVariant::ModifyValueArithmetic {
            receiver,
            symbol,
            value,
        } => todo!(),
        StatementVariant::ReturnValue { value } => todo!(),
        StatementVariant::Comparison { lhs, ord, rhs } => todo!(),
        StatementVariant::LogicalOperation { lhs, op, rhs } => todo!(),
        StatementVariant::If(_) => todo!(),
        StatementVariant::CodeBlock(spanneds) => todo!(),
        StatementVariant::Grouping { inner_expr } => todo!(),
        StatementVariant::Loop(spanneds) => todo!(),
        StatementVariant::While { condition, body } => todo!(),
        StatementVariant::ControlFlow(control_flow_type) => todo!(),
        StatementVariant::ArrayInitialization { values } => todo!(),
        StatementVariant::GetPointerTo(spanned) => todo!(),
        StatementVariant::DerefPointer(spanned) => todo!(),
    }
}
