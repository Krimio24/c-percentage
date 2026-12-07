#[derive(Clone, Debug)]
pub struct TypeSpec {
    pub base: String,
    pub limits: Option<Vec<Option<Expr>>>,
    pub arr: Option<ArrSize>,
    pub gargs: Vec<TypeSpec>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum ArrSize {
    Unbounded,
    Bounded(Box<Expr>),
}

#[derive(Clone, Debug)]
pub struct Param {
    pub ty: TypeSpec,
    pub name: String,
}

#[derive(Clone, Debug)]
pub enum TopItem {
    Inc { name: String, line: usize },
    RawC { code: String, line: usize },
    Ns { parts: Vec<String>, items: Vec<TopItem>, line: usize },
    Class(ClassDecl),
    Numerate(NumerateDecl),
    Func(FuncDecl),
    VarDecl(VarDeclStmt),
}

#[derive(Clone, Debug)]
pub struct NumerateDecl {
    pub mods: Vec<String>,
    pub name: String,
    pub entries: Vec<(String, Option<Expr>)>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct ClassDecl {
    pub mods: Vec<String>,
    pub name: String,
    pub bparams: Vec<Param>,
    pub pparams: Vec<Param>,
    pub gparams: Vec<String>,
    pub members: Vec<TopItem>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct FuncDecl {
    pub mods: Vec<String>,
    pub ret: TypeSpec,
    pub name: String,
    pub params: Vec<Param>,
    pub arrow: Vec<Param>,
    pub body: Block,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct VarDeclStmt {
    pub mods: Vec<String>,
    pub ty: TypeSpec,
    pub name: String,
    pub init: Option<Expr>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    RawC { code: String, line: usize },
    Block(Block),
    VarDecl(VarDeclStmt),
    Expr(Expr, usize),
    If { cond: Expr, then_b: Box<Stmt>, else_b: Option<Box<Stmt>>, line: usize },
    While { cond: Expr, body: Box<Stmt>, line: usize },
    For { init: Option<Box<Stmt>>, cond: Option<Expr>, step: Option<Expr>, body: Box<Stmt>, line: usize },
    ForEach { ty: TypeSpec, name: String, it: Expr, body: Box<Stmt>, line: usize },
    Return { val: Option<Expr>, line: usize },
    Break(usize),
    Continue(usize),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    NumInt(i64),
    NumFloat(f64),
    Bool(bool),
    Null,
    This,
    Str(String),
    IStr(String),
    CExpr(String),
    Id(String),
    List(Vec<Expr>),
    Lambda(Block),
    New { name: String, bargs: Vec<Expr>, pargs: Vec<Expr>, gargs: Vec<TypeSpec> },
    Attr { obj: Box<Expr>, name: String },
    Call { fn_expr: Box<Expr>, args: Vec<Expr> },
    Index { obj: Box<Expr>, idx: Box<Expr> },
    Arrow { target: Box<Expr>, data: Vec<Expr>, trig: Option<String> },
    Unary { op: String, e: Box<Expr> },
    Post { op: String, e: Box<Expr> },
    Binary { op: String, l: Box<Expr>, r: Box<Expr> },
    Assign { op: String, left: Box<Expr>, right: Box<Expr> },
    Ternary { c: Box<Expr>, t: Box<Expr>, f: Box<Expr> },
}
