use common::{
    analyzer::{ResolvedItemReference, fetch_function_call, fetch_struct_field},
    anyhow,
    error::{Spanned, analyzer::AnalyzerError},
    items::{NotNan, Type, Value},
    parser::{
        CustomItem, FunctionArgumentIdentifier, FunctionCall, FunctionSignature, StatementVariant,
        VariableMap,
    },
};

use crate::semantic::control_flow_resolver::verify_control_flow;

#[macro_export]
macro_rules! create_conversion_chain {
    {
        // The destination type we are trying to convert the current value to
        $destination_ty_var:ident,
        // The actual referece to the value we are trying to modify.
        $modifyable_value:ident,
        // A copy of the value's inner value we are modifying
        $raw_value:ident,
        // The original value's type
        $original_value_ty:ty,
        // The conversion types we can handle via this macro, this basically sets what kind of conversions do we allow.
        $((
            // The type destination in the rust language
            $destination_ty:ident,
            // The type destination in a type represented by the actual source code.
            $destination_value_ty:ty
        ),)*
    } => {
        $(
            // If the destination type we want to convert to matches a type insid the allowed conversions
            if $destination_ty_var == Type::$destination_ty {
                // Try creating a new value of the destination type from the raw value of the value we are trying to convert
                match <$destination_value_ty>::try_from($raw_value) {
                    // If the conversion was successful, modify the value through the mutable reference and exit
                    Ok(converted_val) => {
                        // Modify through the mutable reference
                        *$modifyable_value = Value::$destination_ty(converted_val);
                    }
                    // If the conversion was not possible, return an error
                    Err(_) => {
                        return Err(AnalyzerError::UnsupportedValueByType(Box::new($modifyable_value.clone()), Box::new($destination_ty_var)).into());
                    }
                }

                return Ok(());
            }
        )*
    };
}

/// This function is only ran on values which do not have a type cast. (ie. the user did not specifically cast the value to a specific type.)
fn resize(dest_ty: Type, value: &mut Value) -> anyhow::Result<()>
{
    // Get original value's type
    let original_ty = value.get_type();

    // If the original value is not a number return an error
    if !(original_ty.is_float() || original_ty.is_int() || original_ty.is_uint()) {
        return Err(AnalyzerError::InternalValueNotNumerical(Box::new(original_ty)).into());
    }

    // If the original type matches the desitnation type then we dont have to do anything really, we can just return Ok
    if original_ty == dest_ty {
        return Ok(());
    }

    // Only the numerical value's size needs to be figured out as the numbers type is resolved unlike their size. (Except int to uint)
    match value.clone() {
        Value::F64(_) => {
            // If a value is parsed as an f64 it cannot be casted to anything else without data loss.
            if original_ty != dest_ty {
                return Err(AnalyzerError::UnsupportedValueByType(
                    Box::new(value.clone()),
                    Box::new(dest_ty),
                )
                .into());
            }
        },
        Value::U64(val) => {
            create_conversion_chain! {
                dest_ty, value, val, u64,
                (I64, i64),
            };

            // The macro produces code that should automatically return, so if the code executes favourably this error will never be returned.
            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },
        Value::F32(val) => {
            if dest_ty == Type::F64 {
                // Cast the inner value (this cannot really return an error since we are already dereferencing a type that is NotNan<T>)
                *value = Value::F64(NotNan::new(*val as f64)?);

                return Ok(());
            }

            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },
        Value::U32(val) => {
            create_conversion_chain! {
                dest_ty, value, val, u32,
                (I32, i32),
                (I64, i64),
                (U64, u64),
            };

            // The macro produces code that should automatically return, so if the code executes favourably this error will never be returned.
            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },
        Value::F16(val) => {
            if dest_ty == Type::F64 {
                // Cast the inner value (this cannot really return an error since we are already dereferencing a type that is NotNan<T>)
                *value = Value::F64(NotNan::new(*val as f64)?);

                return Ok(());
            }
            else if dest_ty == Type::F32 {
                // Cast the inner value (this cannot really return an error since we are already dereferencing a type that is NotNan<T>)
                *value = Value::F32(NotNan::new(*val as f32)?);

                return Ok(());
            }

            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },
        Value::U16(val) => {
            create_conversion_chain! {
                dest_ty, value, val, u16,
                (I16, i16),
                (I32, i32),
                (I64, i64),
                (U32, u32),
                (U64, u64),
            };

            // The macro produces code that should automatically return, so if the code executes favourably this error will never be returned.
            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },
        Value::U8(val) => {
            create_conversion_chain! {
                dest_ty, value, val, u8,
                (I16, i16),
                (I32, i32),
                (I64, i64),
                (U16, u16),
                (U32, u32),
                (U64, u64),
            };

            // The macro produces code that should automatically return, so if the code executes favourably this error will never be returned.
            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },

        // These are usually not emitted by the AST parser.
        // Negative numbers are parsed as NegateValue(uint)
        Value::I64(_) => {
            if original_ty != dest_ty {
                return Err(AnalyzerError::UnsupportedValueByType(
                    Box::new(value.clone()),
                    Box::new(dest_ty),
                )
                .into());
            }
        },
        Value::I32(val) => {
            create_conversion_chain! {
                dest_ty, value, val, i32,
                (I64, i64),
                (U64, u64),
                (U32, u32),
            };

            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },
        Value::I16(val) => {
            create_conversion_chain! {
                dest_ty, value, val, i16,
                (I64, i64),
                (I32, i32),
                (U64, u64),
                (U32, u32),
                (U16, u16),
            };

            return Err(AnalyzerError::UnsupportedValueByType(
                Box::new(value.clone()),
                Box::new(dest_ty),
            )
            .into());
        },

        _ => return Err(AnalyzerError::InternalValueNotNumerical(Box::new(original_ty)).into()),
    }

    // No modification has been done to the passed in value, all passed without issue.
    Ok(())
}

