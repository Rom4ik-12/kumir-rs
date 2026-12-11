use crate::ast::*;
use crate::token::{Span, Token, TokenKind};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
#[error("Синтаксическая ошибка (строка {line}, позиция {col}): {message}")]
pub struct ParseError {
    pub line: usize,
    pub col: usize,
    pub start: usize,
    pub end: usize,
    pub message: String,
}

pub fn parse(tokens: &[Token]) -> Result<Program, Vec<ParseError>> {
    let mut parser = Parser::new(tokens);
    let program = parser.parse_program();
    if parser.errors.is_empty() {
        Ok(program)
    } else {
        Err(parser.errors)
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    errors: Vec<ParseError>,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            pos: 0,
            errors: Vec::new(),
        }
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("tokens must end with Eof"))
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn advance(&mut self) -> &'a Token {
        let idx = self.pos.min(self.tokens.len().saturating_sub(1));
        let tok = &self.tokens[idx];
        if tok.kind != TokenKind::Eof {
            self.pos += 1;
        }
        tok
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek_kind(), TokenKind::Eof)
    }

    fn at_stmt_end(&self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::Newline
                | TokenKind::Semicolon
                | TokenKind::Eof
                | TokenKind::KwDone
                | TokenKind::KwElse
                | TokenKind::KwEnd
                | TokenKind::KwEndLoop
                | TokenKind::KwEndLoopIf
                | TokenKind::KwCase
        )
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Semicolon) {
            self.advance();
        }
    }

    fn consume_stmt_end(&mut self) {
        if matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Semicolon) {
            self.skip_separators();
        }
    }

    fn error_at(&mut self, span: Span, message: impl Into<String>) {
        self.errors.push(ParseError {
            line: span.line,
            col: span.col,
            start: span.start,
            end: span.end,
            message: message.into(),
        });
    }

    fn sync_to_next_line(&mut self) {
        while !self.at_eof()
            && !matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Semicolon)
        {
            self.advance();
        }
        self.skip_separators();
    }

    fn expect_kind(&mut self, expected: &TokenKind, msg: &str) -> bool {
        if self.peek_kind() == expected {
            self.advance();
            true
        } else {
            let span = self.peek().span;
            self.error_at(span, msg);
            false
        }
    }

    fn parse_ident_phrase(&mut self) -> Option<(String, Span)> {
        let first_span = self.peek().span;
        let mut parts = Vec::new();
        let mut last_span = first_span;

        while let TokenKind::Ident(w) = self.peek_kind() {
            parts.push(w.clone());
            last_span = self.peek().span;
            self.advance();
        }

        if parts.is_empty() {
            None
        } else {
            Some((
                parts.join(" "),
                Span::new(first_span.line, first_span.col, first_span.start, last_span.end),
            ))
        }
    }

    fn parse_var_type(&mut self) -> Option<VarType> {
        let base = match self.peek_kind() {
            TokenKind::KwType(b) => *b,
            _ => return None,
        };
        self.advance();
        let is_array = if matches!(self.peek_kind(), TokenKind::KwArray) {
            self.advance();
            true
        } else {
            false
        };
        Some(VarType { base, is_array })
    }

    fn parse_program(&mut self) -> Program {
        let mut uses = Vec::new();
        let mut globals = Vec::new();
        let mut algorithms = Vec::new();

        self.skip_separators();

        while !self.at_eof() {
            match self.peek_kind() {
                TokenKind::KwUse => {
                    self.advance();
                    if let Some((name, span)) = self.parse_ident_phrase() {
                        uses.push(UseModule { name, span });
                        while matches!(self.peek_kind(), TokenKind::Comma) {
                            self.advance();
                            if let Some((n, s)) = self.parse_ident_phrase() {
                                uses.push(UseModule { name: n, span: s });
                            }
                        }
                    } else {
                        let span = self.peek().span;
                        self.error_at(span, "Ожидалось имя исполнителя после 'использовать'");
                    }
                    self.consume_stmt_end();
                }
                TokenKind::KwType(_) => {
                    let mut decls = self.parse_var_decl();
                    globals.append(&mut decls);
                    self.consume_stmt_end();
                }
                TokenKind::KwAlg => {
                    if let Some(alg) = self.parse_algorithm() {
                        algorithms.push(alg);
                    }
                    self.skip_separators();
                }
                TokenKind::KwModule => {
                    // Skip module header or parse its algorithms
                    self.advance();
                    let _ = self.parse_ident_phrase();
                    self.consume_stmt_end();
                }
                TokenKind::KwEndModule => {
                    self.advance();
                    self.consume_stmt_end();
                }
                _ => {
                    let span = self.peek().span;
                    let raw = self.peek().raw.clone();
                    self.error_at(span, format!("Строка вне алгоритма: '{raw}'"));
                    self.sync_to_next_line();
                }
            }
        }

        Program {
            uses,
            globals,
            algorithms,
        }
    }

    fn parse_algorithm(&mut self) -> Option<Algorithm> {
        let alg_span = self.peek().span;
        self.advance(); // 'алг'

        let return_type = self.parse_var_type();
        let name = if let Some((n, _)) = self.parse_ident_phrase() {
            n
        } else {
            String::new()
        };

        let mut params = Vec::new();
        if matches!(self.peek_kind(), TokenKind::LParen) {
            self.advance();
            params = self.parse_param_list();
            self.expect_kind(&TokenKind::RParen, "Ожидалась закрывающая скобка ')' в списке параметров");
        }

        self.skip_separators();

        let mut pre_conditions = Vec::new();
        let mut post_conditions = Vec::new();

        loop {
            match self.peek_kind() {
                TokenKind::KwPre => {
                    self.advance();
                    if let Some(e) = self.parse_expr() {
                        pre_conditions.push(e);
                    }
                    self.consume_stmt_end();
                }
                TokenKind::KwPost => {
                    self.advance();
                    if let Some(e) = self.parse_expr() {
                        post_conditions.push(e);
                    }
                    self.consume_stmt_end();
                }
                _ => break,
            }
        }

        if !matches!(self.peek_kind(), TokenKind::KwBegin) {
            let span = self.peek().span;
            self.error_at(span, "Ожидалось ключевое слово 'нач' в начале тела алгоритма");
            self.sync_to_next_line();
            return None;
        }
        self.advance(); // 'нач'
        self.skip_separators();

        let body = self.parse_block_until(&[TokenKind::KwEnd]);

        if !matches!(self.peek_kind(), TokenKind::KwEnd) {
            let span = self.peek().span;
            self.error_at(span, "Ожидалось ключевое слово 'кон' в конце алгоритма");
        } else {
            self.advance();
        }

        Some(Algorithm {
            name,
            return_type,
            params,
            pre_conditions,
            post_conditions,
            body,
            span: alg_span,
        })
    }

    fn parse_param_list(&mut self) -> Vec<Param> {
        let mut params = Vec::new();
        let mut current_mode = ParamMode::Arg;
        let mut current_type: Option<VarType> = None;

        while !matches!(self.peek_kind(), TokenKind::RParen | TokenKind::Eof) {
            match self.peek_kind() {
                TokenKind::KwArg => {
                    current_mode = ParamMode::Arg;
                    self.advance();
                }
                TokenKind::KwRes => {
                    current_mode = ParamMode::Res;
                    self.advance();
                }
                TokenKind::KwArgRes => {
                    current_mode = ParamMode::ArgRes;
                    self.advance();
                }
                _ => {}
            }

            if let Some(vt) = self.parse_var_type() {
                current_type = Some(vt);
            }

            let Some(vt) = current_type.clone() else {
                let span = self.peek().span;
                self.error_at(span, "Ожидался тип параметра (цел, вещ, сим, лит, лог)");
                break;
            };

            if let Some((name, span)) = self.parse_ident_phrase() {
                let bounds = if vt.is_array && matches!(self.peek_kind(), TokenKind::LBracket) {
                    self.parse_array_bounds()
                } else {
                    Vec::new()
                };
                params.push(Param {
                    mode: current_mode,
                    var_type: vt,
                    name,
                    bounds,
                    span,
                });
            } else {
                let span = self.peek().span;
                self.error_at(span, "Ожидалось имя параметра");
                break;
            }

            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        params
    }

    fn parse_array_bounds(&mut self) -> Vec<(Expr, Expr)> {
        let mut bounds = Vec::new();
        self.advance(); // '['
        while !matches!(self.peek_kind(), TokenKind::RBracket | TokenKind::Eof) {
            let Some(low) = self.parse_expr() else {
                break;
            };
            if !self.expect_kind(&TokenKind::Colon, "Ожидалось ':' в границах массива") {
                break;
            }
            let Some(high) = self.parse_expr() else {
                break;
            };
            bounds.push((low, high));
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_kind(&TokenKind::RBracket, "Ожидалась ']' после границ массива");
        bounds
    }

    fn parse_var_decl(&mut self) -> Vec<VarDeclItem> {
        let mut items = Vec::new();
        let Some(vt) = self.parse_var_type() else {
            return items;
        };

        loop {
            let Some((name, span)) = self.parse_ident_phrase() else {
                let s = self.peek().span;
                self.error_at(s, "Ожидалось имя переменной");
                break;
            };

            let bounds = if vt.is_array && matches!(self.peek_kind(), TokenKind::LBracket) {
                self.parse_array_bounds()
            } else {
                Vec::new()
            };

            let init = if matches!(self.peek_kind(), TokenKind::Eq | TokenKind::Assign) {
                self.advance();
                self.parse_expr()
            } else {
                None
            };

            items.push(VarDeclItem {
                var_type: vt.clone(),
                name,
                bounds,
                init,
                span,
            });

            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        items
    }

    fn parse_block_until(&mut self, stop_tokens: &[TokenKind]) -> Vec<Stmt> {
        let mut stmts = Vec::new();
        self.skip_separators();

        while !self.at_eof() && !stop_tokens.contains(self.peek_kind()) {
            let before = self.pos;
            if let Some(stmt) = self.parse_stmt() {
                stmts.push(stmt);
            } else if self.pos == before {
                self.advance();
            }
            self.skip_separators();
        }

        stmts
    }

    fn parse_stmt(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        match self.peek_kind().clone() {
            TokenKind::KwType(_) => {
                let decls = self.parse_var_decl();
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::VarDecl(decls),
                    span,
                })
            }
            TokenKind::KwIf => self.parse_if(),
            TokenKind::KwSwitch => self.parse_switch(),
            TokenKind::KwLoop => self.parse_loop(),
            TokenKind::KwExit => {
                self.advance();
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::Exit,
                    span,
                })
            }
            TokenKind::KwPause => {
                self.advance();
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::Pause,
                    span,
                })
            }
            TokenKind::KwStop => {
                self.advance();
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::Stop,
                    span,
                })
            }
            TokenKind::KwAssert => {
                self.advance();
                let cond = self.parse_expr()?;
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::Assert(cond),
                    span,
                })
            }
            TokenKind::KwInput => self.parse_input(),
            TokenKind::KwOutput => self.parse_output(),
            TokenKind::KwReturnVal => {
                self.advance();
                if self.expect_kind(&TokenKind::Assign, "Ожидалось ':=' после 'знач'") {
                    let value = self.parse_expr()?;
                    self.consume_stmt_end();
                    Some(Stmt {
                        kind: StmtKind::Assign {
                            target: LValue::ReturnVal,
                            value,
                        },
                        span,
                    })
                } else {
                    self.sync_to_next_line();
                    None
                }
            }
            TokenKind::Ident(_) => self.parse_ident_stmt(),
            _ => {
                let raw = self.peek().raw.clone();
                self.error_at(span, format!("Неожиданное ключевое слово или символ '{raw}'"));
                self.sync_to_next_line();
                None
            }
        }
    }

    fn parse_ident_stmt(&mut self) -> Option<Stmt> {
        let (name, span) = self.parse_ident_phrase()?;

        match self.peek_kind() {
            TokenKind::Assign => {
                self.advance();
                let value = self.parse_expr()?;
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::Assign {
                        target: LValue::Var(name),
                        value,
                    },
                    span,
                })
            }
            TokenKind::LBracket => {
                let target = self.parse_lvalue_index(name)?;
                if self.expect_kind(&TokenKind::Assign, "Ожидалось ':=' после индекса") {
                    let value = self.parse_expr()?;
                    self.consume_stmt_end();
                    Some(Stmt {
                        kind: StmtKind::Assign { target, value },
                        span,
                    })
                } else {
                    self.sync_to_next_line();
                    None
                }
            }
            TokenKind::LParen => {
                self.advance();
                let args = self.parse_arg_list();
                self.expect_kind(&TokenKind::RParen, "Ожидалась закрывающая скобка ')'");
                self.consume_stmt_end();
                Some(Stmt {
                    kind: StmtKind::Call { name, args },
                    span,
                })
            }
            _ => {
                if self.at_stmt_end() {
                    self.consume_stmt_end();
                    Some(Stmt {
                        kind: StmtKind::Call {
                            name,
                            args: Vec::new(),
                        },
                        span,
                    })
                } else {
                    let err_span = self.peek().span;
                    self.error_at(err_span, format!("Ожидалось ':=' или '(' после '{name}'"));
                    self.sync_to_next_line();
                    None
                }
            }
        }
    }

    fn parse_lvalue_index(&mut self, name: String) -> Option<LValue> {
        self.advance(); // '['
        // Check for slice `[:end]`
        if matches!(self.peek_kind(), TokenKind::Colon) {
            self.advance();
            let end = if matches!(self.peek_kind(), TokenKind::RBracket) {
                None
            } else {
                self.parse_expr()
            };
            self.expect_kind(&TokenKind::RBracket, "Ожидалась ']'");
            return Some(LValue::Slice {
                name,
                start: None,
                end,
            });
        }

        let first = self.parse_expr()?;
        if matches!(self.peek_kind(), TokenKind::Colon) {
            self.advance();
            let end = if matches!(self.peek_kind(), TokenKind::RBracket) {
                None
            } else {
                self.parse_expr()
            };
            self.expect_kind(&TokenKind::RBracket, "Ожидалась ']'");
            return Some(LValue::Slice {
                name,
                start: Some(first),
                end,
            });
        }

        let mut indices = vec![first];
        while matches!(self.peek_kind(), TokenKind::Comma) {
            self.advance();
            if let Some(idx) = self.parse_expr() {
                indices.push(idx);
            }
        }
        self.expect_kind(&TokenKind::RBracket, "Ожидалась ']'");
        Some(LValue::Index { name, indices })
    }

    fn parse_if(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        self.advance(); // 'если'

        let cond = self.parse_expr()?;
        self.skip_separators();
        self.expect_kind(&TokenKind::KwThen, "Ожидалось 'то' после условия 'если'");

        let then_body = self.parse_block_until(&[TokenKind::KwElse, TokenKind::KwDone]);

        let else_body = if matches!(self.peek_kind(), TokenKind::KwElse) {
            self.advance();
            self.parse_block_until(&[TokenKind::KwDone])
        } else {
            Vec::new()
        };

        self.expect_kind(&TokenKind::KwDone, "Ожидалось 'все' в конце ветвления 'если'");
        self.consume_stmt_end();

        Some(Stmt {
            kind: StmtKind::If {
                cond,
                then_body,
                else_body,
            },
            span,
        })
    }

    fn parse_switch(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        self.advance(); // 'выбор'
        self.skip_separators();

        let mut cases = Vec::new();
        while matches!(self.peek_kind(), TokenKind::KwCase) {
            self.advance(); // 'при'
            let cond = self.parse_expr()?;
            self.expect_kind(&TokenKind::Colon, "Ожидалось ':' после условия 'при'");
            let body = self.parse_block_until(&[
                TokenKind::KwCase,
                TokenKind::KwElse,
                TokenKind::KwDone,
            ]);
            cases.push((cond, body));
        }

        let else_body = if matches!(self.peek_kind(), TokenKind::KwElse) {
            self.advance();
            if matches!(self.peek_kind(), TokenKind::Colon) {
                self.advance();
            }
            self.parse_block_until(&[TokenKind::KwDone])
        } else {
            Vec::new()
        };

        self.expect_kind(&TokenKind::KwDone, "Ожидалось 'все' в конце 'выбор'");
        self.consume_stmt_end();

        Some(Stmt {
            kind: StmtKind::Switch { cases, else_body },
            span,
        })
    }

    fn parse_loop(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        self.advance(); // 'нц'

        let kind = match self.peek_kind() {
            TokenKind::KwFor => {
                self.advance(); // 'для'
                let (var, _) = match self.parse_ident_phrase() {
                    Some(v) => v,
                    None => {
                        let s = self.peek().span;
                        self.error_at(s, "Ожидалось имя переменной цикла после 'для'");
                        return None;
                    }
                };
                self.expect_kind(&TokenKind::KwFrom, "Ожидалось 'от' в цикле 'для'");
                let from = self.parse_expr()?;
                self.expect_kind(&TokenKind::KwTo, "Ожидалось 'до' в цикле 'для'");
                let to = self.parse_expr()?;
                let step = if matches!(self.peek_kind(), TokenKind::KwStep) {
                    self.advance();
                    self.parse_expr()
                } else {
                    None
                };
                LoopKind::For {
                    var,
                    from,
                    to,
                    step,
                }
            }
            TokenKind::KwWhile => {
                self.advance(); // 'пока'
                let cond = self.parse_expr()?;
                LoopKind::While(cond)
            }
            TokenKind::Newline | TokenKind::Semicolon => LoopKind::Forever,
            _ => {
                let count = self.parse_expr()?;
                self.expect_kind(&TokenKind::KwTimes, "Ожидалось 'раз' в заголовке цикла");
                LoopKind::Times(count)
            }
        };

        self.consume_stmt_end();
        let body = self.parse_block_until(&[TokenKind::KwEndLoop, TokenKind::KwEndLoopIf]);

        let post_cond = if matches!(self.peek_kind(), TokenKind::KwEndLoopIf) {
            self.advance();
            self.parse_expr()
        } else if matches!(self.peek_kind(), TokenKind::KwEndLoop) {
            self.advance();
            None
        } else {
            let s = self.peek().span;
            self.error_at(s, "Ожидалось 'кц' или 'кц при' в конце цикла");
            None
        };

        self.consume_stmt_end();

        Some(Stmt {
            kind: StmtKind::Loop {
                kind,
                body,
                post_cond,
            },
            span,
        })
    }

    fn parse_input(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        self.advance(); // 'ввод'
        let mut targets = Vec::new();

        loop {
            if let Some((name, _)) = self.parse_ident_phrase() {
                if matches!(self.peek_kind(), TokenKind::LBracket) {
                    if let Some(lv) = self.parse_lvalue_index(name) {
                        targets.push(lv);
                    }
                } else {
                    targets.push(LValue::Var(name));
                }
            } else {
                let s = self.peek().span;
                self.error_at(s, "Ожидалась переменная в операторе 'ввод'");
                break;
            }

            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        self.consume_stmt_end();
        Some(Stmt {
            kind: StmtKind::Input(targets),
            span,
        })
    }

    fn parse_output(&mut self) -> Option<Stmt> {
        let span = self.peek().span;
        self.advance(); // 'вывод'
        let mut items = Vec::new();

        while !self.at_stmt_end() {
            if matches!(self.peek_kind(), TokenKind::KwNewLine) {
                self.advance();
                items.push(OutputItem::NewLine);
            } else if let Some(expr) = self.parse_expr() {
                let width = if matches!(self.peek_kind(), TokenKind::Colon) {
                    self.advance();
                    self.parse_expr()
                } else {
                    None
                };
                let precision = if matches!(self.peek_kind(), TokenKind::Colon) {
                    self.advance();
                    self.parse_expr()
                } else {
                    None
                };
                items.push(OutputItem::Expr {
                    expr,
                    width,
                    precision,
                });
            } else {
                break;
            }

            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        self.consume_stmt_end();
        Some(Stmt {
            kind: StmtKind::Output(items),
            span,
        })
    }

    fn parse_arg_list(&mut self) -> Vec<Expr> {
        let mut args = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RParen | TokenKind::Eof) {
            if let Some(e) = self.parse_expr() {
                args.push(e);
            } else {
                break;
            }
            if matches!(self.peek_kind(), TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }
        args
    }

    // Expressions with precedence:
    // or -> and -> not -> cmp (=, <>, <, <=, >, >=) -> add (+, -) -> mul (*, /) -> unary (+, -) -> power (**, right-assoc) -> primary

    fn parse_expr(&mut self) -> Option<Expr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Option<Expr> {
        let mut left = self.parse_and()?;
        while matches!(self.peek_kind(), TokenKind::KwOr) {
            self.advance();
            let right = self.parse_and()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_and(&mut self) -> Option<Expr> {
        let mut left = self.parse_not()?;
        while matches!(self.peek_kind(), TokenKind::KwAnd) {
            self.advance();
            let right = self.parse_not()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::And,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_not(&mut self) -> Option<Expr> {
        if matches!(self.peek_kind(), TokenKind::KwNot) {
            let span = self.peek().span;
            self.advance();
            let expr = self.parse_not()?;
            return Some(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                },
                span,
            });
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Option<Expr> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Eq => BinaryOp::Eq,
                TokenKind::Ne => BinaryOp::Ne,
                TokenKind::Lt => BinaryOp::Lt,
                TokenKind::Le => BinaryOp::Le,
                TokenKind::Gt => BinaryOp::Gt,
                TokenKind::Ge => BinaryOp::Ge,
                _ => break,
            };
            self.advance();
            let right = self.parse_add()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_add(&mut self) -> Option<Expr> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_mul()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_mul(&mut self) -> Option<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            let span = left.span;
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Some(left)
    }

    fn parse_unary(&mut self) -> Option<Expr> {
        match self.peek_kind() {
            TokenKind::Minus => {
                let span = self.peek().span;
                self.advance();
                let expr = self.parse_unary()?;
                Some(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(expr),
                    },
                    span,
                })
            }
            TokenKind::Plus => {
                let span = self.peek().span;
                self.advance();
                let expr = self.parse_unary()?;
                Some(Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Pos,
                        expr: Box::new(expr),
                    },
                    span,
                })
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Option<Expr> {
        let base = self.parse_primary()?;
        if matches!(self.peek_kind(), TokenKind::Power) {
            self.advance();
            let exp = self.parse_unary()?;
            let span = base.span;
            return Some(Expr {
                kind: ExprKind::Binary {
                    op: BinaryOp::Pow,
                    left: Box::new(base),
                    right: Box::new(exp),
                },
                span,
            });
        }
        Some(base)
    }

    fn parse_primary(&mut self) -> Option<Expr> {
        let span = self.peek().span;
        match self.peek_kind().clone() {
            TokenKind::IntLit(v) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Int(v),
                    span,
                })
            }
            TokenKind::RealLit(v) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Real(v),
                    span,
                })
            }
            TokenKind::StringLit(s) => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::String(s),
                    span,
                })
            }
            TokenKind::KwTrue => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Bool(true),
                    span,
                })
            }
            TokenKind::KwFalse => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::Bool(false),
                    span,
                })
            }
            TokenKind::KwReturnVal => {
                self.advance();
                Some(Expr {
                    kind: ExprKind::ReturnVal,
                    span,
                })
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect_kind(&TokenKind::RParen, "Ожидалась закрывающая скобка ')'");
                Some(expr)
            }
            TokenKind::Ident(_) => {
                let (name, id_span) = self.parse_ident_phrase()?;
                if matches!(self.peek_kind(), TokenKind::LParen) {
                    self.advance();
                    let args = self.parse_arg_list();
                    self.expect_kind(&TokenKind::RParen, "Ожидалась закрывающая скобка ')'");
                    Some(Expr {
                        kind: ExprKind::Call { name, args },
                        span: id_span,
                    })
                } else if matches!(self.peek_kind(), TokenKind::LBracket) {
                    self.advance();
                    if matches!(self.peek_kind(), TokenKind::Colon) {
                        self.advance();
                        let end = if matches!(self.peek_kind(), TokenKind::RBracket) {
                            None
                        } else {
                            self.parse_expr().map(Box::new)
                        };
                        self.expect_kind(&TokenKind::RBracket, "Ожидалась ']'");
                        return Some(Expr {
                            kind: ExprKind::Slice {
                                name,
                                start: None,
                                end,
                            },
                            span: id_span,
                        });
                    }
                    let first = self.parse_expr()?;
                    if matches!(self.peek_kind(), TokenKind::Colon) {
                        self.advance();
                        let end = if matches!(self.peek_kind(), TokenKind::RBracket) {
                            None
                        } else {
                            self.parse_expr().map(Box::new)
                        };
                        self.expect_kind(&TokenKind::RBracket, "Ожидалась ']'");
                        return Some(Expr {
                            kind: ExprKind::Slice {
                                name,
                                start: Some(Box::new(first)),
                                end,
                            },
                            span: id_span,
                        });
                    }
                    let mut indices = vec![first];
                    while matches!(self.peek_kind(), TokenKind::Comma) {
                        self.advance();
                        if let Some(idx) = self.parse_expr() {
                            indices.push(idx);
                        }
                    }
                    self.expect_kind(&TokenKind::RBracket, "Ожидалась ']'");
                    Some(Expr {
                        kind: ExprKind::Index { name, indices },
                        span: id_span,
                    })
                } else {
                    Some(Expr {
                        kind: ExprKind::Ident(name),
                        span: id_span,
                    })
                }
            }
            _ => {
                let raw = self.peek().raw.clone();
                self.error_at(span, format!("Ожидалось выражение, найдено '{raw}'"));
                None
            }
        }
    }
}
