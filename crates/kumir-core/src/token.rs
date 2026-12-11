use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    /// 1-based line number
    pub line: usize,
    /// 1-based character column
    pub col: usize,
    /// 0-based byte offset in source
    pub start: usize,
    /// 0-based byte end offset in source
    pub end: usize,
}

impl Span {
    pub fn new(line: usize, col: usize, start: usize, end: usize) -> Self {
        Self { line, col, start, end }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseType {
    Int,
    Real,
    Char,
    String,
    Bool,
    Color,
    File,
}

impl fmt::Display for BaseType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BaseType::Int => write!(f, "цел"),
            BaseType::Real => write!(f, "вещ"),
            BaseType::Char => write!(f, "сим"),
            BaseType::String => write!(f, "лит"),
            BaseType::Bool => write!(f, "лог"),
            BaseType::Color => write!(f, "цвет"),
            BaseType::File => write!(f, "файл"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Structure & Modules
    KwModule,      // исп | module
    KwEndModule,   // кон исп | кон_исп | end module | end_module
    KwUse,         // использовать | use
    KwAlg,         // алг | algorhitm | alg
    KwBegin,       // нач | begin
    KwEnd,         // кон | end
    KwPre,         // дано | pre
    KwPost,        // надо | post
    KwAssert,      // утв | assert

    // Control Flow
    KwLoop,        // нц | do
    KwEndLoop,     // кц | end do | end_do
    KwEndLoopIf,   // кц при | кц_при | end do if | end_do_if
    KwFor,         // для | for
    KwTimes,       // раз | раза | times
    KwWhile,       // пока | while
    KwFrom,        // от | from
    KwTo,          // до | to
    KwStep,        // шаг | step
    KwExit,        // выход | exit
    KwIf,          // если | if
    KwThen,        // то | then
    KwElse,        // иначе | else
    KwDone,        // все | всё | done
    KwSwitch,      // выбор | switch
    KwCase,        // при | case

    // I/O & Execution
    KwInput,       // ввод | scan
    KwOutput,      // вывод | print
    KwFileInput,   // Фввод | f_scan
    KwFileOutput,  // Фвывод | f_print
    KwNewLine,     // нс | endl
    KwPause,       // пауза | pause
    KwStop,        // стоп | halt
    KwAssignStream,// НАЗНАЧИТЬ | assign

    // Operators & Constants
    KwNot,         // не | not
    KwAnd,         // и | and
    KwOr,          // или | or
    KwTrue,        // да | true
    KwFalse,       // нет | false
    KwReturnVal,   // знач

    // Parameter Modifiers & Types
    KwArg,         // арг | read
    KwRes,         // рез | write
    KwArgRes,      // арг рез | read write
    KwType(BaseType),
    KwArray,       // таб | array

    // Literals & Identifiers
    IntLit(i64),
    RealLit(f64),
    StringLit(String),
    Ident(String),

    // Punctuation & Operators
    Assign,        // :=
    Power,         // **
    Le,            // <=
    Ge,            // >=
    Ne,            // <>
    Eq,            // =
    Lt,            // <
    Gt,            // >
    Plus,          // +
    Minus,         // -
    Star,          // *
    Slash,         // /
    LParen,        // (
    RParen,        // )
    LBracket,      // [
    RBracket,      // ]
    Comma,         // ,
    Colon,         // :
    Semicolon,     // ;

    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub raw: String,
}

impl Token {
    pub fn new(kind: TokenKind, span: Span, raw: impl Into<String>) -> Self {
        Self {
            kind,
            span,
            raw: raw.into(),
        }
    }
}
