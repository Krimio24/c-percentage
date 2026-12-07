use crate::ast::*;
use crate::lexer::{CpError, Tok, TokKind};

const MODS: &[&str] = &["public", "private", "protected", "static", "final"];
const BASE_TYPES: &[&str] = &["int", "float", "double", "text", "bool", "void", "var"];
const KEYWORDS: &[&str] = &[
    "public", "private", "protected", "static", "final",
    "int", "float", "double", "text", "bool", "void", "var",
    "namespace", "class", "numerate", "new", "this", "if", "else",
    "while", "for", "return", "break", "continue", "true", "false", "null", "Class",
];
const ASSIGN_OPS: &[&str] = &["=", "+=", "-=", "*=", "/=", "%=", "^=", "&=", "|=", "<<=", ">>="];

pub struct Parser {
    t: Vec<Tok>,
    p: usize,
}

impl Parser {
    pub fn new(t: Vec<Tok>) -> Self {
        Self { t, p: 0 }
    }

    fn cur(&self) -> &Tok {
        &self.t[self.p]
    }

    fn at_kind(&self, kind: &TokKind) -> bool {
        &self.t[self.p].kind == kind
    }

    fn at_id(&self, val: &str) -> bool {
        self.t[self.p].kind == TokKind::Id && self.t[self.p].text == val
    }

    fn at_op(&self, val: &str) -> bool {
        self.t[self.p].kind == TokKind::Op && self.t[self.p].text == val
    }

    fn eat(&mut self) -> Tok {
        let tok = self.t[self.p].clone();
        self.p += 1;
        tok
    }

    fn eat_id(&mut self, val: Option<&str>) -> Result<Tok, CpError> {
        let tok = self.cur().clone();
        if tok.kind != TokKind::Id {
            return Err(CpError::new(format!("expected identifier, got '{}'", tok.text), Some(tok.line)));
        }
        if let Some(v) = val {
            if tok.text != v {
                return Err(CpError::new(format!("expected '{}', got '{}'", v, tok.text), Some(tok.line)));
            }
        }
        self.p += 1;
        Ok(tok)
    }

    fn eat_op(&mut self, val: &str) -> Result<Tok, CpError> {
        let tok = self.cur().clone();
        if tok.kind != TokKind::Op || tok.text != val {
            return Err(CpError::new(format!("expected '{}', got '{}'", val, tok.text), Some(tok.line)));
        }
        self.p += 1;
        Ok(tok)
    }

    fn maybe_id(&mut self, val: &str) -> bool {
        if self.at_id(val) {
            self.p += 1;
            true
        } else {
            false
        }
    }

    fn maybe_op(&mut self, val: &str) -> bool {
        if self.at_op(val) {
            self.p += 1;
            true
        } else {
            false
        }
    }

    pub fn program(&mut self) -> Result<Vec<TopItem>, CpError> {
        let mut items = Vec::new();
        while !self.at_kind(&TokKind::Eof) {
            items.push(self.top_item()?);
        }
        Ok(items)
    }

    fn top_item(&mut self) -> Result<TopItem, CpError> {
        if self.at_kind(&TokKind::Inc) {
            let tok = self.eat();
            return Ok(TopItem::Inc { name: tok.text, line: tok.line });
        }
        if self.at_kind(&TokKind::RawC) {
            let tok = self.eat();
            return Ok(TopItem::RawC { code: tok.text, line: tok.line });
        }
        if self.at_id("namespace") {
            return self.namespace_decl();
        }
        self.member_or_decl()
    }

    fn namespace_decl(&mut self) -> Result<TopItem, CpError> {
        let line = self.eat_id(Some("namespace"))?.line;
        self.eat_op("(")?;
        let mut parts = vec![self.eat_id(None)?.text];
        while self.maybe_op(".") {
            parts.push(self.eat_id(None)?.text);
        }
        self.eat_op(")")?;
        self.eat_op("{")?;
        let mut items = Vec::new();
        while !self.at_op("}") {
            items.push(self.member_or_decl()?);
        }
        self.eat_op("}")?;
        Ok(TopItem::Ns { parts, items, line })
    }

