use crate::common::errors::CompilationErrorKind;
use crate::compiler::token::TokenType;
use crate::compiler::{Comment, CommentKind, Scanner, Token, Trivia};

#[derive(Clone, Copy)]
struct InvalidDigit {
    matches: fn(char) -> bool,
    message: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct Position {
    line: u32,
    column: u32,
    offset: usize,
}

/// One open `${...}` interpolation. `brace_depth` counts unclosed `{`/`#{`
/// opened since the `${`, so a nested brace expression's `}` doesn't end it.
#[derive(Debug)]
pub(in crate::compiler) struct Interpolation {
    brace_depth: usize,
    dollar: Position,
    quote: Position,
}

pub(in crate::compiler) const KEYWORDS: &[(&str, TokenType)] = &[
    ("break", TokenType::Break),
    ("catch", TokenType::Catch),
    ("continue", TokenType::Continue),
    ("else", TokenType::Else),
    ("enum", TokenType::Enum),
    ("false", TokenType::False),
    ("fn", TokenType::Fn),
    ("for", TokenType::For),
    ("if", TokenType::If),
    ("impl", TokenType::Impl),
    ("in", TokenType::In),
    ("match", TokenType::Match),
    ("nil", TokenType::Nil),
    ("pub", TokenType::Pub),
    ("return", TokenType::Return),
    ("struct", TokenType::Struct),
    ("test", TokenType::Test),
    ("throw", TokenType::Throw),
    ("true", TokenType::True),
    ("try", TokenType::Try),
    ("use", TokenType::Use),
    ("val", TokenType::Val),
    ("var", TokenType::Var),
    ("while", TokenType::While),
    ("yield", TokenType::Yield),
];

/// True when `name` would scan as a single identifier token.
pub(in crate::compiler) fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(Scanner::is_alpha)
        && chars.all(|c| Scanner::is_alpha(c) || Scanner::is_digit(c))
        && Scanner::make_identifier_type(name) == TokenType::Identifier
}

/// `chars` starts right after the `\`; the returned consumed count excludes it.
fn decode_escape(chars: &[char]) -> Option<(char, usize)> {
    match *chars.first()? {
        'n' => Some(('\n', 1)),
        't' => Some(('\t', 1)),
        'r' => Some(('\r', 1)),
        '\\' => Some(('\\', 1)),
        '"' => Some(('"', 1)),
        '$' => Some(('$', 1)),
        'u' => {
            if chars.get(1) != Some(&'{') {
                return None;
            }
            let mut end = 2;
            while end < 8 && chars.get(end).is_some_and(char::is_ascii_hexdigit) {
                end += 1;
            }
            if chars.get(end) != Some(&'}') {
                return None;
            }
            let hex: String = chars[2..end].iter().collect();
            if hex.is_empty() {
                return None;
            }
            let code_point = u32::from_str_radix(&hex, 16).ok()?;
            let decoded = char::from_u32(code_point)?;
            Some((decoded, end + 1))
        }
        _ => None,
    }
}

impl Scanner {
    pub(in crate::compiler) fn new(source: &str) -> Scanner {
        Scanner {
            source: source.chars().collect(),
            start: 0,
            current: 0,
            line: 1,
            column: 1,
            start_line: 1,
            start_column: 1,
            previous_token_type: TokenType::NewLine,
            interpolations: Vec::new(),
            trivia: Trivia::default(),
        }
    }

    /// The source between `start` and `end` with every `//` comment removed.
    pub(in crate::compiler) fn text_without_comments(&self, start: usize, end: usize) -> String {
        let mut text = String::new();
        let mut at = start;
        for comment in &self.trivia.comments {
            let comment_end = comment.offset + comment.text.chars().count();
            if comment.offset >= at && comment_end <= end {
                text.extend(&self.source[at..comment.offset]);
                at = comment_end;
            }
        }
        text.extend(&self.source[at..end]);
        text
    }