/// Resolves and modifies the numerical sizes of the value present in the statement passed in.
/// This is the main function that actually modifies the statements inner values.
fn resolve_numerical_size_in_statement(
    stmt: &mut Spanned<StatementVariant>,
    errors: &mut Vec<Spanned<anyhow::Error>>,
    target_type: Option<&Type>,
) -> anyhow::Result<()>
{
    // Number literals can only be in a limited  variants of statements
    // When creating a new variable
    match &mut stmt.inner {
        // Parse the arguments of a function call
        StatementVariant::FunctionCall(FunctionCall {
            identifier,
            arguments: call_args,
        }) => {
            if let StatementVariant::InternalCheckedReference {
                identifier: _,
                referenced_item,
            } = identifier.get_inner()
            {
                match &**referenced_item {
                    // Function pointers are not supported right now, just return an error for this or any other unsupported item.
                    ResolvedItemReference::Static(_)
                    | ResolvedItemReference::Type(_)
                    | ResolvedItemReference::Variable => {
                        errors.push(Spanned {
                            inner: AnalyzerError::ItemNotCallableAsFunction.into(),
                            span: *identifier.get_span(),
                        });
                    },

                    ResolvedItemReference::Function(function_signature) => {
                        let args = &function_signature.args.arguments;

                        for (arg_ident, value) in call_args.iter_mut() {
                            // Look the function's argument up and fetch its type
                            let argument_query = match arg_ident {
                                FunctionArgumentIdentifier::Identifier(arg_name) => {
                                    args.get(arg_name)
                                },
                                FunctionArgumentIdentifier::Order(idx) => {
                                    args.get_index(*idx).map(|(_, v)| v)
                                },
                            };

                            // Verify that the function call's arguments match up with the function's signature
                            if let Some((ty, _id)) = argument_query {
                                // Resolve its argument recursively
                                resolve_numerical_size_in_statement(value, errors, Some(ty))?;
                            }
                            else if function_signature.args.ellipsis_present {
                                // It is possible we have exhausted every named argument after these we should let the user pass in whatever they want since the ellipsis allows that.
                                continue;
                            }
                            else {
                                // Store error of the argument and continue parsing
                                errors.push(Spanned {
                                    inner: {
                                        if let FunctionArgumentIdentifier::Order(argument_idx) =
                                            arg_ident
                                        {
                                            AnalyzerError::FunctionArgumentCountInvalid(
                                                args.len(),
                                                *argument_idx + 1,
                                            )
                                        }
                                        else {
                                            AnalyzerError::UnknownFunctionNamedArgument
                                        }
                                    }
                                    .into(),
                                    span: value.span,
                                });
                            }
                        }
                    },

                    // Continue analyzing the function and skip this statement
                    ResolvedItemReference::Placeholder => return Ok(()),
                }
            }
            else {
                return Err(
                    AnalyzerError::InternalIdentUnresolved(stmt.get_inner().clone()).into(),
                );
            }
        },
        StatementVariant::ReturnValue { value } => {
            match &mut **value {
                Some(value) => {
                    resolve_numerical_size_in_statement(value, errors, target_type)?;
                },
                // I might want to do something on this path later.
                None => (),
            }
        },
        StatementVariant::NewVariable {
            variable_type,
            variable_value,
            ..
        } => {
            resolve_numerical_size_in_statement(variable_value, errors, Some(&**variable_type))?;
        },
        StatementVariant::Value(value) => {
            // Try converting to the destination type or to a default.
            let ty = target_type.cloned().unwrap_or(value.get_type());

            // If the given type is not a value we can return since we cannot convert it to any other type at this stage
            if !ty.is_number() {
                return Ok(());
            }

            // If an error occurs during the resizeing store it. (we should return it immediately)
            if let Err(err) = resize(ty.clone(), value) {
                errors.push(stmt.rewrap_value(err));
            }
        },
        StatementVariant::NegateValue(value) => {
            resolve_numerical_size_in_statement(value, errors, target_type)?;
        },
        StatementVariant::ArrayInitialization { values } => {
            for val in values {
                resolve_numerical_size_in_statement(val, errors, target_type)?;
            }
        },
        StatementVariant::MathematicalExpression { lhs, rhs, .. } => {
            resolve_numerical_size_in_statement(&mut *lhs, errors, target_type)?;
            resolve_numerical_size_in_statement(&mut *rhs, errors, target_type)?;
        },
        _ => (),
    }

    Ok(())
}

