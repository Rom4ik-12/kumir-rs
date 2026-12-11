use crate::ast::*;
use crate::stdlib::call_stdlib;
use crate::token::BaseType;
use crate::value::{KumirArray, Value};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error, Clone)]
pub enum RuntimeError {
    #[error("Ошибка выполнения (строка {line}): {message}")]
    Error { line: usize, message: String },
    #[error("Выполнение прервано пользователем")]
    Stopped,
}

impl RuntimeError {
    pub fn at(line: usize, message: impl Into<String>) -> Self {
        Self::Error {
            line,
            message: message.into(),
        }
    }
}

pub trait IoHost {
    fn write(&mut self, text: &str);
    fn read_line(&mut self) -> Option<String>;
}

pub trait ActorHost {
    fn use_module(&mut self, name: &str) -> Result<(), String>;
    fn has_method(&self, name: &str) -> bool;
    fn call_method(&mut self, name: &str, args: &mut [Value]) -> Result<Value, String>;
}

pub trait ExecHook {
    fn before_stmt(&mut self, line: usize) -> Result<(), RuntimeError>;
}

pub struct NoopHook;
impl ExecHook for NoopHook {
    fn before_stmt(&mut self, _line: usize) -> Result<(), RuntimeError> {
        Ok(())
    }
}

pub struct NoopActors;
impl ActorHost for NoopActors {
    fn use_module(&mut self, name: &str) -> Result<(), String> {
        Err(format!("Исполнитель '{name}' не подключён"))
    }
    fn has_method(&self, _name: &str) -> bool {
        false
    }
    fn call_method(&mut self, name: &str, _args: &mut [Value]) -> Result<Value, String> {
        Err(format!("Неизвестный алгоритм '{name}'"))
    }
}

pub struct StdIoHost {
    input_buffer: Vec<String>,
}

impl StdIoHost {
    pub fn new() -> Self {
        Self {
            input_buffer: Vec::new(),
        }
    }
}

impl Default for StdIoHost {
    fn default() -> Self {
        Self::new()
    }
}

impl IoHost for StdIoHost {
    fn write(&mut self, text: &str) {
        print!("{text}");
    }

    fn read_line(&mut self) -> Option<String> {
        let mut buf = String::new();
        std::io::stdin().read_line(&mut buf).ok()?;
        let _ = &self.input_buffer;
        Some(buf)
    }
}

#[derive(Debug, Clone)]
struct VarSlot {
    var_type: VarType,
    value: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    None,
    Exit,
}

const MAX_CALL_DEPTH: usize = 512;

pub struct Interpreter<'a> {
    program: &'a Program,
    algorithms: HashMap<String, &'a Algorithm>,
    globals: HashMap<String, VarSlot>,
    frames: Vec<HashMap<String, VarSlot>>,
    return_vals: Vec<Option<VarSlot>>,
    input_tokens: Vec<String>,
    io: &'a mut dyn IoHost,
    actors: &'a mut dyn ActorHost,
    hook: &'a mut dyn ExecHook,
}

impl<'a> Interpreter<'a> {
    pub fn new(
        program: &'a Program,
        io: &'a mut dyn IoHost,
        actors: &'a mut dyn ActorHost,
        hook: &'a mut dyn ExecHook,
    ) -> Self {
        let mut algorithms = HashMap::new();
        for alg in &program.algorithms {
            algorithms.insert(alg.name.clone(), alg);
        }
        Self {
            program,
            algorithms,
            globals: HashMap::new(),
            frames: Vec::new(),
            return_vals: Vec::new(),
            input_tokens: Vec::new(),
            io,
            actors,
            hook,
        }
    }

    pub fn run(&mut self) -> Result<(), RuntimeError> {
        for u in &self.program.uses {
            self.actors
                .use_module(&u.name)
                .map_err(|m| RuntimeError::at(u.span.line, m))?;
        }

        // Initialize globals
        for decl in &self.program.globals {
            let slot = self.init_var_slot(decl, decl.span.line)?;
            self.globals.insert(decl.name.clone(), slot);
        }

        let main_alg = self
            .program
            .algorithms
            .first()
            .ok_or_else(|| RuntimeError::at(1, "В программе нет ни одного алгоритма"))?;

        if !main_alg.params.is_empty() {
            return Err(RuntimeError::at(
                main_alg.span.line,
                "Главный алгоритм не должен иметь параметров",
            ));
        }

        self.exec_algorithm(main_alg, &mut Vec::new())?;
        Ok(())
    }