    pub(in crate::compiler) fn interpolation_depth(&self) -> usize {
        self.interpolations.len()
    }

    pub(in crate::compiler) fn trivia(&self) -> &Trivia {
        &self.trivia
    }

    /// Records the `//` comment just scanned (`self.start..self.current`).
    /// Trailing means code precedes it on the same line, which is exactly
    /// when no `NewLine` token has been emitted for this line yet.
    fn record_comment(&mut self) {
        let mut text: String = self.source[self.start..self.current].iter().collect();
        if text.ends_with('\r') {
            text.pop();
        }
        let kind = if self.previous_token_type == TokenType::NewLine {
            CommentKind::OwnLine
        } else {
            CommentKind::Trailing
        };
        self.trivia.comments.push(Comment {
            offset: self.start,
            line: self.start_line,
            column: self.start_column,
            text,
            kind,
        });
    }

    //noinspection DuplicatedCode
    pub(in crate::compiler) fn scan_token(&mut self) -> Token {
        let mut c;
        let mut line_has_comment = false;
        loop {
            self.skip_whitespace();
            self.start = self.current;
            self.start_line = self.line;
            self.start_column = self.column;

            if self.is_at_end() {
                if !self.interpolations.is_empty() {
                    return self.make_interpolation_eof_error();
                }
                return self.make_eof_token();
            }
            c = self.advance();
            if c == '/' && self.matches('/') {
                // A comment runs to (not including) the newline.
                while self.peek() != '\n' && !self.is_at_end() {
                    self.advance();
                }
                self.record_comment();
                line_has_comment = true;
                continue;
            }
            if !(self.previous_token_type == TokenType::NewLine && c == '\n') {
                break;
            }

            // A NewLine token was already emitted and this is another
            // newline right after it: a blank, whitespace-only, or
            // comment-only line. Count it without emitting a second token.
            if !line_has_comment {
                self.trivia.blank_lines.push(self.line);
            }
            line_has_comment = false;
            self.line += 1;
            self.column = 1;
        }

        if Scanner::is_alpha(c) {
            return self.make_identifier();
        }
        if Scanner::is_digit(c) {
            return self.make_number();
        }

        match c {
            '(' => self.make_token(TokenType::LeftParen),
            ')' => self.make_token(TokenType::RightParen),
            '{' => {
                if let Some(frame) = self.interpolations.last_mut() {
                    frame.brace_depth += 1;
                }
                self.make_token(TokenType::LeftBrace)
            }
            '}' => self.make_right_brace_or_string_continuation(),
            '[' => self.make_token(TokenType::LeftBracket),
            ']' => self.make_token(TokenType::RightBracket),
            ',' => self.make_token(TokenType::Comma),
            '.' => {
                if self.matches('.') {
                    if self.matches('=') {
                        self.make_token(TokenType::DotDotEqual)
                    } else {
                        self.make_token(TokenType::DotDot)
                    }
                } else {
                    self.make_token(TokenType::Dot)
                }
            }
            '-' => {
                if self.matches('>') {
                    self.make_token(TokenType::Arrow)
                } else if self.matches('=') {
                    self.make_token(TokenType::MinusEqual)
                } else {
                    self.make_token(TokenType::Minus)
                }
            }
            '+' => {
                if self.matches('=') {
                    self.make_token(TokenType::PlusEqual)
                } else {
                    self.make_token(TokenType::Plus)
                }
            }
            '%' => {
                if self.matches('=') {
                    self.make_token(TokenType::PercentEqual)
                } else {
                    self.make_token(TokenType::Percent)
                }
            }
            ';' => self.make_token(TokenType::Semicolon),
            ':' => self.make_token(TokenType::Colon),
            '?' => {
                if self.matches('?') {
                    self.make_token(TokenType::QuestionQuestion)
                } else if self.matches('.') {
                    self.make_token(TokenType::QuestionDot)
                } else {
                    self.make_token(TokenType::Question)
                }
            }
            '*' => {
                if self.matches('*') {
                    if self.matches('=') {
                        self.make_token(TokenType::StarStarEqual)
                    } else {
                        self.make_token(TokenType::StarStar)
                    }
                } else if self.matches('=') {
                    self.make_token(TokenType::StarEqual)
                } else {
                    self.make_token(TokenType::Star)
                }
            }
            '!' => {
                if self.matches('=') {
                    self.make_token(TokenType::BangEqual)
                } else {
                    self.make_token(TokenType::Bang)
                }
            }
            '=' => {
                if self.matches('=') {
                    self.make_token(TokenType::EqualEqual)
                } else if self.matches('>') {
                    self.make_error_token(
                        CompilationErrorKind::ForeignSyntax,
                        "Neon has no '=>'. Write 'fn(x) { ... }' or a trailing block.",
                    )
                } else {
                    self.make_token(TokenType::Equal)
                }
            }
            '<' => {
                if self.matches('<') {
                    self.make_token(TokenType::LessLess)
                } else if self.matches('=') {
                    self.make_token(TokenType::LessEqual)
                } else {
                    self.make_token(TokenType::Less)
                }
            }
            '>' => {
                if self.matches('>') {
                    self.make_token(TokenType::GreaterGreater)
                } else if self.matches('=') {
                    self.make_token(TokenType::GreaterEqual)
                } else {
                    self.make_token(TokenType::Greater)
                }
            }
            '&' => {
                if self.matches('&') {
                    self.make_token(TokenType::AndAnd)
                } else {
                    self.make_token(TokenType::Ampersand)
                }
            }
            '|' => {
                if self.matches('|') {
                    self.make_token(TokenType::OrOr)
                } else {
                    self.make_token(TokenType::Pipe)
                }
            }
            '^' => self.make_token(TokenType::Caret),
            '~' => self.make_token(TokenType::Tilde),
            '/' => {
                if self.matches('=') {
                    self.make_token(TokenType::SlashEqual)
                } else {
                    self.make_token(TokenType::Slash)
                }
            }
            '\n' => {
                let suppress = self.next_line_starts_with_dot_access();
                self.line += 1;
                self.column = 1;
                if suppress {
                    self.scan_token()
                } else {
                    self.make_token(TokenType::NewLine)
                }
            }
            '"' => self.make_string(),
            '#' => {
                if self.matches('{') {
                    if let Some(frame) = self.interpolations.last_mut() {
                        frame.brace_depth += 1;
                    }
                    self.make_token(TokenType::HashLeftBrace)
                } else {
                    self.make_error_token(
                        CompilationErrorKind::UnexpectedCharacter,
                        "Unexpected character",
                    )
                }
            }
            _ => self.make_error_token(
                CompilationErrorKind::UnexpectedCharacter,
                "Unexpected character",
            ),
        }
    }