    fn modifiers(&mut self) -> Vec<String> {
        let mut mods = Vec::new();
        while self.cur().kind == TokKind::Id && MODS.contains(&self.cur().text.as_str()) {
            mods.push(self.eat().text);
        }
        mods
    }

    fn member_or_decl(&mut self) -> Result<TopItem, CpError> {
        if self.at_kind(&TokKind::RawC) {
            let tok = self.eat();
            return Ok(TopItem::RawC { code: tok.text, line: tok.line });
        }
        let mods = self.modifiers();
        if self.at_id("class") {
            return Ok(TopItem::Class(self.class_decl(mods)?));
        }
        if self.at_id("numerate") {
            return Ok(TopItem::Numerate(self.numerate_decl(mods)?));
        }
        let ty = self.type_spec()?;
        let nm = self.eat_id(None)?;
        if self.at_op("(") {
            return Ok(TopItem::Func(self.func_decl(mods, ty, nm.text, nm.line)?));
        }
        let init = if self.maybe_op("=") {
            Some(self.expr()?)
        } else {
            None
        };
        self.eat_op(";")?;
        Ok(TopItem::VarDecl(VarDeclStmt { mods, ty, name: nm.text, init, line: nm.line }))
    }

    fn numerate_decl(&mut self, mods: Vec<String>) -> Result<NumerateDecl, CpError> {
        let line = self.eat_id(Some("numerate"))?.line;
        let name = self.eat_id(None)?.text;
        self.eat_op("{")?;
        let mut entries = Vec::new();
        while !self.at_op("}") {
            let ename = self.eat_id(None)?.text;
            let ev = if self.maybe_op("=") { Some(self.expr()?) } else { None };
            entries.push((ename, ev));
            if !self.maybe_op(",") {
                break;
            }
        }
        self.eat_op("}")?;
        Ok(NumerateDecl { mods, name, entries, line })
    }

    fn class_decl(&mut self, mods: Vec<String>) -> Result<ClassDecl, CpError> {
        let line = self.eat_id(Some("class"))?.line;
        let name = self.eat_id(None)?.text;
        let bparams = if self.at_op("[") { self.param_list("[", "]")? } else { Vec::new() };
        let pparams = if self.at_op("(") { self.param_list("(", ")")? } else { Vec::new() };
        let gparams = if self.at_op("<") { self.generic_params()? } else { Vec::new() };
        self.eat_op("{")?;
        let mut members = Vec::new();
        while !self.at_op("}") {
            members.push(self.member_or_decl()?);
        }
        self.eat_op("}")?;
        Ok(ClassDecl { mods, name, bparams, pparams, gparams, members, line })
    }

    fn generic_params(&mut self) -> Result<Vec<String>, CpError> {
        self.eat_op("<")?;
        let mut out = Vec::new();
        if !self.at_op(">") {
            loop {
                self.maybe_id("Class");
                out.push(self.eat_id(None)?.text);
                if !self.maybe_op(",") {
                    break;
                }
            }
        }
        self.eat_op(">")?;
        Ok(out)
    }

    fn param_list(&mut self, op: &str, cl: &str) -> Result<Vec<Param>, CpError> {
        self.eat_op(op)?;
        let mut out = Vec::new();
        if !self.at_op(cl) {
            loop {
                let ty = self.type_spec()?;
                let name = self.eat_id(None)?.text;
                out.push(Param { ty, name });
                if !self.maybe_op(",") {
                    break;
                }
            }
        }
        self.eat_op(cl)?;
        Ok(out)
    }

    fn arrow_params(&mut self) -> Result<Vec<Param>, CpError> {
        let mut out = Vec::new();
        loop {
            let ty = self.type_spec()?;
            self.eat_op(":")?;
            let name = self.eat_id(None)?.text;
            out.push(Param { ty, name });
            if !self.maybe_op(",") {
                break;
            }
        }
        Ok(out)
    }