pub fn resolve_numerical_size_in_fn_body(
    body: &mut Vec<Spanned<StatementVariant>>,
    errors: &mut Vec<Spanned<anyhow::Error>>,
    this_fn_sig: &FunctionSignature,
) -> anyhow::Result<()>
{
    // We can simply iterate over all the statements since these arent need to be applied globally
    for stmt in body {
        // We should skip specific statements since they do not return any value or are insignificant (such as a statement with no side effect or function call.)
        match &mut stmt.inner {
            // These can only be parsed when the resolver function calls itself
            StatementVariant::MathematicalExpression { .. } => continue,
            StatementVariant::ReturnValue { .. } => {
                resolve_numerical_size_in_statement(stmt, errors, Some(&this_fn_sig.return_type))?
            },
            StatementVariant::If(stmt) => {
                resolve_numerical_size_in_fn_body(&mut stmt.true_branch.body, errors, this_fn_sig)?;

                if let Some(branch) = &mut stmt.false_branch {
                    resolve_numerical_size_in_fn_body(&mut branch.body, errors, this_fn_sig)?;
                }
            },
            StatementVariant::CodeBlock(body) => {
                resolve_numerical_size_in_fn_body(body, errors, this_fn_sig)?;
            },
            _ => resolve_numerical_size_in_statement(stmt, errors, None)?,
        }
    }

    Ok(())
}

