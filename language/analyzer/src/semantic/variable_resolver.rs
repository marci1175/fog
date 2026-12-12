use common::{
    analyzer::ResolvedItemReference,
    anyhow::{self, Error},
    error::{Spanned, analyzer::AnalyzerError, parser::ParserError},
    items::Type,
    parser::{FunctionCall, FunctionSignature, IdentifierMap, StatementVariant},
};

pub fn resolve_identifiers(
    identifier_map: IdentifierMap<Box<Type>>,
    body: &mut Vec<Spanned<StatementVariant>>,
    errors: &mut Vec<Spanned<anyhow::Error>>,
) -> anyhow::Result<()>
{
    for stmt in body {
        match stmt.get_inner() {
            // Store every variable we have created in the function body.
            // This makes sure that if an ident is referenced
            // we can first check if the reference is to a variable and then check if its something we have imported
            StatementVariant::NewVariable {
                variable_type,
                variable_name,
                ..
            } => {
                identifier_map
                    .variable_map
                    .insert(variable_name.clone(), variable_type.clone());
            },
            // If the token is anything other then a new variable
            // then we can iterate over that statement and its children statement and
            // create RawReference instances from the identifiers.
            _ => {
                stmt.map_mut_child_statements(&mut |statement| {
                    // Maps all the identifiers even in function (names/identifiers)
                    // There shouldnt be any exceptions where we should stop parsing as everything (that involves variables) resolves directly to a BasicReference
                    if let StatementVariant::BasicReference { identifier } = statement.get_inner() {
                        let lookup_result = identifier_map.lookup_ident(identifier);

                        let referenced_item = match lookup_result {
                            Ok(reference) => reference,
                            Err(error) => {
                                // Store the error that got returned with the span of the statement
                                errors.push(statement.rewrap_value(error));

                                // Return a placeholder reference so that the analyzer can continue
                                ResolvedItemReference::Placeholder
                            },
                        };

                        statement.inner = StatementVariant::InternalCheckedReference {
                            identifier: identifier.clone(),
                            referenced_item: Box::new(referenced_item),
                        };
                    }

                    Ok(true)
                })?;
            },
        }
    }

    Ok(())
}