    fn make_string(&mut self) -> Token {
        let quote = Position {
            line: self.start_line,
            column: self.start_column,
            offset: self.start,
        };
        self.scan_string_segment(true, quote)
    }

    #[allow(clippy::expect_used)]
    fn make_right_brace_or_string_continuation(&mut self) -> Token {
        match self.interpolations.last_mut() {
            Some(frame) if frame.brace_depth > 0 => {
                frame.brace_depth -= 1;
                self.make_token(TokenType::RightBrace)
            }
            Some(_) => {
                let frame = self
                    .interpolations
                    .pop()
                    .expect("just matched Some on the same stack");
                self.scan_string_segment(false, frame.quote)
            }
            None => self.make_token(TokenType::RightBrace),
        }
    }

    /// `quote` is the position of the segment's enclosing `"`.
    fn scan_string_segment(&mut self, is_fresh: bool, quote: Position) -> Token {
        let mut decoded = String::new();
        let mut invalid_escape: Option<(u32, u32, usize)> = None;

        loop {
            if self.is_at_end() {
                if !self.interpolations.is_empty() {
                    return self.make_interpolation_eof_error();
                }
                return self.make_error_token_at(
                    CompilationErrorKind::UnterminatedString,
                    "Unterminated string",
                    quote.line,
                    quote.column,
                    quote.offset,
                );
            }
            if self.peek() == '"' {
                let raw: String = self.source[self.start + 1..self.current].iter().collect();
                self.advance();
                if let Some(error) = self.invalid_escape_error(invalid_escape) {
                    return error;
                }
                let token_type = if is_fresh {
                    TokenType::String
                } else {
                    TokenType::StringEnd
                };
                return self.make_token_with_text_and_raw(token_type, decoded, raw);
            }
            if self.peek() == '\\' {
                let backslash_line = self.line;
                let backslash_column = self.column;
                let backslash_offset = self.current;
                self.advance();
                match decode_escape(&self.source[self.current..]) {
                    Some((decoded_char, consumed)) => {
                        decoded.push(decoded_char);
                        for _ in 0..consumed {
                            self.advance();
                        }
                    }
                    None => {
                        invalid_escape.get_or_insert((
                            backslash_line,
                            backslash_column,
                            backslash_offset,
                        ));
                    }
                }
                continue;
            }
            if self.peek() == '$' && self.peek_next() == '{' {
                let raw: String = self.source[self.start + 1..self.current].iter().collect();
                let dollar = Position {
                    line: self.line,
                    column: self.column,
                    offset: self.current,
                };
                self.advance(); // '$'
                self.advance(); // '{'
                self.interpolations.push(Interpolation {
                    brace_depth: 0,
                    dollar,
                    quote,
                });
                if let Some(error) = self.invalid_escape_error(invalid_escape) {
                    return error;
                }
                let token_type = if is_fresh {
                    TokenType::StringStart
                } else {
                    TokenType::StringMiddle
                };
                return self.make_token_with_text_and_raw(token_type, decoded, raw);
            }
            let c = self.advance();
            decoded.push(c);
            if c == '\n' {
                self.line += 1;
                self.column = 1;
            }
        }
    }

