use common::{
    anyhow,
    inkwell::{
        context::Context,
        values::{BasicValue, BasicValueEnum},
    },
    parser::StatementVariant,
};

pub fn fetch_value_of_statement<'ctx>(
    ctx: &Context,
    stmt: &StatementVariant,
) -> anyhow::Result<BasicValueEnum<'ctx>>
{
    todo!()
}
