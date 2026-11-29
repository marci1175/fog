use common::{
    anyhow,
    error::{Spanned, parser::ParserError},
    parser::{StatementVariant, Streamable},
    tokenizer::Token,
};

use crate::parser::{
    dbg::combine_span_info,
    statement_variants::conditionals::{parse_condition, parse_expr_body},
};

pub fn loop_for<S: Streamable<Spanned<Token>>>(
    _tkns: &mut S,
) -> anyhow::Result<Spanned<StatementVariant>>
{
    Ok(todo!())
}

pub fn loop_while<S: Streamable<Spanned<Token>> + std::fmt::Debug>(
    tkns: &mut S,
) -> anyhow::Result<Spanned<StatementVariant>>
{
    /*
        Syntax definition

        "while" "(" <expr (bool)> ")" "{" <body> "}"
    */

    // First we should parse the "while" keyword, this is already checked by the code above this function at the callsite
    let while_keyword_span = tkns.consume().ok_or(ParserError::EOF)?.span;
    // Parse the condition in which the body should be repeatedly called
    let condition = Box::new(parse_condition(tkns)?);
    // Parse the body of the while statement
    let body = parse_expr_body(tkns)?;

    let body_span = body.span.clone();

    Ok(Spanned {
        inner: StatementVariant::While { condition, body },
        span: combine_span_info(&[while_keyword_span, body_span], true),
    })
}