    fn init_var_slot(&mut self, decl: &VarDeclItem, line: usize) -> Result<VarSlot, RuntimeError> {
        let value = if decl.var_type.is_array {
            let mut bounds = Vec::with_capacity(decl.bounds.len());
            for (low_e, high_e) in &decl.bounds {
                let low = self.eval_expr(low_e)?.as_int().map_err(|m| RuntimeError::at(line, m))?;
                let high = self.eval_expr(high_e)?.as_int().map_err(|m| RuntimeError::at(line, m))?;
                bounds.push((low, high));
            }
            let arr = KumirArray::new(decl.var_type.base, bounds)
                .map_err(|m| RuntimeError::at(line, m))?;
            Value::Array(arr)
        } else if let Some(init_expr) = &decl.init {
            let v = self.eval_expr(init_expr)?;
            v.convert_to(decl.var_type.base)
                .map_err(|m| RuntimeError::at(line, m))?
        } else {
            Value::default_for(decl.var_type.base)
        };

        Ok(VarSlot {
            var_type: decl.var_type.clone(),
            value,
        })
    }

    fn get_var(&self, name: &str) -> Option<&VarSlot> {
        if let Some(frame) = self.frames.last() {
            if let Some(slot) = frame.get(name) {
                return Some(slot);
            }
        }
        self.globals.get(name)
    }

    fn get_var_mut(&mut self, name: &str) -> Option<&mut VarSlot> {
        if let Some(frame) = self.frames.last_mut() {
            if let Some(slot) = frame.get_mut(name) {
                return Some(slot);
            }
        }
        self.globals.get_mut(name)
    }

