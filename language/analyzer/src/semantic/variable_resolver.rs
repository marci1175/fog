use common::{
    analyzer::{IdentifierMap, ResolvedItemReference, VariableMap}, anyhow, error::{Spanned, analyzer::AnalyzerError, parser::ParserError}, parser::{FunctionCall, FunctionSignature, StatementVariant}, ty::Type,
};

pub fn resolve_identifiers(
    identifier_map: IdentifierMap,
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
                        statement.inner = StatementVariant::InternalCheckedReference {
                            identifier: identifier.clone(),
                            referenced_item: Box::new(identifier_map.lookup_ident(
                                errors,
                                *statement.get_span(),
                                identifier,
                            )),
                        };
                    }

                    Ok(true)
                })?;
            },
        }
    }

    Ok(())
}

///
/// This function aims to resolve function that should be called from a [`StatementVariant`].
///
///
/// There needs to be some sort of reordering of the function calls made in the IR representation, due to functions such as `foo.bar.baz(...).bay(...)`.
/// In this case since function `baz` has the signature of `baz(this)`, with the representation of such: `bay(baz(foo.bar, ...), ...)`.
///
/// If an implemented function does not have `this` as its argument the ir representation could look like this:
/// ```fog
/// foo.bar.baz(a, b) => <type of the bar field>::baz(a, b)
/// ```
///
/// In order to fetch the functions called we need the list of variables available since a variable can be a struct which has a function implemented.
///
/// This function outputs a newly reconstructed, reordered version of the original function call.
///
pub fn resolve_function_call(
    ident_map: &IdentifierMap,
    function_call: &FunctionCall,
) -> anyhow::Result<FunctionCall>
{
    /*
        There are only a limited count of ways to call a function.
        foo()
        foo.bar()
        (foo.bar().baz()).bar()
        Function signatures as a variable type are not supported currently.
    */

    let call_arguments = &function_call.arguments;

    match function_call.identifier.get_inner() {
        // If this is a simple function call the identifier should already be checked and resolved by the analyzer.
        StatementVariant::InternalCheckedReference {
            referenced_item, ..
        } => {
            if let Some(_) = referenced_item.try_as_function_ref() {
                return Ok(function_call.clone());
            }
            else {
                // return Err(AnalyzerError::ItemNotFunction.into());
            }
        },
        StatementVariant::FieldAccess {
            variable_reference,
            field_name,
        } => {},
        // By default we should ignore it (might have to return an error instead)
        _ => (),
    };

    todo!()
}

pub fn fetch_struct_field(
    variable_map: &VariableMap,
    reference: &Spanned<StatementVariant>,
    errors: &mut Vec<Spanned<anyhow::Error>>,
) -> anyhow::Result<Type>
{
    match reference.get_inner() {
        StatementVariant::FieldAccess {
            variable_reference,
            field_name,
        } => {
            let field = fetch_struct_field(variable_map, variable_reference, errors)?;

            // Check if the returned type has the field specified (`field_name`)
            let member = field
                .has_member(&*field_name)
                .ok_or(AnalyzerError::ItemFieldNotFound)?;

            // Return the fetched member
            return match member {
                common::ty::MemberType::Field(f) => Ok(f.clone()),
                common::ty::MemberType::Function(function_signature) => {
                    Ok(function_signature.return_type.clone())
                },
            };
        },
        StatementVariant::InternalCheckedReference {
            identifier,
            referenced_item,
        } => {
            return Ok(match &**referenced_item {
                ResolvedItemReference::Variable => {
                    // It is promised by using an internal checked reference that the reference is present in the correct identifier map
                    (**variable_map.get(identifier).unwrap()).clone()
                },
                ResolvedItemReference::Function(function_signature) => {
                    function_signature.return_type.clone()
                },

                _ => {
                    errors.push(reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()));

                    // Return a placeholde so that the compilation can continue
                    Type::Placeholder
                },
            });
        },
        StatementVariant::Grouping { inner_expr } => {
            return fetch_struct_field(variable_map, inner_expr, errors);
        }

        // Unsupported expression in the field access
        _ => {
            errors.push(reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()));

            Ok(Type::Placeholder)
        },
    }
}
