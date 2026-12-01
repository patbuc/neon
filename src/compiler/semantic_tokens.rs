use crate::common::SourceLocation;
use crate::compiler::json_string;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenType {
    Function,
    Parameter,
    Variable,
    Struct,
    Enum,
    EnumMember,
    Namespace,
}

impl TokenType {
    fn name(self) -> &'static str {
        match self {
            TokenType::Function => "function",
            TokenType::Parameter => "parameter",
            TokenType::Variable => "variable",
            TokenType::Struct => "struct",
            TokenType::Enum => "enum",
            TokenType::EnumMember => "enumMember",
            TokenType::Namespace => "namespace",
        }
    }
}

/// A name in the source, with its 1-based line and column and its length in
/// characters.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SemanticToken {
    pub(crate) line: u32,
    pub(crate) column: u32,
    pub(crate) length: u32,
    pub(crate) token_type: TokenType,
    pub(crate) declaration: bool,
    pub(crate) readonly: bool,
    pub(crate) default_library: bool,
}

impl SemanticToken {
    /// A token for `name` at `location` with no modifiers set.
    pub(crate) fn new(name: &str, location: SourceLocation, token_type: TokenType) -> Self {
        SemanticToken {
            line: location.line,
            column: location.column,
            length: name.chars().count() as u32,
            token_type,
            declaration: false,
            readonly: false,
            default_library: false,
        }
    }
}

/// Renders tokens, in the order given, as one JSON array.
pub(crate) fn tokens_to_json(tokens: &[SemanticToken]) -> String {
    let items: Vec<String> = tokens
        .iter()
        .map(|token| {
            let modifiers: Vec<String> = [
                (token.declaration, "declaration"),
                (token.readonly, "readonly"),
                (token.default_library, "defaultLibrary"),
            ]
            .into_iter()
            .filter(|(set, _)| *set)
            .map(|(_, name)| json_string(name))
            .collect();
            format!(
                "{{\"line\":{},\"column\":{},\"length\":{},\"type\":{},\"modifiers\":[{}]}}",
                token.line,
                token.column,
                token.length,
                json_string(token.token_type.name()),
                modifiers.join(",")
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}