    fn func_decl(&mut self, mods: Vec<String>, ret: TypeSpec, name: String, line: usize) -> Result<FuncDecl, CpError> {
        let params = self.param_list("(", ")")?;
        let arrow = if self.maybe_op("->") { self.arrow_params()? } else { Vec::new() };
        let body = self.block()?;
        Ok(FuncDecl { mods, ret, name, params, arrow, body, line })
    }

    fn is_type_start(&mut self) -> bool {
        if self.cur().kind != TokKind::Id {
            return false;
        }
        let v = self.cur().text.as_str();
        if BASE_TYPES.contains(&v) {
            return true;
        }
        if KEYWORDS.contains(&v) {
            return false;
        }
        let save = self.p;
        let ok = self.type_spec().is_ok()
            && self.cur().kind == TokKind::Id
            && !KEYWORDS.contains(&self.cur().text.as_str());
        self.p = save;
        ok
    }

    fn type_spec(&mut self) -> Result<TypeSpec, CpError> {
        let first = self.eat_id(None)?;
        let line = first.line;
        let mut parts = vec![first.text];
        while self.maybe_op(".") {
            parts.push(self.eat_id(None)?.text);
        }
        let base = parts.join(".");
        let mut limits = None;
        if self.at_op("(") {
            self.eat_op("(")?;
            let mut lvec = Vec::new();
            if !self.at_op(")") {
                loop {
                    if self.maybe_id("null") {
                        lvec.push(None);
                    } else {
                        lvec.push(Some(self.expr()?));
                    }
                    if !self.maybe_op(",") {
                        break;
                    }
                }
            }
            self.eat_op(")")?;
            if base == "bool" || !BASE_TYPES.contains(&base.as_str()) {
                return Err(CpError::new(format!("type '{}' does not accept value limits", base), Some(line)));
            }
            limits = Some(lvec);
        }
        let mut arr = None;
        if self.at_op("[") {
            self.eat_op("[")?;
            if self.at_op("]") {
                arr = Some(ArrSize::Unbounded);
            } else {
                arr = Some(ArrSize::Bounded(Box::new(self.expr()?)));
            }
            self.eat_op("]")?;
        }
        let mut gargs = Vec::new();
        if self.at_op("<") {
            let save = self.p;
            self.eat_op("<")?;
            let mut ok = true;
            while !self.at_op(">") {
                match self.type_spec() {
                    Ok(g) => gargs.push(g),
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
                if !self.maybe_op(",") {
                    break;
                }
            }
            if ok && self.maybe_op(">") {
            } else {
                self.p = save;
                gargs.clear();
            }
        }
        Ok(TypeSpec { base, limits, arr, gargs, line })
    }

    fn block(&mut self) -> Result<Block, CpError> {
        let line = self.eat_op("{")?.line;
        let mut stmts = Vec::new();
        while !self.at_op("}") {
            stmts.push(self.stmt()?);
        }
        self.eat_op("}")?;
        Ok(Block { stmts, line })
    }

    fn stmt(&mut self) -> Result<Stmt, CpError> {
        if self.at_kind(&TokKind::RawC) {
            let tok = self.eat();
            return Ok(Stmt::RawC { code: tok.text, line: tok.line });
        }
        if self.at_op("{") {
            return Ok(Stmt::Block(self.block()?));
        }
        if self.at_id("if") {
            return self.if_stmt();
        }
        if self.at_id("while") {
            return self.while_stmt();
        }
        if self.at_id("for") {
            return self.for_stmt();
        }
        if self.at_id("return") {
            let line = self.eat().line;
            let val = if self.at_op(";") { None } else { Some(self.expr()?) };
            self.eat_op(";")?;
            return Ok(Stmt::Return { val, line });
        }
        if self.at_id("break") {
            let line = self.eat().line;
            self.eat_op(";")?;
            return Ok(Stmt::Break(line));
        }
        if self.at_id("continue") {
            let line = self.eat().line;
            self.eat_op(";")?;
            return Ok(Stmt::Continue(line));
        }
        if self.is_type_start() {
            let ty = self.type_spec()?;
            let name = self.eat_id(None)?.text;
            let init = if self.maybe_op("=") { Some(self.expr()?) } else { None };
            self.eat_op(";")?;
            let line = ty.line;
            return Ok(Stmt::VarDecl(VarDeclStmt { mods: Vec::new(), ty, name, init, line }));
        }
        let e = self.expr()?;
        let line = e.line;
        self.eat_op(";")?;
        Ok(Stmt::Expr(e, line))
    }

    fn if_stmt(&mut self) -> Result<Stmt, CpError> {
        let line = self.eat_id(Some("if"))?.line;
        self.eat_op("(")?;
        let cond = self.expr()?;
        self.eat_op(")")?;
        let then_b = Box::new(self.stmt()?);
        let else_b = if self.maybe_id("else") { Some(Box::new(self.stmt()?)) } else { None };
        Ok(Stmt::If { cond, then_b, else_b, line })
    }

    fn while_stmt(&mut self) -> Result<Stmt, CpError> {
        let line = self.eat_id(Some("while"))?.line;
        self.eat_op("(")?;
        let cond = self.expr()?;
        self.eat_op(")")?;
        let body = Box::new(self.stmt()?);
        Ok(Stmt::While { cond, body, line })
    }

    fn for_stmt(&mut self) -> Result<Stmt, CpError> {
        let line = self.eat_id(Some("for"))?.line;
        self.eat_op("(")?;
        let init = if self.is_type_start() {
            let ty = self.type_spec()?;
            let nm = self.eat_id(None)?.text;
            if self.maybe_op(":") {
                let it = self.expr()?;
                self.eat_op(")")?;
                let body = Box::new(self.stmt()?);
                return Ok(Stmt::ForEach { ty, name: nm, it, body, line });
            }
            let init_e = if self.maybe_op("=") { Some(self.expr()?) } else { None };
            self.eat_op(";")?;
            let vline = ty.line;
            Some(Box::new(Stmt::VarDecl(VarDeclStmt { mods: Vec::new(), ty, name: nm, init: init_e, line: vline })))
        } else if self.at_op(";") {
            self.eat_op(";")?;
            None
        } else {
            let e = self.expr()?;
            let eline = e.line;
            self.eat_op(";")?;
            Some(Box::new(Stmt::Expr(e, eline)))
        };
        let cond = if self.at_op(";") { None } else { Some(self.expr()?) };
        self.eat_op(";")?;
        let step = if self.at_op(")") { None } else { Some(self.expr()?) };
        self.eat_op(")")?;
        let body = Box::new(self.stmt()?);
        Ok(Stmt::For { init, cond, step, body, line })
    }

    pub fn expr(&mut self) -> Result<Expr, CpError> {
        self.assign()
    }

    fn assign(&mut self) -> Result<Expr, CpError> {
        let left = self.ternary()?;
        if self.cur().kind == TokKind::Op && ASSIGN_OPS.contains(&self.cur().text.as_str()) {
            let op = self.eat().text;
            let right = self.assign()?;
            let line = left.line;
            return Ok(Expr {
                kind: ExprKind::Assign { op, left: Box::new(left), right: Box::new(right) },
                line,
            });
        }
        Ok(left)
    }

    fn ternary(&mut self) -> Result<Expr, CpError> {
        let c = self.lor()?;
        if self.maybe_op("?") {
            let t = self.expr()?;
            self.eat_op(":")?;
            let f = self.ternary()?;
            let line = c.line;
            return Ok(Expr {
                kind: ExprKind::Ternary { c: Box::new(c), t: Box::new(t), f: Box::new(f) },
                line,
            });
        }
        Ok(c)
    }

    fn lor(&mut self) -> Result<Expr, CpError> {
        let mut e = self.land()?;
        while self.maybe_op("||") {
            let r = self.land()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op: "||".into(), l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn land(&mut self) -> Result<Expr, CpError> {
        let mut e = self.bor()?;
        while self.maybe_op("&&") {
            let r = self.bor()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op: "&&".into(), l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn bor(&mut self) -> Result<Expr, CpError> {
        let mut e = self.bxor()?;
        while self.maybe_op("|") {
            let r = self.bxor()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op: "|".into(), l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn bxor(&mut self) -> Result<Expr, CpError> {
        let mut e = self.band()?;
        while self.maybe_op("^") {
            let r = self.band()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op: "^".into(), l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn band(&mut self) -> Result<Expr, CpError> {
        let mut e = self.eq()?;
        while self.maybe_op("&") {
            let r = self.eq()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op: "&".into(), l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn eq(&mut self) -> Result<Expr, CpError> {
        let mut e = self.rel()?;
        while self.cur().kind == TokKind::Op && (self.cur().text == "==" || self.cur().text == "!=") {
            let op = self.eat().text;
            let r = self.rel()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op, l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn rel(&mut self) -> Result<Expr, CpError> {
        let mut e = self.shift()?;
        while self.cur().kind == TokKind::Op && matches!(self.cur().text.as_str(), "<" | ">" | "<=" | ">=") {
            let op = self.eat().text;
            let r = self.shift()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op, l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn shift(&mut self) -> Result<Expr, CpError> {
        let mut e = self.add()?;
        while self.cur().kind == TokKind::Op && (self.cur().text == "<<" || self.cur().text == ">>") {
            let op = self.eat().text;
            let r = self.add()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op, l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn add(&mut self) -> Result<Expr, CpError> {
        let mut e = self.mul()?;
        while self.cur().kind == TokKind::Op && (self.cur().text == "+" || self.cur().text == "-") {
            let op = self.eat().text;
            let r = self.mul()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op, l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn mul(&mut self) -> Result<Expr, CpError> {
        let mut e = self.unary()?;
        while self.cur().kind == TokKind::Op && matches!(self.cur().text.as_str(), "*" | "/" | "%") {
            let op = self.eat().text;
            let r = self.unary()?;
            let line = e.line;
            e = Expr { kind: ExprKind::Binary { op, l: Box::new(e), r: Box::new(r) }, line };
        }
        Ok(e)
    }

    fn unary(&mut self) -> Result<Expr, CpError> {
        if self.cur().kind == TokKind::Op && matches!(self.cur().text.as_str(), "!" | "-" | "+" | "~" | "++" | "--" | "&" | "*") {
            let tok = self.eat();
            let e = self.unary()?;
            return Ok(Expr { kind: ExprKind::Unary { op: tok.text, e: Box::new(e) }, line: tok.line });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, CpError> {
        let mut e = self.primary()?;
        loop {
            if self.maybe_op(".") {
                let nm = self.eat_id(None)?.text;
                let line = e.line;
                e = Expr { kind: ExprKind::Attr { obj: Box::new(e), name: nm }, line };
            } else if self.at_op("(") {
                let args = self.arg_list("(", ")")?;
                let line = e.line;
                e = Expr { kind: ExprKind::Call { fn_expr: Box::new(e), args }, line };
            } else if self.at_op("[") {
                self.eat_op("[")?;
                let idx = self.expr()?;
                self.eat_op("]")?;
                let line = e.line;
                e = Expr { kind: ExprKind::Index { obj: Box::new(e), idx: Box::new(idx) }, line };
            } else if self.maybe_op("->") {
                let data = self.arg_list("[", "]")?;
                let trig = if self.maybe_op(".") {
                    let nm = self.eat_id(None)?.text;
                    self.eat_op("(")?;
                    self.eat_op(")")?;
                    Some(nm)
                } else {
                    None
                };
                let line = e.line;
                e = Expr { kind: ExprKind::Arrow { target: Box::new(e), data, trig }, line };
            } else if self.cur().kind == TokKind::Op && (self.cur().text == "++" || self.cur().text == "--") {
                let op = self.eat().text;
                let line = e.line;
                e = Expr { kind: ExprKind::Post { op, e: Box::new(e) }, line };
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn arg_list(&mut self, op: &str, cl: &str) -> Result<Vec<Expr>, CpError> {
        self.eat_op(op)?;
        let mut out = Vec::new();
        if !self.at_op(cl) {
            loop {
                out.push(self.expr()?);
                if !self.maybe_op(",") {
                    break;
                }
            }
        }
        self.eat_op(cl)?;
        Ok(out)
    }

    fn primary(&mut self) -> Result<Expr, CpError> {
        let tok = self.cur().clone();
        match tok.kind {
            TokKind::NumInt(v) => {
                self.eat();
                Ok(Expr { kind: ExprKind::NumInt(v), line: tok.line })
            }
            TokKind::NumFloat(v) => {
                self.eat();
                Ok(Expr { kind: ExprKind::NumFloat(v), line: tok.line })
            }
            TokKind::Str => {
                self.eat();
                Ok(Expr { kind: ExprKind::Str(tok.text), line: tok.line })
            }
            TokKind::IStr => {
                self.eat();
                Ok(Expr { kind: ExprKind::IStr(tok.text), line: tok.line })
            }
            TokKind::CExpr => {
                self.eat();
                Ok(Expr { kind: ExprKind::CExpr(tok.text), line: tok.line })
            }
            TokKind::Id => match tok.text.as_str() {
                "true" => { self.eat(); Ok(Expr { kind: ExprKind::Bool(true), line: tok.line }) }
                "false" => { self.eat(); Ok(Expr { kind: ExprKind::Bool(false), line: tok.line }) }
                "null" => { self.eat(); Ok(Expr { kind: ExprKind::Null, line: tok.line }) }
                "this" => { self.eat(); Ok(Expr { kind: ExprKind::This, line: tok.line }) }
                "new" => self.new_expr(),
                _ => { self.eat(); Ok(Expr { kind: ExprKind::Id(tok.text), line: tok.line }) }
            },
            TokKind::Op if tok.text == "[" => {
                let items = self.arg_list("[", "]")?;
                Ok(Expr { kind: ExprKind::List(items), line: tok.line })
            }
            TokKind::Op if tok.text == "(" => {
                if self.p + 2 < self.t.len() && self.t[self.p + 1].text == ")" && self.t[self.p + 2].text == "{" {
                    self.eat_op("(")?;
                    self.eat_op(")")?;
                    let body = self.block()?;
                    return Ok(Expr { kind: ExprKind::Lambda(body), line: tok.line });
                }
                self.eat_op("(")?;
                let e = self.expr()?;
                self.eat_op(")")?;
                Ok(e)
            }
            _ => Err(CpError::new(format!("unexpected token '{}'", tok.text), Some(tok.line))),
        }
    }

    fn new_expr(&mut self) -> Result<Expr, CpError> {
        let line = self.eat_id(Some("new"))?.line;
        let mut parts = vec![self.eat_id(None)?.text];
        while self.maybe_op(".") {
            parts.push(self.eat_id(None)?.text);
        }
        let name = parts.join(".");
        let bargs = if self.at_op("[") { self.arg_list("[", "]")? } else { Vec::new() };
        let pargs = if self.at_op("(") { self.arg_list("(", ")")? } else { Vec::new() };
        let mut gargs = Vec::new();
        if self.at_op("<") {
            self.eat_op("<")?;
            if !self.at_op(">") {
                loop {
                    gargs.push(self.type_spec()?);
                    if !self.maybe_op(",") {
                        break;
                    }
                }
            }
            self.eat_op(">")?;
        }
        Ok(Expr { kind: ExprKind::New { name, bargs, pargs, gargs }, line })
    }
}