    fn invalid_escape_error(&mut self, invalid_escape: Option<(u32, u32, usize)>) -> Option<Token> {
        let (line, column, offset) = invalid_escape?;
        Some(self.make_error_token_at(
            CompilationErrorKind::InvalidEscapeSequence,
            "Invalid escape sequence",
            line,
            column,
            offset,
        ))
    }

    /// Reports the innermost open interpolation as unclosed at EOF and
    /// clears the stack, so scanning resumes in ordinary token mode.
    #[allow(clippy::expect_used)]
    fn make_interpolation_eof_error(&mut self) -> Token {
        let frame = self.interpolations.last().expect("stack checked non-empty");
        let dollar = frame.dollar;
        self.interpolations.clear();
        self.make_error_token_at(
            CompilationErrorKind::ExpectedToken,
            "Expect '}' after interpolated expression.",
            dollar.line,
            dollar.column,
            dollar.offset,
        )
    }

    fn make_identifier(&mut self) -> Token {
        loop {
            if !Scanner::is_alpha(self.peek()) && !Scanner::is_digit(self.peek()) {
                break;
            }
            self.advance();
        }
        let lexeme: String = self.source[self.start..self.current].iter().collect();
        let token_type = Scanner::make_identifier_type(&lexeme);
        self.make_token_with_text(token_type, lexeme)
    }

    fn make_number(&mut self) -> Token {
        // Check if this starts with '0' followed by a base prefix
        // At this point, self.start points to the '0' and self.current is start+1
        if self.source[self.start] == '0' && !self.is_at_end() {
            let prefix = self.peek();
            match prefix {
                'x' | 'X' => return self.make_hex_number(),
                'b' | 'B' => return self.make_binary_number(),
                'o' | 'O' => return self.make_octal_number(),
                _ => {} // Continue with decimal parsing
            }
        }

        self.make_decimal_number()
    }