    fn exec_algorithm(
        &mut self,
        alg: &'a Algorithm,
        args: &mut [Value],
    ) -> Result<Value, RuntimeError> {
        if self.frames.len() >= MAX_CALL_DEPTH {
            return Err(RuntimeError::at(
                alg.span.line,
                "Превышена максимальная глубина рекурсии",
            ));
        }

        if args.len() != alg.params.len() {
            return Err(RuntimeError::at(
                alg.span.line,
                format!(
                    "Алгоритм '{}' ожидает {} параметров, передано {}",
                    alg.name,
                    alg.params.len(),
                    args.len()
                ),
            ));
        }

        let mut frame = HashMap::new();
        for (param, arg_val) in alg.params.iter().zip(args.iter()) {
            let val = match param.mode {
                ParamMode::Arg | ParamMode::ArgRes => {
                    if param.var_type.is_array {
                        arg_val.clone()
                    } else {
                        arg_val
                            .convert_to(param.var_type.base)
                            .map_err(|m| RuntimeError::at(param.span.line, m))?
                    }
                }
                ParamMode::Res => {
                    if param.var_type.is_array {
                        arg_val.clone()
                    } else {
                        Value::default_for(param.var_type.base)
                    }
                }
            };
            frame.insert(
                param.name.clone(),
                VarSlot {
                    var_type: param.var_type.clone(),
                    value: val,
                },
            );
        }

        let ret_slot = alg.return_type.as_ref().map(|vt| VarSlot {
            var_type: vt.clone(),
            value: Value::default_for(vt.base),
        });

        self.frames.push(frame);
        self.return_vals.push(ret_slot);

        // Pre-conditions (`дано`)
        for pre in &alg.pre_conditions {
            let ok = self
                .eval_expr(pre)?
                .as_bool()
                .map_err(|m| RuntimeError::at(pre.span.line, m))?;
            if !ok {
                self.frames.pop();
                self.return_vals.pop();
                return Err(RuntimeError::at(
                    pre.span.line,
                    format!("Нарушено предусловие (дано) в алгоритме '{}'", alg.name),
                ));
            }
        }

        let _flow = self.exec_block(&alg.body)?;

        // Post-conditions (`надо`)
        for post in &alg.post_conditions {
            let ok = self
                .eval_expr(post)?
                .as_bool()
                .map_err(|m| RuntimeError::at(post.span.line, m))?;
            if !ok {
                self.frames.pop();
                self.return_vals.pop();
                return Err(RuntimeError::at(
                    post.span.line,
                    format!("Нарушено постусловие (надо) в алгоритме '{}'", alg.name),
                ));
            }
        }

        let finished_frame = self.frames.pop().unwrap();
        let finished_ret = self.return_vals.pop().flatten();

        // Write back `рез` and `арг рез` parameters
        for (i, param) in alg.params.iter().enumerate() {
            if matches!(param.mode, ParamMode::Res | ParamMode::ArgRes) {
                if let Some(slot) = finished_frame.get(&param.name) {
                    args[i] = slot.value.clone();
                }
            }
        }

        Ok(finished_ret.map(|s| s.value).unwrap_or(Value::Void))
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, RuntimeError> {
        for stmt in stmts {
            let flow = self.exec_stmt(stmt)?;
            if flow != Flow::None {
                return Ok(flow);
            }
        }
        Ok(Flow::None)
    }

    fn exec_stmt(&mut self, stmt: &Stmt) -> Result<Flow, RuntimeError> {
        self.hook.before_stmt(stmt.span.line)?;
        let line = stmt.span.line;

        match &stmt.kind {
            StmtKind::VarDecl(decls) => {
                for decl in decls {
                    let slot = self.init_var_slot(decl, decl.span.line)?;
                    if let Some(frame) = self.frames.last_mut() {
                        frame.insert(decl.name.clone(), slot);
                    } else {
                        self.globals.insert(decl.name.clone(), slot);
                    }
                }
                Ok(Flow::None)
            }
            StmtKind::Assign { target, value } => {
                let val = self.eval_expr(value)?;
                self.assign_lvalue(target, val, line)?;
                Ok(Flow::None)
            }
            StmtKind::If {
                cond,
                then_body,
                else_body,
            } => {
                let ok = self
                    .eval_expr(cond)?
                    .as_bool()
                    .map_err(|m| RuntimeError::at(line, m))?;
                if ok {
                    self.exec_block(then_body)
                } else {
                    self.exec_block(else_body)
                }
            }
            StmtKind::Switch { cases, else_body } => {
                for (cond, body) in cases {
                    let ok = self
                        .eval_expr(cond)?
                        .as_bool()
                        .map_err(|m| RuntimeError::at(cond.span.line, m))?;
                    if ok {
                        return self.exec_block(body);
                    }
                }
                self.exec_block(else_body)
            }
            StmtKind::Loop {
                kind,
                body,
                post_cond,
            } => self.exec_loop(kind, body, post_cond.as_ref(), line),
            StmtKind::Exit => Ok(Flow::Exit),
            StmtKind::Pause => Ok(Flow::None),
            StmtKind::Stop => Err(RuntimeError::Stopped),
            StmtKind::Assert(cond) => {
                let ok = self
                    .eval_expr(cond)?
                    .as_bool()
                    .map_err(|m| RuntimeError::at(line, m))?;
                if !ok {
                    return Err(RuntimeError::at(line, "Утверждение (утв) ложно"));
                }
                Ok(Flow::None)
            }
            StmtKind::Input(targets) => {
                for target in targets {
                    let raw = self.next_input_token(line)?;
                    let base = self.lvalue_base_type(target, line)?;
                    let val = parse_input_value(&raw, base)
                        .map_err(|m| RuntimeError::at(line, m))?;
                    self.assign_lvalue(target, val, line)?;
                }
                Ok(Flow::None)
            }
            StmtKind::Output(items) => {
                for item in items {
                    match item {
                        OutputItem::NewLine => self.io.write("\n"),
                        OutputItem::Expr {
                            expr,
                            width,
                            precision,
                        } => {
                            let val = self.eval_expr(expr)?;
                            let w = match width {
                                Some(we) => Some(
                                    self.eval_expr(we)?
                                        .as_int()
                                        .map_err(|m| RuntimeError::at(line, m))?,
                                ),
                                None => None,
                            };
                            let p = match precision {
                                Some(pe) => Some(
                                    self.eval_expr(pe)?
                                        .as_int()
                                        .map_err(|m| RuntimeError::at(line, m))?,
                                ),
                                None => None,
                            };
                            self.io.write(&format_output(&val, w, p));
                        }
                    }
                }
                Ok(Flow::None)
            }
            StmtKind::Call { name, args } => {
                self.call_func(name, args, line)?;
                Ok(Flow::None)
            }
        }
    }

    fn exec_loop(
        &mut self,
        kind: &LoopKind,
        body: &[Stmt],
        post_cond: Option<&Expr>,
        line: usize,
    ) -> Result<Flow, RuntimeError> {
        match kind {
            LoopKind::Forever => loop {
                self.hook.before_stmt(line)?;
                if self.exec_block(body)? == Flow::Exit {
                    break;
                }
                if let Some(pc) = post_cond {
                    let stop = self
                        .eval_expr(pc)?
                        .as_bool()
                        .map_err(|m| RuntimeError::at(pc.span.line, m))?;
                    if stop {
                        break;
                    }
                }
            },
            LoopKind::Times(count_expr) => {
                let count = self
                    .eval_expr(count_expr)?
                    .as_int()
                    .map_err(|m| RuntimeError::at(line, m))?;
                for _ in 0..count {
                    self.hook.before_stmt(line)?;
                    if self.exec_block(body)? == Flow::Exit {
                        break;
                    }
                    if let Some(pc) = post_cond {
                        let stop = self
                            .eval_expr(pc)?
                            .as_bool()
                            .map_err(|m| RuntimeError::at(pc.span.line, m))?;
                        if stop {
                            break;
                        }
                    }
                }
            }
            LoopKind::While(cond_expr) => {
                loop {
                    self.hook.before_stmt(line)?;
                    let cond = self
                        .eval_expr(cond_expr)?
                        .as_bool()
                        .map_err(|m| RuntimeError::at(cond_expr.span.line, m))?;
                    if !cond {
                        break;
                    }
                    if self.exec_block(body)? == Flow::Exit {
                        break;
                    }
                    if let Some(pc) = post_cond {
                        let stop = self
                            .eval_expr(pc)?
                            .as_bool()
                            .map_err(|m| RuntimeError::at(pc.span.line, m))?;
                        if stop {
                            break;
                        }
                    }
                }
            }
            LoopKind::For {
                var,
                from,
                to,
                step,
            } => {
                let start = self
                    .eval_expr(from)?
                    .as_int()
                    .map_err(|m| RuntimeError::at(line, m))?;
                let end = self
                    .eval_expr(to)?
                    .as_int()
                    .map_err(|m| RuntimeError::at(line, m))?;
                let step_val = match step {
                    Some(se) => self
                        .eval_expr(se)?
                        .as_int()
                        .map_err(|m| RuntimeError::at(line, m))?,
                    None => 1,
                };
                if step_val == 0 {
                    return Err(RuntimeError::at(line, "Шаг цикла 'для' не может быть равен 0"));
                }

                let mut i = start;
                loop {
                    if (step_val > 0 && i > end) || (step_val < 0 && i < end) {
                        break;
                    }
                    self.hook.before_stmt(line)?;
                    self.assign_lvalue(&LValue::Var(var.clone()), Value::Int(i), line)?;
                    if self.exec_block(body)? == Flow::Exit {
                        break;
                    }
                    if let Some(pc) = post_cond {
                        let stop = self
                            .eval_expr(pc)?
                            .as_bool()
                            .map_err(|m| RuntimeError::at(pc.span.line, m))?;
                        if stop {
                            break;
                        }
                    }
                    i += step_val;
                }
            }
        }
        Ok(Flow::None)
    }

    fn next_input_token(&mut self, line: usize) -> Result<String, RuntimeError> {
        while self.input_tokens.is_empty() {
            let line_str = self
                .io
                .read_line()
                .ok_or_else(|| RuntimeError::at(line, "Неожиданный конец ввода"))?;
            let tokens: Vec<String> = line_str
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect();
            self.input_tokens = tokens;
            if self.input_tokens.is_empty() {
                continue;
            }
        }
        Ok(self.input_tokens.remove(0))
    }

    fn lvalue_base_type(&self, target: &LValue, line: usize) -> Result<BaseType, RuntimeError> {
        match target {
            LValue::Var(name) | LValue::Index { name, .. } | LValue::Slice { name, .. } => {
                let slot = self.get_var(name).ok_or_else(|| {
                    RuntimeError::at(line, format!("Необъявленная переменная '{name}'"))
                })?;
                if matches!(target, LValue::Index { .. }) && slot.var_type.base == BaseType::String && !slot.var_type.is_array {
                    Ok(BaseType::Char)
                } else {
                    Ok(slot.var_type.base)
                }
            }
            LValue::ReturnVal => {
                let slot = self
                    .return_vals
                    .last()
                    .and_then(|s| s.as_ref())
                    .ok_or_else(|| RuntimeError::at(line, "'знач' допустимо только в функции"))?;
                Ok(slot.var_type.base)
            }
        }
    }

    fn assign_lvalue(
        &mut self,
        target: &LValue,
        val: Value,
        line: usize,
    ) -> Result<(), RuntimeError> {
        match target {
            LValue::ReturnVal => {
                let slot = self
                    .return_vals
                    .last_mut()
                    .and_then(|s| s.as_mut())
                    .ok_or_else(|| RuntimeError::at(line, "'знач' допустимо только в алгоритме-функции"))?;
                let converted = val
                    .convert_to(slot.var_type.base)
                    .map_err(|m| RuntimeError::at(line, m))?;
                slot.value = converted;
                Ok(())
            }
            LValue::Var(name) => {
                let slot = self.get_var_mut(name).ok_or_else(|| {
                    RuntimeError::at(line, format!("Необъявленная переменная '{name}'"))
                })?;
                if slot.var_type.is_array {
                    slot.value = val;
                } else {
                    slot.value = val
                        .convert_to(slot.var_type.base)
                        .map_err(|m| RuntimeError::at(line, m))?;
                }
                Ok(())
            }
            LValue::Index { name, indices } => {
                let mut idxs = Vec::with_capacity(indices.len());
                for ie in indices {
                    idxs.push(
                        self.eval_expr(ie)?
                            .as_int()
                            .map_err(|m| RuntimeError::at(line, m))?,
                    );
                }
                let slot = self.get_var_mut(name).ok_or_else(|| {
                    RuntimeError::at(line, format!("Необъявленная переменная '{name}'"))
                })?;
                match &mut slot.value {
                    Value::Array(arr) => {
                        let flat = arr
                            .flat_index(&idxs)
                            .map_err(|m| RuntimeError::at(line, m))?;
                        let converted = val
                            .convert_to(arr.base)
                            .map_err(|m| RuntimeError::at(line, m))?;
                        arr.data[flat] = converted;
                        Ok(())
                    }
                    Value::String(s) => {
                        if idxs.len() != 1 {
                            return Err(RuntimeError::at(line, "Строка индексируется одним индексом"));
                        }
                        let i = idxs[0];
                        let mut chars: Vec<char> = s.chars().collect();
                        if i < 1 || (i as usize) > chars.len() {
                            return Err(RuntimeError::at(
                                line,
                                format!("Индекс {i} вне границ строки [1:{}]", chars.len()),
                            ));
                        }
                        let ch_val = val
                            .convert_to(BaseType::Char)
                            .map_err(|m| RuntimeError::at(line, m))?;
                        if let Value::Char(c) = ch_val {
                            chars[(i - 1) as usize] = c;
                            *s = chars.into_iter().collect();
                        }
                        Ok(())
                    }
                    _ => Err(RuntimeError::at(
                        line,
                        format!("Переменная '{name}' не является таблицей или строкой"),
                    )),
                }
            }
            LValue::Slice { name, start, end } => {
                let s_idx = match start {
                    Some(e) => Some(self.eval_expr(e)?.as_int().map_err(|m| RuntimeError::at(line, m))?),
                    None => None,
                };
                let e_idx = match end {
                    Some(e) => Some(self.eval_expr(e)?.as_int().map_err(|m| RuntimeError::at(line, m))?),
                    None => None,
                };
                let repl = val.as_string().map_err(|m| RuntimeError::at(line, m))?;
                let slot = self.get_var_mut(name).ok_or_else(|| {
                    RuntimeError::at(line, format!("Необъявленная переменная '{name}'"))
                })?;
                let Value::String(s) = &mut slot.value else {
                    return Err(RuntimeError::at(line, "Срез применим только к строкам"));
                };
                let chars: Vec<char> = s.chars().collect();
                let lo = s_idx.unwrap_or(1).max(1) as usize - 1;
                let hi = e_idx.unwrap_or(chars.len() as i64).min(chars.len() as i64).max(0) as usize;
                let lo = lo.min(chars.len());
                let hi = hi.max(lo).min(chars.len());
                let mut out = String::new();
                out.extend(&chars[..lo]);
                out.push_str(&repl);
                out.extend(&chars[hi..]);
                *s = out;
                Ok(())
            }
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        let line = expr.span.line;
        match &expr.kind {
            ExprKind::Int(i) => Ok(Value::Int(*i)),
            ExprKind::Real(r) => Ok(Value::Real(*r)),
            ExprKind::String(s) => Ok(Value::String(s.clone())),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::ReturnVal => {
                let slot = self
                    .return_vals
                    .last()
                    .and_then(|s| s.as_ref())
                    .ok_or_else(|| RuntimeError::at(line, "'знач' допустимо только в функции"))?;
                Ok(slot.value.clone())
            }
            ExprKind::Ident(name) => {
                if let Some(slot) = self.get_var(name) {
                    return Ok(slot.value.clone());
                }
                // Zero-arg function / stdlib / actor call
                if self.algorithms.contains_key(name)
                    || self.actors.has_method(name)
                    || call_stdlib(name, &mut []).is_some()
                {
                    return self.call_func(name, &[], line);
                }
                Err(RuntimeError::at(
                    line,
                    format!("Необъявленная переменная или алгоритм '{name}'"),
                ))
            }
            ExprKind::Index { name, indices } => {
                let mut idxs = Vec::with_capacity(indices.len());
                for ie in indices {
                    idxs.push(
                        self.eval_expr(ie)?
                            .as_int()
                            .map_err(|m| RuntimeError::at(line, m))?,
                    );
                }
                let slot = self.get_var(name).ok_or_else(|| {
                    RuntimeError::at(line, format!("Необъявленная переменная '{name}'"))
                })?;
                match &slot.value {
                    Value::Array(arr) => {
                        let flat = arr
                            .flat_index(&idxs)
                            .map_err(|m| RuntimeError::at(line, m))?;
                        Ok(arr.data[flat].clone())
                    }
                    Value::String(s) => {
                        if idxs.len() != 1 {
                            return Err(RuntimeError::at(line, "Строка индексируется одним индексом"));
                        }
                        let i = idxs[0];
                        let chars: Vec<char> = s.chars().collect();
                        if i < 1 || (i as usize) > chars.len() {
                            return Err(RuntimeError::at(
                                line,
                                format!("Индекс {i} вне границ строки [1:{}]", chars.len()),
                            ));
                        }
                        Ok(Value::Char(chars[(i - 1) as usize]))
                    }
                    _ => Err(RuntimeError::at(
                        line,
                        format!("'{name}' не является таблицей или строкой"),
                    )),
                }
            }
            ExprKind::Slice { name, start, end } => {
                let s_idx = match start {
                    Some(e) => Some(self.eval_expr(e)?.as_int().map_err(|m| RuntimeError::at(line, m))?),
                    None => None,
                };
                let e_idx = match end {
                    Some(e) => Some(self.eval_expr(e)?.as_int().map_err(|m| RuntimeError::at(line, m))?),
                    None => None,
                };
                let slot = self.get_var(name).ok_or_else(|| {
                    RuntimeError::at(line, format!("Необъявленная переменная '{name}'"))
                })?;
                let Value::String(s) = &slot.value else {
                    return Err(RuntimeError::at(line, "Срез применим только к строкам"));
                };
                let chars: Vec<char> = s.chars().collect();
                let lo = s_idx.unwrap_or(1).max(1) as usize - 1;
                let hi = e_idx.unwrap_or(chars.len() as i64).min(chars.len() as i64).max(0) as usize;
                let lo = lo.min(chars.len());
                let hi = hi.max(lo).min(chars.len());
                Ok(Value::String(chars[lo..hi].iter().collect()))
            }
            ExprKind::Unary { op, expr } => {
                let v = self.eval_expr(expr)?;
                match op {
                    UnaryOp::Pos => Ok(v),
                    UnaryOp::Neg => match v {
                        Value::Int(i) => Ok(Value::Int(-i)),
                        Value::Real(r) => Ok(Value::Real(-r)),
                        _ => Err(RuntimeError::at(line, "Унарный '-' применим только к числам")),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!v.as_bool().map_err(|m| RuntimeError::at(line, m))?)),
                }
            }
            ExprKind::Binary { op, left, right } => {
                // Short-circuit logical ops
                if matches!(op, BinaryOp::And) {
                    let l = self.eval_expr(left)?.as_bool().map_err(|m| RuntimeError::at(line, m))?;
                    if !l {
                        return Ok(Value::Bool(false));
                    }
                    let r = self.eval_expr(right)?.as_bool().map_err(|m| RuntimeError::at(line, m))?;
                    return Ok(Value::Bool(r));
                }
                if matches!(op, BinaryOp::Or) {
                    let l = self.eval_expr(left)?.as_bool().map_err(|m| RuntimeError::at(line, m))?;
                    if l {
                        return Ok(Value::Bool(true));
                    }
                    let r = self.eval_expr(right)?.as_bool().map_err(|m| RuntimeError::at(line, m))?;
                    return Ok(Value::Bool(r));
                }

                let lv = self.eval_expr(left)?;
                let rv = self.eval_expr(right)?;
                eval_binary(*op, lv, rv).map_err(|m| RuntimeError::at(line, m))
            }
            ExprKind::Call { name, args } => self.call_func(name, args, line),
        }
    }

    fn call_func(
        &mut self,
        name: &str,
        arg_exprs: &[Expr],
        line: usize,
    ) -> Result<Value, RuntimeError> {
        let mut arg_vals = Vec::with_capacity(arg_exprs.len());
        for ae in arg_exprs {
            arg_vals.push(self.eval_expr(ae)?);
        }

        let res = if let Some(&alg) = self.algorithms.get(name) {
            self.exec_algorithm(alg, &mut arg_vals)?
        } else if self.actors.has_method(name) {
            self.actors
                .call_method(name, &mut arg_vals)
                .map_err(|m| RuntimeError::at(line, m))?
        } else if let Some(std_res) = call_stdlib(name, &mut arg_vals) {
            std_res.map_err(|m| RuntimeError::at(line, m))?
        } else {
            return Err(RuntimeError::at(
                line,
                format!("Неизвестный алгоритм '{name}'"),
            ));
        };

        // Write back any mutated args (e.g. `рез`/`арг рез` or stdlib/actor out params)
        for (ae, new_val) in arg_exprs.iter().zip(arg_vals.into_iter()) {
            if let ExprKind::Ident(var_name) = &ae.kind {
                if self.get_var(var_name).is_some() {
                    let _ = self.assign_lvalue(&LValue::Var(var_name.clone()), new_val, line);
                }
            } else if let ExprKind::Index { name: var_name, indices } = &ae.kind {
                if self.get_var(var_name).is_some() {
                    let _ = self.assign_lvalue(
                        &LValue::Index {
                            name: var_name.clone(),
                            indices: indices.clone(),
                        },
                        new_val,
                        line,
                    );
                }
            }
        }

        Ok(res)
    }
}

fn eval_binary(op: BinaryOp, lv: Value, rv: Value) -> Result<Value, String> {
    match op {
        BinaryOp::Add => match (lv, rv) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_add(b))),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a + b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real(a as f64 + b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a + b as f64)),
            (Value::String(a), Value::String(b)) => Ok(Value::String(a + &b)),
            (Value::String(mut a), Value::Char(b)) => {
                a.push(b);
                Ok(Value::String(a))
            }
            (Value::Char(a), Value::String(b)) => Ok(Value::String(format!("{a}{b}"))),
            (Value::Char(a), Value::Char(b)) => Ok(Value::String(format!("{a}{b}"))),
            _ => Err("Недопустимые типы для '+'".into()),
        },
        BinaryOp::Sub => match (lv, rv) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_sub(b))),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a - b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real(a as f64 - b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a - b as f64)),
            _ => Err("Недопустимые типы для '-'".into()),
        },
        BinaryOp::Mul => match (lv, rv) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_mul(b))),
            (Value::Real(a), Value::Real(b)) => Ok(Value::Real(a * b)),
            (Value::Int(a), Value::Real(b)) => Ok(Value::Real(a as f64 * b)),
            (Value::Real(a), Value::Int(b)) => Ok(Value::Real(a * b as f64)),
            _ => Err("Недопустимые типы для '*'".into()),
        },
        BinaryOp::Div => {
            let a = lv.as_real()?;
            let b = rv.as_real()?;
            if b == 0.0 {
                Err("Деление на ноль".into())
            } else {
                Ok(Value::Real(a / b))
            }
        }
        BinaryOp::Pow => match (lv, rv) {
            (Value::Int(a), Value::Int(b)) if b >= 0 => {
                Ok(Value::Int(a.pow(b as u32)))
            }
            (l, r) => Ok(Value::Real(l.as_real()?.powf(r.as_real()?))),
        },
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            let ord_res = compare_values(&lv, &rv)?;
            let b = match op {
                BinaryOp::Eq => ord_res == std::cmp::Ordering::Equal,
                BinaryOp::Ne => ord_res != std::cmp::Ordering::Equal,
                BinaryOp::Lt => ord_res == std::cmp::Ordering::Less,
                BinaryOp::Le => ord_res != std::cmp::Ordering::Greater,
                BinaryOp::Gt => ord_res == std::cmp::Ordering::Greater,
                BinaryOp::Ge => ord_res != std::cmp::Ordering::Less,
                _ => unreachable!(),
            };
            Ok(Value::Bool(b))
        }
        BinaryOp::And | BinaryOp::Or => unreachable!(),
    }
}

