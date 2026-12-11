use crate::{
    anyhow,
    error::{SpanInfo, Spanned, analyzer::AnalyzerError},
    imports::{ExternalDeclerationType, ImportType},
    parser::{CustomItem, FunctionSignature, PathMap, StatementVariant},
    ty::Type,
};
use anyhow::Result;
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
    pub fn lookup_ident(
        &self,
        errors: &mut Vec<Spanned<anyhow::Error>>,
        ident_span: SpanInfo,
        identifier: &String,
    ) -> ResolvedItemReference
    {
        // Lookup identifier in the variable table
        if self.variable_map.contains_key(identifier) {
            self::ResolvedItemReference::Variable
        }
        // Lookup item the locally available items.
        else if let Some(item) = self.items.get_item(self.path, identifier) {
            self::ResolvedItemReference::Type(item.clone())
        }
        else if let Some(sig) = self.function_sigs.get_item(self.path, identifier) {
            ResolvedItemReference::Function(sig.clone())
        }
        // Search ident in external declerations
        else if let Some(external_decl) =
            self.external_declerations.get_item(self.path, identifier)
        {
            match external_decl {
                ExternalDeclerationType::Static(static_var_ty) => {
                    ResolvedItemReference::Static(*static_var_ty.clone())
                },
                ExternalDeclerationType::Function(sig) => {
                    ResolvedItemReference::Function(*sig.clone())
                },
            }
        }
        // Lookup from inside the imported items too
        else if let Some(import) = lookup_import(self.imports, identifier) {
            match import {
                ImportType::File(_) => {
                    errors.push(Spanned::new(
                        AnalyzerError::ItemNotCallableAsFunction.into(),
                        ident_span,
                    ));

                    ResolvedItemReference::Placeholder
                },
                ImportType::Dependency(imported_path) => {
                    let scope = imported_path[..imported_path.len() - 1].to_vec();

                    if let Some(imported_type) = self
                        .items
                        .get_item(&scope, &imported_path[imported_path.len() - 1])
                    {
                        self::ResolvedItemReference::Type(imported_type.clone())
                    }
                    else if let Some(imported_fn) = self
                        .function_sigs
                        .get_item(&scope, &imported_path[imported_path.len() - 1])
                    {
                        self::ResolvedItemReference::Function(imported_fn.clone())
                    }
                    else {
                        errors.push(Spanned::new(
                            {
                                if !(self.function_sigs.contains_scope(&scope)
                                    || self.items.contains_scope(&scope))
                                {
                                    AnalyzerError::PathModuleNotFound.into()
                                }
                                else {
                                    AnalyzerError::IdentifierNotFound.into()
                                }
                            },
                            ident_span,
                        ));

                        ResolvedItemReference::Placeholder
                    }
                },
            }
        }
        // If we could not find anything for the given identifier, we can return an error
        else {
            errors.push(Spanned::new(
                AnalyzerError::IdentifierNotFound.into(),
                ident_span,
            ));

            // Insert a placeholder so that we can continue parsing
            ResolvedItemReference::Placeholder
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