    fn make_hex_number(&mut self) -> Token {
        self.make_radix_number("Hexadecimal", Scanner::is_hex_digit, None)
    }

    fn make_binary_number(&mut self) -> Token {
        self.make_radix_number(
            "Binary",
            Scanner::is_binary_digit,
            Some(InvalidDigit {
                matches: |c| ('2'..='9').contains(&c),
                message: "Invalid digit in binary literal (only 0 and 1 allowed)",
            }),
        )
    }

    fn make_octal_number(&mut self) -> Token {
        self.make_radix_number(
            "Octal",
            Scanner::is_octal_digit,
            Some(InvalidDigit {
                matches: |c| c == '8' || c == '9',
                message: "Invalid digit in octal literal (only 0-7 allowed)",
            }),
        )
    }

    /// Scans a `0x`/`0b`/`0o` literal body after the base prefix letter.
    /// `invalid_digit` names digits that are never valid in this base (e.g.
    /// '8'/'9' for octal, '2'-'9' for binary), reported with a more specific
    /// message than the generic "requires at least one digit".
    fn make_radix_number(
        &mut self,
        label: &str,
        is_valid_digit: fn(char) -> bool,
        invalid_digit: Option<InvalidDigit>,
    ) -> Token {
        self.advance(); // consume base prefix letter

        let c = self.peek();
        if let Some(invalid_digit) = invalid_digit
            && (invalid_digit.matches)(c)
        {
            return self.make_error_token(
                CompilationErrorKind::InvalidNumberLiteral,
                invalid_digit.message,
            );
        }
        if !is_valid_digit(c) {
            return self.make_error_token(
                CompilationErrorKind::InvalidNumberLiteral,
                &format!("{} literal requires at least one digit", label),
            );
        }

        let mut has_digit = false;
        loop {
            let c = self.peek();
            if is_valid_digit(c) {
                has_digit = true;
                self.advance();
            } else if c == '_' {
                if !is_valid_digit(self.peek_next()) {
                    return self.make_error_token(
                        CompilationErrorKind::InvalidNumberLiteral,
                        &format!(
                            "Invalid underscore placement in {} literal",
                            label.to_lowercase()
                        ),
                    );
                }
                self.advance();
            } else if let Some(invalid_digit) = invalid_digit {
                if (invalid_digit.matches)(c) {
                    return self.make_error_token(
                        CompilationErrorKind::InvalidNumberLiteral,
                        invalid_digit.message,
                    );
                }
                break;
            } else {
                break;
            }
        }

        if !has_digit {
            return self.make_error_token(
                CompilationErrorKind::InvalidNumberLiteral,
                &format!("{} literal requires at least one digit", label),
            );
        }

        self.make_token(TokenType::Number)
    }

    fn consume_digit_run(&mut self) -> Option<Token> {
        loop {
            let c = self.peek();
            if Scanner::is_digit(c) {
                self.advance();
            } else if c == '_' {
                if !Scanner::is_digit(self.peek_next()) {
                    return Some(self.make_error_token(
                        CompilationErrorKind::InvalidNumberLiteral,
                        "Invalid underscore placement in number literal",
                    ));
                }
                self.advance();
            } else {
                break;
            }
        }
        None
    }

    fn make_decimal_number(&mut self) -> Token {
        if let Some(error) = self.consume_digit_run() {
            return error;
        }

        // Handle decimal point
        if self.peek() == '.' && Scanner::is_digit(self.peek_next()) {
            self.advance(); // consume '.'
            if let Some(error) = self.consume_digit_run() {
                return error;
            }
        }

        // Handle exponent
        if matches!(self.peek(), 'e' | 'E') {
            self.advance();
            if matches!(self.peek(), '+' | '-') {
                self.advance();
            }
            if !Scanner::is_digit(self.peek()) {
                return self.make_error_token(
                    CompilationErrorKind::InvalidNumberLiteral,
                    "Missing digits in number exponent",
                );
            }
            if let Some(error) = self.consume_digit_run() {
                return error;
            }
        }

        self.make_token(TokenType::Number)
    }