fn compare_values(a: &Value, b: &Value) -> Result<std::cmp::Ordering, String> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Ok(x.cmp(y)),
        (Value::Real(x), Value::Real(y)) => x
            .partial_cmp(y)
            .ok_or_else(|| "Невозможно сравнить NaN".into()),
        (Value::Int(x), Value::Real(y)) => (*x as f64)
            .partial_cmp(y)
            .ok_or_else(|| "Невозможно сравнить NaN".into()),
        (Value::Real(x), Value::Int(y)) => x
            .partial_cmp(&(*y as f64))
            .ok_or_else(|| "Невозможно сравнить NaN".into()),
        (Value::String(x), Value::String(y)) => Ok(x.cmp(y)),
        (Value::Char(x), Value::Char(y)) => Ok(x.cmp(y)),
        (Value::Char(x), Value::String(y)) => Ok(x.to_string().cmp(y)),
        (Value::String(x), Value::Char(y)) => Ok(x.cmp(&y.to_string())),
        (Value::Bool(x), Value::Bool(y)) => Ok(x.cmp(y)),
        (Value::Color(x), Value::Color(y)) => {
            Ok((x.r, x.g, x.b, x.a).cmp(&(y.r, y.g, y.b, y.a)))
        }
        _ => Err(format!("Невозможно сравнить {a} и {b}")),
    }
}

