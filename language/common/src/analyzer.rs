use crate::{
    anyhow,
    error::{SpanInfo, Spanned, analyzer::AnalyzerError},
    imports::{ExternalDeclerationType, ImportType},
    parser::{CustomItem, FunctionSignature, PathMap, StatementVariant},
    ty::Type,
};
use anyhow::{Error, Result};
use bimap::BiMap;
use indexmap::IndexMap;
use inkwell::{FloatPredicate, IntPredicate, attributes::Attribute};
use std::{collections::HashMap, hash::Hash};
use strum::{EnumDiscriminants, EnumTryAs};
use strum_macros::Display;

pub type TypeMap = PathMap<Vec<String>, String, CustomItem>;
pub type FnSigMap = PathMap<Vec<String>, String, FunctionSignature>;
pub type ExternalDeclMap = PathMap<Vec<String>, String, ExternalDeclerationType>;
pub type ImportMap = HashMap<String, ImportType>;
pub type VariableMap = HashMap<String, Box<Type>>;

/// An identifier map is only valid for a scope. It does not contain the global list of identifiers.
pub struct IdentifierMap<'a>
{
    pub items: &'a TypeMap,
    pub function_sigs: &'a FnSigMap,
    pub external_declerations: &'a ExternalDeclMap,
    pub imports: Option<&'a ImportMap>,
    pub variable_map: &'a mut VariableMap,
    pub path: &'a Vec<String>,
}

impl<'a> IdentifierMap<'a>
{
    pub fn lookup_ident(&self, identifier: &String) -> Result<ResolvedItemReference>
    {
        // Lookup identifier in the variable table
        if self.variable_map.contains_key(identifier) {
            Ok(self::ResolvedItemReference::Variable)
        }
        // Lookup item the locally available items.
        else if let Some(item) = self.items.get_item(self.path, identifier) {
            Ok(self::ResolvedItemReference::Type(item.clone()))
        }
        else if let Some(sig) = self.function_sigs.get_item(self.path, identifier) {
            Ok(ResolvedItemReference::Function(sig.clone()))
        }
        // Search ident in external declerations
        else if let Some(external_decl) =
            self.external_declerations.get_item(self.path, identifier)
        {
            match external_decl {
                ExternalDeclerationType::Static(static_var_ty) => {
                    Ok(ResolvedItemReference::Static(*static_var_ty.clone()))
                },
                ExternalDeclerationType::Function(sig) => {
                    Ok(ResolvedItemReference::Function(*sig.clone()))
                },
            }
        }
        // Lookup from inside the imported items too
        else if let Some(import) = lookup_import(self.imports, identifier) {
            match import {
                ImportType::File(_) => {
                    return Err(AnalyzerError::ItemNotCallableAsFunction.into());
                },
                ImportType::Dependency(imported_path) => {
                    let scope = imported_path[..imported_path.len() - 1].to_vec();

                    if let Some(imported_type) = self
                        .items
                        .get_item(&scope, &imported_path[imported_path.len() - 1])
                    {
                        Ok(self::ResolvedItemReference::Type(imported_type.clone()))
                    }
                    else if let Some(imported_fn) = self
                        .function_sigs
                        .get_item(&scope, &imported_path[imported_path.len() - 1])
                    {
                        Ok(self::ResolvedItemReference::Function(imported_fn.clone()))
                    }
                    else {
                        return Err(
                            if !(self.function_sigs.contains_scope(&scope)
                                || self.items.contains_scope(&scope))
                            {
                                AnalyzerError::PathModuleNotFound.into()
                            }
                            else {
                                AnalyzerError::IdentifierNotFound.into()
                            },
                        );
                    }
                },
            }
        }
        // If we could not find anything for the given identifier, we can return an error
        else {
            return Err(AnalyzerError::IdentifierNotFound.into());
        }
    }
}

#[inline(always)]
pub fn lookup_import<'a>(imports: Option<&'a ImportMap>, ident: &'a str) -> Option<&'a ImportType>
{
    imports.and_then(|imports| imports.get(ident))
}

/// Items which have already been resolved and can be trusted that a valid instance of the referenced item exsists.
#[derive(Debug, Clone, Display, Eq, strum_macros::EnumTryAs, PartialEq, Hash)]
pub enum ResolvedItemReference
{
    /// Most basic form of a variable, this is a verified variable that exists in the current code context.
    Variable,

    /// This is used to replace ordinary idents when they're referenced as types in the code.
    Type(CustomItem),

    /// This is used when an identifier is resolved to be the name of a function.
    Function(FunctionSignature),

    /// This is used when a variable is resolved as a static variable.
    Static(Type),

    /// This item is only a placeholder and its only purpose is that the analyzer can continue after encountering an error and using this to fill in the missing value.
    Placeholder,
}

pub fn fetch_struct_field(
    variable_map: &VariableMap,
    reference: &Spanned<StatementVariant>,
) -> Result<Type, Spanned<Error>>
{
    match reference.get_inner() {
        StatementVariant::FieldAccess {
            variable_reference,
            field_name,
        } => {
            let field = fetch_struct_field(variable_map, variable_reference)?;

            // Check if the returned type has the field specified (`field_name`)
            let member = field
                .has_member(&*field_name)
                .ok_or(variable_reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()))?;

            // Return the fetched member
            return match member {
                crate::ty::MemberType::Field(f) => Ok(f.clone()),
                crate::ty::MemberType::Function(function_signature) => {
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
                    return Err(reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()));
                },
            });
        },
        StatementVariant::Grouping { inner_expr } => {
            return fetch_struct_field(variable_map, inner_expr);
        },

        // Unsupported expression in the field access
        _ => {
            return Err(reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()));
        },
    }
}

pub fn fetch_function_call(
    variable_map: &VariableMap,
    reference: &Spanned<StatementVariant>,
) -> Result<FunctionSignature, Spanned<Error>>
{
    match reference.get_inner() {
        StatementVariant::FieldAccess {
            variable_reference,
            field_name,
        } => {
            let field = fetch_struct_field(variable_map, variable_reference)?;

            // Check if the returned type has the field specified (`field_name`)
            let member = field
                .has_member(&*field_name)
                .ok_or(variable_reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()))?;

            // Return the fetched member
            return match member {
                crate::ty::MemberType::Field(_) => Err(reference.rewrap_value(AnalyzerError::ItemNotCallableAsFunction.into())),
                crate::ty::MemberType::Function(function_signature) => {
                    Ok(function_signature.clone())
                },
            };
        },
        StatementVariant::InternalCheckedReference {
            identifier: _,
            referenced_item,
        } => {
            return Ok(match &**referenced_item {
                ResolvedItemReference::Function(function_signature) => {
                    function_signature.clone()
                },

                _ => {
                    // Return a placeholde so that the compilation can continue
                    return Err(reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()));
                },
            });
        },
        StatementVariant::Grouping { inner_expr } => {
            return fetch_function_call(variable_map, inner_expr);
        },

        // Unsupported expression in the field access
        _ => {
            return Err(reference.rewrap_value(AnalyzerError::ItemFieldNotFound.into()));
        },
    }
}