    fn is_alpha(c: char) -> bool {
        c.is_ascii_lowercase() || c.is_ascii_uppercase() || c == '_'
    }

    fn is_digit(c: char) -> bool {
        c.is_ascii_digit()
    }

    fn is_hex_digit(c: char) -> bool {
        c.is_ascii_hexdigit()
    }

    fn is_binary_digit(c: char) -> bool {
        c == '0' || c == '1'
    }

    fn is_octal_digit(c: char) -> bool {
        ('0'..='7').contains(&c)
    }

    fn peek(&self) -> char {
        if self.is_at_end() {
            return '\0';
        }
        self.source[self.current]
    }

    fn peek_next(&self) -> char {
        if self.current + 1 >= self.source.len() {
            return '\0';
        }
        self.source[self.current + 1]
    }

    /// True when the next character repeats `operator` (the token just
    /// scanned) and only blanks, a `;`, a `//` comment, a `}` or the end of
    /// the source follow on that line.
    pub(in crate::compiler) fn doubled_operator_ends_statement(&self, operator: char) -> bool {
        if self.peek() != operator {
            return false;
        }
        let rest: String = self.source[self.current + 1..]
            .iter()
            .take_while(|c| **c != '\n')
            .collect();
        let rest = rest.trim();
        rest.is_empty() || rest.starts_with(';') || rest.starts_with("//") || rest.starts_with('}')
    }

    /// True when, skipping spaces and tabs, a non-keyword word starts.
    pub(in crate::compiler) fn identifier_follows_on_line(&self) -> bool {
        let word: String = self.source[self.current..]
            .iter()
            .skip_while(|c| matches!(**c, ' ' | '\t'))
            .take_while(|c| c.is_alphanumeric() || **c == '_')
            .collect();
        word.chars().next().is_some_and(|c| !c.is_ascii_digit())
            && !KEYWORDS.iter().any(|(keyword, _)| *keyword == word)
    }

