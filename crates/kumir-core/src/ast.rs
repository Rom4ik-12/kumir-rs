use crate::token::{BaseType, Span};

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub uses: Vec<UseModule>,
    pub globals: Vec<VarDeclItem>,
    pub algorithms: Vec<Algorithm>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UseModule {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarType {
    pub base: BaseType,
    pub is_array: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamMode {
    Arg,
    Res,
    ArgRes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub mode: ParamMode,
    pub var_type: VarType,
    pub name: String,
    pub bounds: Vec<(Expr, Expr)>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Algorithm {
    pub name: String,
    pub return_type: Option<VarType>,
    pub params: Vec<Param>,
    pub pre_conditions: Vec<Expr>,
    pub post_conditions: Vec<Expr>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarDeclItem {
    pub var_type: VarType,
    pub name: String,
    pub bounds: Vec<(Expr, Expr)>,
    pub init: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    VarDecl(Vec<VarDeclItem>),
    Assign {
        target: LValue,
        value: Expr,
    },
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    Switch {
        cases: Vec<(Expr, Vec<Stmt>)>,
        else_body: Vec<Stmt>,
    },
    Loop {
        kind: LoopKind,
        body: Vec<Stmt>,
        post_cond: Option<Expr>,
    },
    Exit,
    Input(Vec<LValue>),
    Output(Vec<OutputItem>),
    Assert(Expr),
    Pause,
    Stop,
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoopKind {
    Forever,
    For {
        var: String,
        from: Expr,
        to: Expr,
        step: Option<Expr>,
    },
    Times(Expr),
    While(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LValue {
    Var(String),
    ReturnVal,
    Index {
        name: String,
        indices: Vec<Expr>,
    },
    Slice {
        name: String,
        start: Option<Expr>,
        end: Option<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum OutputItem {
    NewLine,
    Expr {
        expr: Expr,
        width: Option<Expr>,
        precision: Option<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Real(f64),
    String(String),
    Bool(bool),
    Ident(String),
    ReturnVal,
    Index {
        name: String,
        indices: Vec<Expr>,
    },
    Slice {
        name: String,
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}
