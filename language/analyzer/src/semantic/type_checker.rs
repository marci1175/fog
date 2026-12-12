use common::{
    analyzer::VariableMap,
    anyhow,
    error::{Spanned, parser::ParserError},
    parser::{FunctionCall, StatementVariant},
    ty::Type,
};

use crate::semantic::type_resolver::resolve_statement_type;

/// Performs a primitive type check in the statement.
pub fn primitive_type_check(
    stmt: &mut Spanned<StatementVariant>,
    errors: &mut Vec<Spanned<anyhow::Error>>,
    variable_map: &VariableMap,
) -> anyhow::Result<()>
{
    // Iterate over all the statements in the body and their child statements
    stmt.map_mut_child_statements(&mut |stmt| {
        // Create a basic ruleset that applies to all of the statements
        // ie. the expression present in the if statement as its condition should return boolean value.
        match &stmt.inner {
            StatementVariant::If(inner) => {
                match resolve_statement_type(&inner.condition, variable_map, errors) {
                    Ok(returned_ty) => {
                        if &*returned_ty != &Type::Boolean {
                            errors.push(
                                inner
                                    .condition
                                    .rewrap_value(ParserError::ConditionBooleanRequired.into()),
                            );
                        }
                    },
                    Err(err) => {
                        errors.push(stmt.rewrap_value(err));
                    },
                }
            },
            StatementVariant::While { condition, .. } => {
                match resolve_statement_type(&condition, variable_map, errors) {
                    Ok(returned_ty) => {
                        if &*returned_ty != &Type::Boolean {
                            errors.push(
                                condition
                                    .rewrap_value(ParserError::ConditionBooleanRequired.into()),
                            );
                        }
                    },
                    Err(err) => {
                        errors.push(stmt.rewrap_value(err));
                    },
                }
            },
            StatementVariant::FunctionCall(FunctionCall {
                identifier,
                arguments,
            }) => {
                // Lookup signature and check types
                let function = resolve_statement_type(&identifier, variable_map, errors)?;

                
            },

            _ => (),
        }

        // Always recurse
        Ok(true)
    })?;

    return Ok(());
}