    /// True when a `;` appears, outside strings and comments, before the `)`
    /// closing the `(` just scanned and before the end of the line.
    pub(in crate::compiler) fn paren_group_has_semicolon(&self) -> bool {
        let mut depth = 1;
        let mut in_string = false;
        let mut chars = self.source[self.current..].iter().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\n' => return false,
                '\\' if in_string => {
                    chars.next();
                }
                '"' => in_string = !in_string,
                _ if in_string => {}
                '/' if chars.peek() == Some(&&'/') => return false,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return false;
                    }
                }
                ';' => return true,
                _ => {}
            }
        }
        false
    }

    /// True when, skipping spaces and tabs, the next character is `(` -
    /// used right after scanning `fn` to tell a statement-position lambda
    /// (`fn(x) { .. }(5)`) apart from a named function declaration.
    pub(in crate::compiler) fn next_is_left_paren(&self) -> bool {
        let mut i = self.current;
        while matches!(self.source.get(i), Some(' ') | Some('\t')) {
            i += 1;
        }
        self.source.get(i) == Some(&'(')
    }

    /// True when, starting at `offset`, the upcoming tokens are a trailing
    /// block's parameter header: one or more identifiers or parenthesized
    /// name lists separated by commas, followed by `->`. Used right after a
    /// trailing block's `{` to tell a parameter header apart from a body
    /// that happens to start with an identifier expression.
    pub(in crate::compiler) fn looks_like_block_lambda_params(&self, offset: usize) -> bool {
        let mut i = offset;
        loop {
            while matches!(self.source.get(i), Some(' ') | Some('\t')) {
                i += 1;
            }
            if self.source.get(i) == Some(&'(') {
                let mut depth = 0;
                loop {
                    match self.source.get(i) {
                        Some('(') => depth += 1,
                        Some(')') => depth -= 1,
                        Some(&c)
                            if Scanner::is_alpha(c)
                                || Scanner::is_digit(c)
                                || matches!(c, ',' | ' ' | '\t') => {}
                        _ => return false,
                    }
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
            } else {
                if !matches!(self.source.get(i), Some(&c) if Scanner::is_alpha(c)) {
                    return false;
                }
                while matches!(self.source.get(i), Some(&c) if Scanner::is_alpha(c) || Scanner::is_digit(c))
                {
                    i += 1;
                }
            }
            while matches!(self.source.get(i), Some(' ') | Some('\t')) {
                i += 1;
            }
            match self.source.get(i) {
                Some(',') => {
                    i += 1;
                    continue;
                }
                Some('-') if self.source.get(i + 1) == Some(&'>') => return true,
                _ => return false,
            }
        }
    }

    fn next_line_starts_with_dot_access(&self) -> bool {
        let mut i = self.current;
        while matches!(self.source.get(i), Some(' ') | Some('\t')) {
            i += 1;
        }
        match self.source.get(i) {
            Some('.') => self.source.get(i + 1) != Some(&'.'),
            Some('?') => self.source.get(i + 1) == Some(&'.'),
            _ => false,
        }
    }

    fn skip_whitespace(&mut self) {
        loop {
            let c = self.peek();
            match c {
                ' ' | '\r' | '\t' => {
                    self.advance();
                }
                _ => {
                    break;
                }
            }
        }
    }

    fn advance(&mut self) -> char {
        self.current += 1;
        self.column += 1;
        self.source[self.current - 1]
    }

    fn matches(&mut self, chr: char) -> bool {
        if self.is_at_end() {
            return false;
        }
        if self.source[self.current] != chr {
            return false;
        }
        self.advance();
        true
    }

    fn is_at_end(&self) -> bool {
        self.current >= self.source.len()
    }

    fn make_identifier_type(lexeme: &str) -> TokenType {
        KEYWORDS
            .iter()
            .find(|(keyword, _)| *keyword == lexeme)
            .map(|(_, token_type)| token_type.clone())
            .unwrap_or(TokenType::Identifier)
    }

    fn make_error_token(&mut self, kind: CompilationErrorKind, message: &str) -> Token {
        self.make_error_token_at(
            kind,
            message,
            self.start_line,
            self.start_column,
            self.start,
        )
    }

    fn make_token(&mut self, token_type: TokenType) -> Token {
        let token_str = String::from_iter(&self.source[self.start..self.current]);
        self.make_token_with_text(token_type, token_str)
    }

    fn make_token_with_text(&mut self, token_type: TokenType, text: String) -> Token {
        self.make_token_with_text_and_raw(token_type, text, String::new())
    }

    fn make_token_with_text_and_raw(
        &mut self,
        token_type: TokenType,
        text: String,
        raw: String,
    ) -> Token {
        self.previous_token_type = token_type.clone();
        Token::new(
            token_type,
            text,
            raw,
            self.start_line,
            self.start_column,
            self.start,
        )
    }

    fn make_error_token_at(
        &mut self,
        kind: CompilationErrorKind,
        message: &str,
        line: u32,
        column: u32,
        offset: usize,
    ) -> Token {
        self.previous_token_type = TokenType::Error(kind);
        Token::new(
            TokenType::Error(kind),
            String::from(message),
            String::new(),
            line,
            column,
            offset,
        )
    }
    fn make_eof_token(&mut self) -> Token {
        self.previous_token_type = TokenType::Eof;
        Token::new(
            TokenType::Eof,
            String::new(),
            String::new(),
            self.start_line,
            self.start_column,
            self.start,
        )
    }
}