fn parse_input_value(raw: &str, base: BaseType) -> Result<Value, String> {
    match base {
        BaseType::Int => raw
            .trim()
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| format!("Ожидалось целое число, введено: '{raw}'")),
        BaseType::Real => raw
            .trim()
            .parse::<f64>()
            .map(Value::Real)
            .map_err(|_| format!("Ожидалось вещественное число, введено: '{raw}'")),
        BaseType::Bool => match raw.trim().to_lowercase().as_str() {
            "да" | "true" | "1" => Ok(Value::Bool(true)),
            "нет" | "false" | "0" => Ok(Value::Bool(false)),
            _ => Err(format!("Ожидалось логическое значение (да/нет), введено: '{raw}'")),
        },
        BaseType::Char => raw
            .chars()
            .next()
            .map(Value::Char)
            .ok_or_else(|| "Ожидался символ".into()),
        BaseType::String => Ok(Value::String(raw.to_string())),
        BaseType::Color => crate::value::Color::from_name(raw)
            .map(Value::Color)
            .ok_or_else(|| format!("Неизвестный цвет: '{raw}'")),
        BaseType::File => Err("Ввод типа 'файл' не поддерживается".into()),
    }
}

fn format_output(val: &Value, width: Option<i64>, precision: Option<i64>) -> String {
    let s = match (val, precision) {
        (Value::Real(r), Some(p)) if p >= 0 => format!("{:.*}", p as usize, r),
        (Value::Int(i), Some(p)) if p >= 0 => format!("{:.*}", p as usize, *i as f64),
        _ => val.to_string(),
    };
    if let Some(w) = width {
        let w = w.max(0) as usize;
        let len = s.chars().count();
        if len < w {
            return format!("{}{}", " ".repeat(w - len), s);
        }
    }
    s
}
