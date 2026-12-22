use common::{
    anyhow,
    inkwell::{builder::Builder, context::Context, values::BasicValueEnum},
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
        } => {
            match &**referenced_item {
                common::analyzer::ResolvedItemReference::Variable => todo!(),
                common::analyzer::ResolvedItemReference::Type(custom_item) => todo!(),
                common::analyzer::ResolvedItemReference::Function(function_signature) => todo!(),
                common::analyzer::ResolvedItemReference::Static(_) => todo!(),
                common::analyzer::ResolvedItemReference::Placeholder => todo!(),
            }

            todo!()
        },
        StatementVariant::NewVariable {
            variable_name: _,
            variable_type: _,
            variable_value: _,
            variable_id: _,
            is_mutable: _,
        } => todo!(),
        StatementVariant::BasicReference { identifier: _ } => todo!(),
        StatementVariant::ArrayReference {
            variable_reference: _,
            index: _,
        } => todo!(),
        StatementVariant::FieldAccess {
            variable_reference: _,
            field_name: _,
        } => todo!(),
        StatementVariant::Value(value) => value.into_inkwell_value(builder, ctx),
        StatementVariant::TypeCast(_spanned, _) => todo!(),
        StatementVariant::MathematicalExpression {
            lhs: _,
            symbol: _,
            rhs: _,
        } => todo!(),
        StatementVariant::NegateValue(_spanned) => todo!(),
        StatementVariant::FunctionCall(FunctionCall {
            identifier: _,
            arguments: _,
        }) => todo!(),
        StatementVariant::SetValue {
            receiver: _,
            value: _,
        } => todo!(),
        StatementVariant::ModifyValueArithmetic {
            receiver: _,
            symbol: _,
            value: _,
        } => todo!(),
        StatementVariant::ReturnValue { value: _ } => todo!(),
        StatementVariant::Comparison {
            lhs: _,
            ord: _,
            rhs: _,
        } => todo!(),
        StatementVariant::LogicalOperation {
            lhs: _,
            op: _,
            rhs: _,
        } => todo!(),
        StatementVariant::If(_) => todo!(),
        StatementVariant::CodeBlock(_spanneds) => todo!(),
        StatementVariant::Grouping { inner_expr: _ } => todo!(),
        StatementVariant::Loop(_spanneds) => todo!(),
        StatementVariant::While {
            condition: _,
            body: _,
        } => todo!(),
        StatementVariant::ControlFlow(_control_flow_type) => todo!(),
        StatementVariant::ArrayInitialization { values: _ } => todo!(),
        StatementVariant::GetPointerTo(_spanned) => todo!(),
        StatementVariant::DerefPointer(_spanned) => todo!(),
    }
}
