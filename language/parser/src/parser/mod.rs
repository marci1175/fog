pub mod dbg;
pub mod function;
pub mod import;
pub mod numeric_value;
pub mod statement;
pub mod statement_variants;
pub mod ty;

use std::hint::cold_path;

use common::{
    anyhow::{self, Result},
    compiler::ProjectConfig,
    error::{Spanned, parser::ParserError, syntax::SyntaxError},
    items::OrdSet,
    parser::{
        CompilerInstruction, CompilerInstructionDiscriminants, Context, Stream, Streamable,
        child_iterator_until,
    },
    tokenizer::{Token, TokenDiscriminants},
};

use crate::parser::{
    function::parse_function,
    import::{parse_external_decl, parse_import_statement},
    ty::{parse_enum, parse_struct},
};

#[derive(Debug, Clone)]
pub struct Settings
{
    // Project settings
    pub config: ProjectConfig,
    pub enabled_features: OrdSet<String>,
}

impl Settings
{
    /*
        Implement namespaces.
        ```
        namespace backend {
            struct request {};
        }

        use backend::request;
        ```
    */

    /*
        Internal notes:
        imma change some of the syntax for example imma make it so that i can do `import "blabla.f", so that i can bring path into scope.`
    */

    /// Creates a [`Context`] instance by parsing the passed in tokens with the settings provided.
    pub fn parse(
        &self,
        tokens: &mut Stream<Spanned<Token>>,
        module_path: &[String],
    ) -> Result<Context>
    {
        // The first step should be parsing the top level items, such as structs, functions, enums.
        // We will store all the items present, and parse the inner contents of the function later.
        // By doing this, the compiler wont be single pass anymore and the sequence of function declarations wont be important.
        // Im gonna first parse the entire main file and then work out/parse all the other files which were linked.
        let mut ctx = Context::new(module_path.to_vec());

        // Collect the compiler instructions in a list and we can move the instructions to the next item we are parsing.
        let mut item_compiler_instruction: OrdSet<CompilerInstruction> = OrdSet::new();

        // Parse the actual tokens
        while let Some(tkn) = tokens.consume().cloned() {
            match tkn.get_inner() {
                Token::CompilerHintSymbol => {
                    parse_compiler_instruction(&mut item_compiler_instruction, tokens)?;
                },
                Token::ItemVisibility(vis) => {
                    // Type of the item
                    let item_tkn = tokens.try_consume_match(
                        ParserError::ItemTypeExpected,
                        &TokenDiscriminants::TypeDefinition,
                    )?;

                    // This should always follow this path due to the check above.
                    // The only reason the else statement is not `unreachable_unchecked` because im scared of breaking it in future modifications.
                    // Regardless it does not result in any meaningful speedup.
                    if let Token::TypeDefinition(item_type) = item_tkn.get_inner() {
                        // Match the type of the item
                        match item_type {
                            common::tokenizer::TypeToken::Enum => {
                                parse_enum(
                                    &mut ctx,
                                    vis,
                                    tokens,
                                    std::mem::take(&mut item_compiler_instruction),
                                )
                            },
                            common::tokenizer::TypeToken::Struct => {
                                let struct_def = parse_struct(
                                    &mut ctx,
                                    vis,
                                    tokens,
                                    std::mem::take(&mut item_compiler_instruction),
                                )?;

                                dbg!(&struct_def.fields);

                                ctx.items.insert(
                                    ctx.path.clone(),
                                    struct_def.name.clone(),
                                    common::parser::CustomItem::Struct(struct_def),
                                );
                            },
                            common::tokenizer::TypeToken::Function => {
                                let (def, sig) = parse_function(
                                    &ctx,
                                    vis,
                                    tokens,
                                    std::mem::take(&mut item_compiler_instruction),
                                    None,
                                )?;

                                dbg!(&sig.args.arguments);

                                ctx.functions.insert(
                                    ctx.path.clone(),
                                    sig.name.clone(),
                                    (def, sig),
                                );
                            },
                            // We can still return the original error since the item defining tokens are also stored as TypeDefinitions. (They are defined in the TypeToken enum)
                            _ => return Err(ParserError::ItemTypeExpected.into()),
                        }
                    }
                    else {
                        // We can hint the compiler that this path is unlikely to be taken.
                        cold_path();

                        // Panic if we still reach this path.
                        unreachable!(
                            "[INTERNAL ERROR] The token matched here is asserted to be a TypeDefinition."
                        )
                    }
                },
                Token::Import => {
                    let mut import_tokens = child_iterator_until(
                        tokens,
                        &TokenDiscriminants::SemiColon,
                        ParserError::SyntaxError(SyntaxError::MissingSemiColon),
                    )?;

                    // Parse import statement and append it to the list of imports stored
                    parse_import_statement(&mut import_tokens, module_path, &mut ctx.imports)?;

                    // Drop child buffer
                    drop(import_tokens);

                    tokens.try_consume_match(
                        ParserError::ExpressionSemicolonMissing,
                        &TokenDiscriminants::SemiColon,
                    )?;
                },
                Token::External => {
                    let mut external_decl_tokens = child_iterator_until(
                        tokens,
                        &TokenDiscriminants::SemiColon,
                        ParserError::SyntaxError(SyntaxError::MissingSemiColon),
                    )?;

                    // Parse ffi/external declerations.
                    parse_external_decl(
                        &ctx.path,
                        &mut external_decl_tokens,
                        &mut ctx.ffi_declerations,
                    )?;

                    drop(external_decl_tokens);

                    tokens.try_consume_match(
                        ParserError::ExpressionSemicolonMissing,
                        &TokenDiscriminants::SemiColon,
                    )?;
                },

                // If the token was not recognized, return an error.
                _ => return Err(ParserError::ItemRequiresExplicitVisibility.into()),
            }
        }

        Ok(ctx)
    }

    pub fn new(config: ProjectConfig, enabled_features: OrdSet<String>) -> Self
    {
        Self {
            enabled_features,
            config,
        }
    }
}

pub fn parse_compiler_instruction(
    instr_buf: &mut OrdSet<CompilerInstruction>,
    tokens: &mut Stream<Spanned<Token>>,
) -> anyhow::Result<()>
{
    if let Some(tkn) = tokens.consume() {
        match tkn.get_inner() {
            Token::CompilerInstruction(instr) => {
                // If this is a feature that means the next token should be a string referencing the feature name.
                if instr == &CompilerInstructionDiscriminants::Feature {
                    // Its safe to unwrap since we are already checking inside the try consume
                    let feature_name = tokens
                        .try_consume_match(
                            ParserError::InvalidFunctionFeature,
                            &TokenDiscriminants::Literal,
                        )?
                        .try_as_literal_ref()
                        .and_then(|val| val.try_as_string_ref())
                        .ok_or(ParserError::InvalidFunctionFeature)?;

                    instr_buf.insert(CompilerInstruction::Feature(feature_name.clone()));
                }
                // If its not a feature we can just store the instruction as is.
                else {
                    instr_buf.insert((*instr).into());
                }
            },
            _ => {
                return Err(ParserError::SyntaxError(
                    SyntaxError::CompilerInstructionRequiredAfterSymbol,
                )
                .into());
            },
        }
    }
    else {
        return Err(
            ParserError::SyntaxError(SyntaxError::CompilerInstructionRequiredAfterSymbol).into(),
        );
    }

    Ok(())
}