/// This function resolves statements that have a return type by default. Such as values (0, 42, 5), variables' type, function calls, etc.
/// Statements like `return foo;` do not have a directly returned type (or value).
pub fn resolve_statement_type(
    stmt: &Spanned<StatementVariant>,
    variable_map: &VariableMap<Box<Type>>,
    errors: &mut Vec<Spanned<anyhow::Error>>,
) -> anyhow::Result<Box<Type>>
{
    let resolved_type = match stmt.get_inner() {
        StatementVariant::InternalCheckedReference {
            identifier,
            referenced_item,
        } => {
            match &**referenced_item {
                ResolvedItemReference::Variable => {
                    // Lookup variable
                    *variable_map
                        .get(identifier)
                        .cloned()
                        .ok_or(AnalyzerError::IdentifierNotFound)?
                },
                ResolvedItemReference::Type(custom_item) => {
                    match custom_item.clone() {
                        CustomItem::Struct(struct_definition) => {
                            Type::Struct {
                                name: struct_definition.name,
                                fields: struct_definition.fields,
                                attributes: Box::new(struct_definition.attributes),
                            }
                        },
                        CustomItem::Enum { name, ty, variants } => {
                            Type::Enum {
                                name,
                                ty: Box::new(ty),
                                variants,
                            }
                        },
                        CustomItem::Trait {
                            name,
                            functions,
                            access_path,
                        } => {
                            Type::Trait {
                                name,
                                access_path,
                                functions,
                            }
                        },
                    }
                },
                ResolvedItemReference::Function(function_signature) => {
                    function_signature.return_type.clone()
                },
                ResolvedItemReference::Static(ty) => ty.clone(),
                ResolvedItemReference::Placeholder => Type::Placeholder,
            }
        },
        StatementVariant::NewVariable { .. } => Type::Void,

        // This should not appear here since the previous analyzer step would overwrite this into a resolved reference
        StatementVariant::BasicReference { identifier: _ } => todo!(),

        StatementVariant::ArrayReference {
            variable_reference, ..
        } => *resolve_statement_type(variable_reference, variable_map, errors)?,

        StatementVariant::FieldAccess {
            variable_reference: _,
            field_name: _,
        } => {
            let field_query = fetch_struct_field(variable_map, stmt);

            match field_query {
                Ok(field_ty) => field_ty,
                Err(error) => {
                    errors.push(error);
                    Type::Placeholder
                },
            }
        },

        StatementVariant::Value(value) => value.get_type(),
        StatementVariant::TypeCast(_, target) => *target.clone(),
        StatementVariant::MathematicalExpression { lhs, .. } => {
            *resolve_statement_type(lhs, variable_map, errors)?
        },
        StatementVariant::NegateValue(stmt) => *resolve_statement_type(stmt, variable_map, errors)?,
        StatementVariant::FunctionCall(call) => {
            // Resolve function signature, by resolving its name and return type
            // To resolve the function we are gonna need the traits and everything parsed by this point so this is gonna be implemented later
            /*
                There are only a few types that might appear here:
                Struct,
                Identifier,
                TODO: Value (Only when std is implemented and hardcoded types are removed).
            */

            // Its safe to assume that whatever may be inside call.identifier its a function that can be directly called by the set of arguments given.
            // Obviously the correctness is enforced after fetching the function that is called with this set of arguments.
            // In this function only the function's return type is returned.

            if let StatementVariant::InternalCheckedReference {
                referenced_item, ..
            } = &**call.identifier
            {
                if let ResolvedItemReference::Function(fun) = &**referenced_item {
                    return Ok(Box::new(fun.return_type.clone()));
                }
                else {
                    // Store the error about the invalid function call
                    errors.push(
                        call.identifier
                            .rewrap_value(AnalyzerError::ItemNotCallableAsFunction.into()),
                    );

                    // Return a placeholder type so that the analyzer can continue
                    return Ok(Box::new(Type::Placeholder));
                }
            }
            // If this was not an ordinary function being called
            // it is most likely some sort of struct's implemented function / any type that has a function implemented for it.
            else {
                // Try fetching the field of the struct
                let field_query = fetch_function_call(variable_map, &call.identifier);

                let field_ty = match field_query {
                    Ok(sig) => sig.return_type,
                    Err(error) => {
                        errors.push(error);

                        Type::Placeholder
                    },
                };

                return Ok(Box::new(field_ty));
            }
        },
        StatementVariant::SetValue { .. } => Type::Void,
        StatementVariant::ModifyValueArithmetic { .. } => Type::Void,
        StatementVariant::ReturnValue { .. } => Type::Void,
        StatementVariant::Comparison { .. } => Type::Boolean,
        StatementVariant::LogicalOperation { lhs, .. } => {
            *resolve_statement_type(lhs, variable_map, errors)?
        },
        StatementVariant::If(stmt) => {
            // Resolve branch return values (check if they match and return that)
            let true_returned_type =
                verify_control_flow(&stmt.true_branch.body, variable_map, errors, None)?;

            if let Some(false_branch) = &stmt.false_branch {
                // We dont have to verify the returned type's validity here since its already checked in the function itself.
                let _false_returned_type = verify_control_flow(
                    &false_branch.body,
                    variable_map,
                    errors,
                    Some(true_returned_type.clone()),
                )?;
            }

            true_returned_type
        },
        StatementVariant::CodeBlock(body) => verify_control_flow(body, variable_map, errors, None)?,
        StatementVariant::Grouping { inner_expr } => {
            *resolve_statement_type(inner_expr, variable_map, errors)?
        },
        StatementVariant::Loop(_) => Type::Void,
        StatementVariant::ControlFlow(_) => Type::Void,
        StatementVariant::ArrayInitialization { values } => {
            let mut types = Vec::new();

            // Fetch all array values' return type
            for val in values {
                let ret_ty = resolve_statement_type(val, variable_map, errors)?;
                types.push(val.rewrap_value(ret_ty));
            }

            // Assume the first item has the correct type, assume it as the target type if there is one
            let target_type = types
                .first()
                .map(|target| target.get_inner().clone())
                .unwrap_or_else(|| Box::new(Type::Void));

            // If there is no first item, then we can use void as a temporary type.
            for ty in types {
                let current_ty = ty.get_inner().clone();

                if target_type != current_ty {
                    errors.push(
                        ty.rewrap_value(
                            AnalyzerError::HeterogeneousArrayItemType(
                                target_type.clone(),
                                current_ty,
                            )
                            .into(),
                        ),
                    );
                }
            }

            Type::Array {
                ty: target_type,
                len: values.len(),
            }
        },
        StatementVariant::GetPointerTo(spanned) => {
            Type::Pointer(Some(Box::new(*resolve_statement_type(
                spanned,
                variable_map,
                errors,
            )?)))
        },
        StatementVariant::DerefPointer(spanned) => {
            *resolve_statement_type(spanned, variable_map, errors)?
        },
        StatementVariant::While { .. } => Type::Void,
    };

    Ok(Box::new(resolved_type))
}
