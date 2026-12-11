use crate::token::{BaseType, Span, Token, TokenKind};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
#[error("Лексическая ошибка (строка {line}, позиция {col}): {message}")]
pub struct LexError {
    pub line: usize,
    pub col: usize,
    pub start: usize,
    pub end: usize,
    pub message: String,
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, Vec<LexError>> {
    let mut lexer = Lexer::new(source);
    let mut tokens = Vec::new();
    let mut errors = Vec::new();

    loop {
        match lexer.next_token() {
            Ok(tok) => {
                let is_eof = tok.kind == TokenKind::Eof;
                tokens.push(tok);
                if is_eof {
                    break;
                }
            }
            Err(err) => {
                errors.push(err);
            }
        }
    }

    if errors.is_empty() {
        Ok(tokens)
    } else {
        Err(errors)
    }
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    fn peek_char(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_horizontal_ws(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch == ' ' || ch == '\t' || ch == '\r' {
                self.advance_char();
            } else {
                break;
            }
        }
    }

    fn next_token(&mut self) -> Result<Token, LexError> {
        loop {
            self.skip_horizontal_ws();

            let start = self.pos;
            let line = self.line;
            let col = self.col;

            let Some(ch) = self.peek_char() else {
                return Ok(Token::new(TokenKind::Eof, Span::new(line, col, start, start), ""));
            };

            // Comment `| ...`
            if ch == '|' {
                while let Some(c) = self.peek_char() {
                    if c == '\n' {
                        break;
                    }
                    self.advance_char();
                }
                continue;
            }

            // Newline
            if ch == '\n' {
                self.advance_char();
                return Ok(Token::new(
                    TokenKind::Newline,
                    Span::new(line, col, start, self.pos),
                    "\n",
                ));
            }

            // String literal `'...'` or `"..."`
            if ch == '\'' || ch == '"' {
                return self.lex_string(ch);
            }

            // Hex literal `$FF`
            if ch == '$' {
                return self.lex_hex();
            }

            // Number
            if ch.is_ascii_digit() {
                return self.lex_number();
            }

            // Word (keyword or identifier)
            if is_ident_start(ch) {
                return Ok(self.lex_word());
            }

            // Two-char and single-char operators/punctuation
            self.advance_char();
            let kind = match ch {
                ':' => {
                    if self.peek_char() == Some('=') {
                        self.advance_char();
                        TokenKind::Assign
                    } else {
                        TokenKind::Colon
                    }
                }
                '*' => {
                    if self.peek_char() == Some('*') {
                        self.advance_char();
                        TokenKind::Power
                    } else {
                        TokenKind::Star
                    }
                }
                '<' => {
                    if self.peek_char() == Some('=') {
                        self.advance_char();
                        TokenKind::Le
                    } else if self.peek_char() == Some('>') {
                        self.advance_char();
                        TokenKind::Ne
                    } else {
                        TokenKind::Lt
                    }
                }
                '>' => {
                    if self.peek_char() == Some('=') {
                        self.advance_char();
                        TokenKind::Ge
                    } else {
                        TokenKind::Gt
                    }
                }
                '=' => TokenKind::Eq,
                '+' => TokenKind::Plus,
                '-' => TokenKind::Minus,
                '/' => TokenKind::Slash,
                '(' => TokenKind::LParen,
                ')' => TokenKind::RParen,
                '[' => TokenKind::LBracket,
                ']' => TokenKind::RBracket,
                ',' => TokenKind::Comma,
                ';' => TokenKind::Semicolon,
                _ => {
                    return Err(LexError {
                        line,
                        col,
                        start,
                        end: self.pos,
                        message: format!("Неожиданный символ '{ch}'"),
                    });
                }
            };

            let raw = &self.src[start..self.pos];
            return Ok(Token::new(kind, Span::new(line, col, start, self.pos), raw));
        }
    }

    fn lex_string(&mut self, quote: char) -> Result<Token, LexError> {
        let start = self.pos;
        let line = self.line;
        let col = self.col;
        self.advance_char(); // opening quote

        let mut value = String::new();
        loop {
            match self.peek_char() {
                None | Some('\n') => {
                    return Err(LexError {
                        line,
                        col,
                        start,
                        end: self.pos,
                        message: "Незакрытая строковая константа".to_string(),
                    });
                }
                Some(c) if c == quote => {
                    self.advance_char();
                    break;
                }
                Some(c) => {
                    self.advance_char();
                    value.push(c);
                }
            }
        }

        let raw = &self.src[start..self.pos];
        Ok(Token::new(
            TokenKind::StringLit(value),
            Span::new(line, col, start, self.pos),
            raw,
        ))
    }

    fn lex_hex(&mut self) -> Result<Token, LexError> {
        let start = self.pos;
        let line = self.line;
        let col = self.col;
        self.advance_char(); // '$'

        let hex_start = self.pos;
        while let Some(c) = self.peek_char() {
            if c.is_ascii_hexdigit() {
                self.advance_char();
            } else {
                break;
            }
        }

        if self.pos == hex_start {
            return Err(LexError {
                line,
                col,
                start,
                end: self.pos,
                message: "Ожидались шестнадцатеричные цифры после '$'".to_string(),
            });
        }

        let hex_str = &self.src[hex_start..self.pos];
        let val = i64::from_str_radix(hex_str, 16).map_err(|_| LexError {
            line,
            col,
            start,
            end: self.pos,
            message: format!("Некорректное шестнадцатеричное число '${hex_str}'"),
        })?;

        let raw = &self.src[start..self.pos];
        Ok(Token::new(
            TokenKind::IntLit(val),
            Span::new(line, col, start, self.pos),
            raw,
        ))
    }

    fn lex_number(&mut self) -> Result<Token, LexError> {
        let start = self.pos;
        let line = self.line;
        let col = self.col;

        while let Some(c) = self.peek_char() {
            if c.is_ascii_digit() {
                self.advance_char();
            } else {
                break;
            }
        }

        let mut is_real = false;
        if self.peek_char() == Some('.') {
            // Check next char after '.'
            let rest = &self.src[self.pos + 1..];
            if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                is_real = true;
                self.advance_char(); // '.'
                while let Some(c) = self.peek_char() {
                    if c.is_ascii_digit() {
                        self.advance_char();
                    } else {
                        break;
                    }
                }
            }
        }

        if matches!(self.peek_char(), Some('e') | Some('E')) {
            is_real = true;
            self.advance_char();
            if matches!(self.peek_char(), Some('+') | Some('-')) {
                self.advance_char();
            }
            let exp_start = self.pos;
            while let Some(c) = self.peek_char() {
                if c.is_ascii_digit() {
                    self.advance_char();
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                return Err(LexError {
                    line,
                    col,
                    start,
                    end: self.pos,
                    message: "Ожидался показатель степени после 'e'".to_string(),
                });
            }
        }

        let raw = &self.src[start..self.pos];
        if is_real {
            let val: f64 = raw.parse().map_err(|_| LexError {
                line,
                col,
                start,
                end: self.pos,
                message: format!("Некорректное вещественное число '{raw}'"),
            })?;
            Ok(Token::new(
                TokenKind::RealLit(val),
                Span::new(line, col, start, self.pos),
                raw,
            ))
        } else {
            let val: i64 = raw.parse().map_err(|_| LexError {
                line,
                col,
                start,
                end: self.pos,
                message: format!("Некорректное целое число '{raw}'"),
            })?;
            Ok(Token::new(
                TokenKind::IntLit(val),
                Span::new(line, col, start, self.pos),
                raw,
            ))
        }
    }

    fn peek_next_word(&self) -> Option<(String, usize, usize, usize)> {
        let mut p = self.pos;
        let mut l = self.line;
        let mut c = self.col;
        while let Some(ch) = self.src[p..].chars().next() {
            if ch == ' ' || ch == '\t' || ch == '\r' {
                p += ch.len_utf8();
                c += 1;
            } else {
                break;
            }
        }
        let ch = self.src[p..].chars().next()?;
        if !is_ident_start(ch) {
            return None;
        }
        let w_start = p;
        while let Some(wc) = self.src[p..].chars().next() {
            if is_ident_continue(wc) {
                p += wc.len_utf8();
                c += 1;
            } else {
                break;
            }
        }
        let _ = l;
        l = self.line;
        let _ = l;
        Some((self.src[w_start..p].to_string(), p, c, w_start))
    }

    fn lex_word(&mut self) -> Token {
        let start = self.pos;
        let line = self.line;
        let col = self.col;

        // Consume the first character (already validated by `is_ident_start`)
        self.advance_char();
        while let Some(c) = self.peek_char() {
            if is_ident_continue(c) {
                self.advance_char();
            } else {
                break;
            }
        }

        let word = &self.src[start..self.pos];

        // Check multi-word keywords
        match word {
            "кон" => {
                if let Some((next, next_pos, next_col, _)) = self.peek_next_word() {
                    if next == "исп" {
                        self.pos = next_pos;
                        self.col = next_col;
                        return Token::new(
                            TokenKind::KwEndModule,
                            Span::new(line, col, start, self.pos),
                            &self.src[start..self.pos],
                        );
                    }
                }
            }
            "кц" => {
                if let Some((next, next_pos, next_col, _)) = self.peek_next_word() {
                    if next == "при" {
                        self.pos = next_pos;
                        self.col = next_col;
                        return Token::new(
                            TokenKind::KwEndLoopIf,
                            Span::new(line, col, start, self.pos),
                            &self.src[start..self.pos],
                        );
                    }
                }
            }
            "арг" => {
                if let Some((next, next_pos, next_col, _)) = self.peek_next_word() {
                    if next == "рез" {
                        self.pos = next_pos;
                        self.col = next_col;
                        return Token::new(
                            TokenKind::KwArgRes,
                            Span::new(line, col, start, self.pos),
                            &self.src[start..self.pos],
                        );
                    }
                }
            }
            "end" => {
                if let Some((next, next_pos, next_col, _)) = self.peek_next_word() {
                    if next == "module" {
                        self.pos = next_pos;
                        self.col = next_col;
                        return Token::new(
                            TokenKind::KwEndModule,
                            Span::new(line, col, start, self.pos),
                            &self.src[start..self.pos],
                        );
                    } else if next == "do" {
                        self.pos = next_pos;
                        self.col = next_col;
                        if let Some((next2, next2_pos, next2_col, _)) = self.peek_next_word() {
                            if next2 == "if" {
                                self.pos = next2_pos;
                                self.col = next2_col;
                                return Token::new(
                                    TokenKind::KwEndLoopIf,
                                    Span::new(line, col, start, self.pos),
                                    &self.src[start..self.pos],
                                );
                            }
                        }
                        return Token::new(
                            TokenKind::KwEndLoop,
                            Span::new(line, col, start, self.pos),
                            &self.src[start..self.pos],
                        );
                    }
                }
            }
            "read" => {
                if let Some((next, next_pos, next_col, _)) = self.peek_next_word() {
                    if next == "write" {
                        self.pos = next_pos;
                        self.col = next_col;
                        return Token::new(
                            TokenKind::KwArgRes,
                            Span::new(line, col, start, self.pos),
                            &self.src[start..self.pos],
                        );
                    }
                }
            }
            _ => {}
        }

        let kind = match keyword_kind(word) {
            Some(k) => k,
            None => TokenKind::Ident(word.to_string()),
        };

        let _ = self.bytes;
        Token::new(kind, Span::new(line, col, start, self.pos), word)
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_' || ch == '@'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub fn keyword_kind(word: &str) -> Option<TokenKind> {
    Some(match word {
        // Structure
        "исп" | "module" => TokenKind::KwModule,
        "кон_исп" | "end_module" => TokenKind::KwEndModule,
        "использовать" | "use" => TokenKind::KwUse,
        "алг" | "algorhitm" | "algorithm" => TokenKind::KwAlg,
        "нач" | "begin" => TokenKind::KwBegin,
        "кон" | "end" => TokenKind::KwEnd,
        "дано" | "pre" => TokenKind::KwPre,
        "надо" | "post" => TokenKind::KwPost,
        "утв" | "assert" => TokenKind::KwAssert,

        // Control flow
        "нц" | "do" => TokenKind::KwLoop,
        "кц" | "end_do" => TokenKind::KwEndLoop,
        "кц_при" | "end_do_if" => TokenKind::KwEndLoopIf,
        "для" | "for" => TokenKind::KwFor,
        "раз" | "раза" | "times" => TokenKind::KwTimes,
        "пока" | "while" => TokenKind::KwWhile,
        "от" | "from" => TokenKind::KwFrom,
        "до" | "to" => TokenKind::KwTo,
        "шаг" | "step" => TokenKind::KwStep,
        "выход" | "exit" => TokenKind::KwExit,
        "если" | "if" => TokenKind::KwIf,
        "то" | "then" => TokenKind::KwThen,
        "иначе" | "else" => TokenKind::KwElse,
        "все" | "всё" | "done" => TokenKind::KwDone,
        "выбор" | "switch" => TokenKind::KwSwitch,
        "при" | "case" => TokenKind::KwCase,

        // I/O & Execution
        "ввод" | "scan" => TokenKind::KwInput,
        "вывод" | "print" => TokenKind::KwOutput,
        "Фввод" | "фввод" | "f_scan" => TokenKind::KwFileInput,
        "Фвывод" | "фвывод" | "f_print" => TokenKind::KwFileOutput,
        "нс" | "endl" => TokenKind::KwNewLine,
        "пауза" | "pause" => TokenKind::KwPause,
        "стоп" | "halt" => TokenKind::KwStop,
        "НАЗНАЧИТЬ" | "assign" => TokenKind::KwAssignStream,

        // Logical & Constants
        "не" | "not" => TokenKind::KwNot,
        "и" | "and" => TokenKind::KwAnd,
        "или" | "or" => TokenKind::KwOr,
        "да" | "true" => TokenKind::KwTrue,
        "нет" | "false" => TokenKind::KwFalse,
        "знач" => TokenKind::KwReturnVal,

        // Params & Types
        "арг" | "read" => TokenKind::KwArg,
        "рез" | "write" => TokenKind::KwRes,
        "аргрез" => TokenKind::KwArgRes,
        "таб" | "array" => TokenKind::KwArray,
        "цел" | "int" => TokenKind::KwType(BaseType::Int),
        "вещ" | "real" => TokenKind::KwType(BaseType::Real),
        "сим" | "char" => TokenKind::KwType(BaseType::Char),
        "лит" | "string" => TokenKind::KwType(BaseType::String),
        "лог" | "bool" => TokenKind::KwType(BaseType::Bool),
        "цвет" | "color" => TokenKind::KwType(BaseType::Color),
        "файл" | "file" => TokenKind::KwType(BaseType::File),

        _ => return None,
    })
}
