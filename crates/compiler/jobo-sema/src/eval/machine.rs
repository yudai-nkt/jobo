//! The evaluating machine: expressions, names, operators, blocks and
//! patterns, with saturating arithmetic (Rules 7.8, 7.9) and key
//! intents formed at compile time (Rule 3.12).

use super::*;
use jobo_bytecode::arith;

pub(super) fn int_of(v: &Value) -> Option<i64> {
    match v {
        Value::Int(n) => Some(i64::from(*n)),
        _ => None,
    }
}

/// A host key, modifier, key intent or output of one as a key intent.
pub(super) fn intent_of(v: &Value) -> Option<(Option<u16>, u8, u8)> {
    match v {
        Value::HostKey(k) => Some((Some(*k), 0, 0)),
        Value::Modifier(m) => Some((None, 1 << m, 0)),
        Value::KeyIntent { key, add, suppress } => Some((*key, *add, *suppress)),
        Value::Output(inner) => intent_of(inner),
        _ => None,
    }
}

/// `v` with host keys and modifiers as the key intents they stand for,
/// and outputs as what they hold, for equality (Rule 7.12): values of
/// one type compare equal exactly when these do.
pub(super) fn normal(v: &Value) -> Value {
    match v {
        Value::HostKey(_) | Value::Modifier(_) => {
            let (key, add, suppress) = intent_of(v).unwrap_or((None, 0, 0));
            Value::KeyIntent { key, add, suppress }
        }
        Value::Output(inner) => normal(inner),
        Value::Variant(t, i, vs) => Value::Variant(*t, *i, vs.iter().map(normal).collect()),
        Value::Record(t, vs) => Value::Record(*t, vs.iter().map(normal).collect()),
        Value::Set(vs) => {
            let mut vs: Vec<Value> = vs.iter().map(normal).collect();
            vs.sort();
            vs.dedup();
            Value::Set(vs)
        }
        Value::Option(o) => Value::Option(o.as_ref().map(|x| Box::new(normal(x)))),
        other => other.clone(),
    }
}

pub(super) fn set_of(mut vs: Vec<Value>) -> Value {
    vs.sort();
    vs.dedup();
    Value::Set(vs)
}

pub(super) fn modifiers(bits: u8) -> Value {
    Value::Set(
        (0..8)
            .filter(|m| bits & (1 << m) != 0)
            .map(Value::Modifier)
            .collect(),
    )
}

impl<'a, 'p> Machine<'a, 'p> {
    pub(super) fn tick(&mut self) -> Result<(), Stop> {
        let total = &self.pass.fuel;
        if self.fuel == 0 || total.get() == 0 {
            return Err(Stop::NotConstant);
        }
        self.fuel -= 1;
        total.set(total.get() - 1);
        Ok(())
    }

    /// An integer literal, saturating if it does not fit (Rule 7.8).
    pub(super) fn int(&mut self, n: i64) -> Value {
        let clamped = n.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        if clamped != n {
            self.found.saturated = true;
        }
        Value::Int(clamped as i32)
    }

    /// The result of an operator of `arith`, noting saturation.
    fn noted<T>(&mut self, (v, saturated): (T, bool)) -> T {
        self.found.saturated |= saturated;
        v
    }

    /// A key intent formed here (Rule 3.12): problems are noted, and the
    /// run-time result is given (the addition wins; the right key).
    /// Records a problem found at `at`, a span of the current context:
    /// in another module than the one being checked, it is reported
    /// where the evaluation left that one, since `at` is not in its text.
    pub(super) fn problem(&mut self, at: Span, k: Problem) {
        let at = if self.here == 0 {
            at
        } else {
            self.boundary.unwrap_or(at)
        };
        self.found.problems.push((at, k));
    }

    pub(super) fn intent(&mut self, at: Span, key: Option<u16>, add: u8, suppress: u8) -> Value {
        if add & suppress != 0 {
            self.problem(at, Problem::Conflict);
        }
        Value::KeyIntent {
            key,
            add,
            suppress: suppress & !add,
        }
    }

    pub(super) fn expr(&mut self, e: &Expr) -> Eval {
        if self.frames >= FRAMES {
            return Err(Stop::NotConstant);
        }
        self.frames += 1;
        let v = self.expr_inner(e);
        self.frames -= 1;
        v
    }

    pub(super) fn expr_inner(&mut self, e: &Expr) -> Eval {
        self.tick()?;
        let p = &self.cx().p;
        match &e.kind {
            ExprKind::Int(n) => Ok(self.int(*n as i64)),
            ExprKind::Duration(us) => Ok(Value::Duration(*us)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Unit => Ok(Value::Unit),
            ExprKind::Name(_) => self.name(e.span),
            ExprKind::Field { expr, name } => {
                if p.res.entities.contains_key(&e.span) {
                    return self.name(e.span);
                }
                if let Entity::Encoder(k, i) = p.entity(expr.span) {
                    return Ok(Value::SourceStep(k, i, name.text == "cw"));
                }
                if matches!(p.entity(expr.span), Entity::Vocab(Vocab::Host)) {
                    return Err(Stop::NotConstant);
                }
                let base = self.expr(expr)?;
                match base {
                    Value::Record(t, vs) => {
                        let i = p.info.defs[t.0 as usize]
                            .fields
                            .iter()
                            .position(|(f, _)| *f == name.text)
                            .ok_or(Stop::NotConstant)?;
                        vs.get(i).cloned().ok_or(Stop::NotConstant)
                    }
                    other => {
                        let (key, add, suppress) = intent_of(&other).ok_or(Stop::NotConstant)?;
                        match name.text.as_str() {
                            "key" => Ok(Value::Option(key.map(|k| Box::new(Value::HostKey(k))))),
                            "add" => Ok(modifiers(add)),
                            "suppress" => Ok(modifiers(suppress)),
                            _ => Err(Stop::NotConstant),
                        }
                    }
                }
            }
            ExprKind::Prefix { op, expr } => match (op, self.expr(expr)?) {
                (PrefixOp::Neg, Value::Int(n)) => Ok(Value::Int(self.noted(arith::neg_sat(n)))),
                (PrefixOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
                _ => Err(Stop::NotConstant),
            },
            ExprKind::Binary { op, lhs, rhs } => self.binary(e.span, *op, lhs, rhs),
            ExprKind::Call { callee, args } => self.call(callee, args),
            ExprKind::AnonFn { .. } => Ok(Value::Function(FnRef::Anon {
                unit: self.cx().unit,
                start: e.span.start,
            })),
            ExprKind::Set(xs) => {
                let mut vs = Vec::new();
                for x in xs {
                    vs.push(self.expr(x)?);
                }
                Ok(set_of(vs))
            }
            ExprKind::Record { path, fields } => {
                let span = match path.as_slice() {
                    [n] => n.span,
                    [a, b] => a.span.to(b.span),
                    _ => return Err(Stop::NotConstant),
                };
                let Entity::Type(t) = p.entity(span) else {
                    return Err(Stop::NotConstant);
                };
                let defs = &p.info.defs[t.0 as usize].fields;
                let mut vs = vec![Value::Unit; defs.len()];
                for (label, v) in fields {
                    let i = defs
                        .iter()
                        .position(|(f, _)| *f == label.text)
                        .ok_or(Stop::NotConstant)?;
                    vs[i] = self.expr(v)?;
                }
                Ok(Value::Record(t, vs))
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => match self.expr(cond)? {
                Value::Bool(true) => self.block(then),
                Value::Bool(false) => match otherwise {
                    Some(o) => self.expr(o),
                    None => Ok(Value::Unit),
                },
                _ => Err(Stop::NotConstant),
            },
            ExprKind::Match { head, body } => {
                let v = self.expr(head)?;
                for item in &body.items {
                    let MatchItemKind::Branch(b) = &item.kind else {
                        return Err(Stop::NotConstant);
                    };
                    if !self.pattern(&b.pattern, &v)? {
                        continue;
                    }
                    if let Some(g) = &b.guard
                        && self.expr(g)? != Value::Bool(true)
                    {
                        continue;
                    }
                    return self.stmt_value(&b.body);
                }
                Err(Stop::NotConstant)
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
            } => {
                let l = p.local(var).ok_or(Stop::NotConstant)?;
                let items: Vec<Value> = match end {
                    Some(end) => {
                        let (a, b) = (self.expr(start)?, self.expr(end)?);
                        let (Value::Int(a), Value::Int(b)) = (a, b) else {
                            return Err(Stop::NotConstant);
                        };
                        if i64::from(b) - i64::from(a) > i64::from(self.fuel) {
                            return Err(Stop::NotConstant);
                        }
                        (a..b.max(a)).map(Value::Int).collect()
                    }
                    None => match self.expr(start)? {
                        Value::Set(vs) => vs,
                        _ => return Err(Stop::NotConstant),
                    },
                };
                for v in items {
                    self.env.insert(l, v);
                    self.block(body)?;
                }
                Ok(Value::Unit)
            }
            _ => Err(Stop::NotConstant),
        }
    }

    /// The value of the `let` `l`, from its initializer. What evaluating
    /// the initializer finds is reported at the initializer, its own
    /// context, not again at each context that reads it.
    pub(super) fn read_let(&mut self, l: LocalId, init: &Expr) -> Eval {
        let outer = std::mem::take(&mut self.found);
        let v = self.expr(init);
        self.found = outer;
        let v = v?;
        self.env.insert(l, v.clone());
        Ok(v)
    }

    pub(super) fn name(&mut self, span: Span) -> Eval {
        let cx = self.cx();
        let p = &cx.p;
        match p.entity(span) {
            Entity::Local(l) => match (self.env.get(&l), self.lets.get(&l)) {
                (Some(v), _) => Ok(v.clone()),
                (None, Some(init)) => self.read_let(l, init),
                (None, None) => Err(Stop::NotConstant),
            },
            Entity::Const(d) => cx
                .consts
                .unwrap_or(&self.pass.consts)
                .get(&d.0)
                .cloned()
                .ok_or(Stop::NotConstant),
            Entity::Variant(t, i) => Ok(Value::Variant(t, i, Vec::new())),
            Entity::Constant(c) => Ok(constant(c)),
            Entity::Limit(l) => Ok(match l {
                Limit::IntMin => Value::Int(i32::MIN),
                Limit::IntMax => Value::Int(i32::MAX),
                Limit::DurationMax => Value::Duration(DURATION_MAX),
            }),
            Entity::Key(k, i) => Ok(Value::Key(k, i)),
            Entity::Fn(d) => Ok(Value::Function(FnRef::Decl(FnId {
                unit: cx.unit,
                item: d.0,
            }))),
            Entity::Vocab(Vocab::None) => Ok(Value::Option(None)),
            Entity::Imported(m, i) => match p.table.imported[m as usize].decl(i).map(|d| &d.kind) {
                Some(DeclKind::Const { .. }) => self
                    .pass
                    .imported_const(self.here, m, i)
                    .ok_or(Stop::NotConstant),
                Some(DeclKind::Fn { .. }) => {
                    let unit = self.pass.units.of(p.table, m).ok_or(Stop::NotConstant)?;
                    Ok(Value::Function(FnRef::Decl(FnId {
                        unit: Some(unit),
                        item: i,
                    })))
                }
                _ => Err(Stop::NotConstant),
            },
            _ => Err(Stop::NotConstant),
        }
    }

    pub(super) fn binary(&mut self, at: Span, op: BinOp, lhs: &Expr, rhs: &Expr) -> Eval {
        match op {
            BinOp::And | BinOp::Or => {
                let Value::Bool(l) = self.expr(lhs)? else {
                    return Err(Stop::NotConstant);
                };
                if l == (op == BinOp::Or) {
                    return Ok(Value::Bool(l));
                }
                return match self.expr(rhs)? {
                    v @ Value::Bool(_) => Ok(v),
                    _ => Err(Stop::NotConstant),
                };
            }
            _ => {}
        }
        let l = self.expr(lhs)?;
        let r = self.expr(rhs)?;
        use BinOp::*;
        Ok(match (op, &l, &r) {
            (Eq, _, _) => Value::Bool(normal(&l) == normal(&r)),
            (Ne, _, _) => Value::Bool(normal(&l) != normal(&r)),
            (Lt | Le | Gt | Ge, Value::Int(a), Value::Int(b)) => Value::Bool(compare(op, a, b)),
            (Lt | Le | Gt | Ge, Value::Duration(a), Value::Duration(b)) => {
                Value::Bool(compare(op, a, b))
            }
            (In, _, Value::Set(vs)) => {
                let x = normal(&l);
                Value::Bool(vs.iter().any(|v| normal(v) == x))
            }
            (Union, Value::Set(a), Value::Set(b)) => set_of(a.iter().chain(b).cloned().collect()),
            (Inter, Value::Set(a), Value::Set(b)) => {
                Value::Set(a.iter().filter(|x| b.contains(x)).cloned().collect())
            }
            (Sub, Value::Set(a), Value::Set(b)) => {
                Value::Set(a.iter().filter(|x| !b.contains(x)).cloned().collect())
            }
            (Add | Sub | Mul, Value::Int(a), Value::Int(b)) => {
                let r = match op {
                    Add => arith::add_sat(*a, *b),
                    Sub => arith::sub_sat(*a, *b),
                    _ => arith::mul_sat(*a, *b),
                };
                Value::Int(self.noted(r))
            }
            (Div | Rem, Value::Int(a), Value::Int(b)) => {
                // A zero divisor is reported where it is written.
                if *b == 0 {
                    return Err(Stop::NotConstant);
                }
                let r = if op == Div {
                    arith::div_sat(*a, *b)
                } else {
                    arith::rem_sat(*a, *b)
                };
                Value::Int(self.noted(r))
            }
            (Add | Sub, Value::Duration(a), Value::Duration(b)) => {
                let r = if op == Add {
                    arith::duration_add_sat(*a, *b)
                } else {
                    arith::duration_sub_sat(*a, *b)
                };
                Value::Duration(self.noted(r))
            }
            (Mul, Value::Duration(d), Value::Int(n)) | (Mul, Value::Int(n), Value::Duration(d)) => {
                Value::Duration(self.noted(arith::duration_mul_sat(*d, *n)))
            }
            (Add, _, _) => {
                let (Some((kx, ax, sx)), Some((ky, ay, sy))) = (intent_of(&l), intent_of(&r))
                else {
                    return Err(Stop::NotConstant);
                };
                if kx.is_some() && ky.is_some() {
                    self.problem(at, Problem::TwoKeys);
                }
                self.intent(at, ky.or(kx), ax | ay, sx | sy)
            }
            _ => return Err(Stop::NotConstant),
        })
    }

    /// `old`, a record, with the field at the end of `path` replaced by
    /// `v`.
    fn replace(&self, old: Value, path: &[&str], v: Value) -> Eval {
        let Some((first, rest)) = path.split_first() else {
            return Ok(v);
        };
        let Value::Record(t, mut fields) = old else {
            return Err(Stop::NotConstant);
        };
        let at = self.cx().p.info.defs[t.0 as usize]
            .fields
            .iter()
            .position(|(f, _)| f == first)
            .ok_or(Stop::NotConstant)?;
        let inner = std::mem::replace(&mut fields[at], Value::Unit);
        fields[at] = self.replace(inner, rest, v)?;
        Ok(Value::Record(t, fields))
    }

    pub(super) fn block(&mut self, b: &Block) -> Eval {
        let mut last = Value::Unit;
        for item in &b.items {
            last = Value::Unit;
            match &item.stmt {
                Stmt::Let { name, value, .. } => {
                    let v = self.expr(value)?;
                    let l = self.cx().p.local(name).ok_or(Stop::NotConstant)?;
                    self.env.insert(l, v);
                }
                Stmt::Assign {
                    place,
                    op: AssignOp::Set,
                    value,
                } => {
                    // The value first, then the variable, read once; a
                    // field's assignment gives the variable a copy with
                    // the field replaced (Rule 7.5), as at run time.
                    let v = self.expr(value)?;
                    let mut path = Vec::new();
                    let name = field_path(place, &mut path).ok_or(Stop::NotConstant)?;
                    let l = self.cx().p.local(name).ok_or(Stop::NotConstant)?;
                    let new = if path.is_empty() {
                        v
                    } else {
                        let old = self.env.get(&l).cloned().ok_or(Stop::NotConstant)?;
                        self.replace(old, &path, v)?
                    };
                    self.env.insert(l, new);
                }
                Stmt::Expr(e) => last = self.expr(e)?,
                Stmt::Return(e, _) => {
                    let v = match e {
                        Some(e) => self.expr(e)?,
                        None => Value::Unit,
                    };
                    return Err(Stop::Return(v));
                }
                _ => return Err(Stop::NotConstant),
            }
        }
        Ok(last)
    }

    pub(super) fn stmt_value(&mut self, s: &Stmt) -> Eval {
        match s {
            Stmt::Expr(e) => self.expr(e),
            Stmt::Return(e, _) => {
                let v = match e {
                    Some(e) => self.expr(e)?,
                    None => Value::Unit,
                };
                Err(Stop::Return(v))
            }
            _ => Err(Stop::NotConstant),
        }
    }

    /// Whether `v` matches `pat`, binding its names.
    pub(super) fn pattern(&mut self, pat: &Pattern, v: &Value) -> Result<bool, Stop> {
        let p = &self.cx().p;
        Ok(match &pat.kind {
            PatternKind::Wildcard => true,
            PatternKind::Bind(n) => {
                let l = p.local(n).ok_or(Stop::NotConstant)?;
                self.env.insert(l, v.clone());
                true
            }
            PatternKind::Int(n) => int_of(v) == Some(*n),
            PatternKind::Duration(d) => *v == Value::Duration(*d),
            PatternKind::Bool(b) => *v == Value::Bool(*b),
            PatternKind::Unit => *v == Value::Unit,
            PatternKind::Or(ps) => {
                for q in ps {
                    if self.pattern(q, v)? {
                        return Ok(true);
                    }
                }
                false
            }
            PatternKind::Path { args, .. } => {
                let none: &[Pattern] = &[];
                let args = args.as_deref().unwrap_or(none);
                match p.entity(pat.span) {
                    Entity::Variant(t, i) => match v {
                        Value::Variant(u, j, vs) if *u == t && *j == i => {
                            for (q, x) in args.iter().zip(vs) {
                                if !self.pattern(q, x)? {
                                    return Ok(false);
                                }
                            }
                            true
                        }
                        _ => false,
                    },
                    Entity::Key(k, i) => {
                        matches!(v, Value::Key(j, n) | Value::SourceKey(j, n) if *j == k && *n == i)
                    }
                    Entity::Constant(_) | Entity::Limit(_) | Entity::Const(_) => {
                        normal(&self.name(pat.span)?) == normal(v)
                    }
                    Entity::Vocab(voc) => match (voc, v, args) {
                        (Vocab::None, Value::Option(None), _) => true,
                        (Vocab::Some, Value::Option(Some(x)), [q]) => self.pattern(q, x)?,
                        (Vocab::Kb | Vocab::Consumer, Value::Output(x), [q]) => {
                            let is_cc = matches!(**x, Value::Consumer(_));
                            (is_cc == (voc == Vocab::Consumer)) && self.pattern(q, x)?
                        }
                        (Vocab::Key, Value::SourceKey(k, i), [q]) => {
                            self.pattern(q, &Value::Key(*k, *i))?
                        }
                        (Vocab::Key, Value::SourceStep(..), _) => false,
                        (Vocab::Some | Vocab::None, Value::Option(_), _) => false,
                        _ => return Err(Stop::NotConstant),
                    },
                    _ => return Err(Stop::NotConstant),
                }
            }
            PatternKind::Record { fields, .. } => {
                let Value::Record(t, vs) = v else {
                    return Err(Stop::NotConstant);
                };
                let defs = &p.info.defs[t.0 as usize].fields;
                for (label, sub) in fields {
                    let i = defs
                        .iter()
                        .position(|(f, _)| *f == label.text)
                        .ok_or(Stop::NotConstant)?;
                    let x = &vs[i];
                    match sub {
                        Some(q) => {
                            if !self.pattern(q, x)? {
                                return Ok(false);
                            }
                        }
                        None => {
                            let l = p.local(label).ok_or(Stop::NotConstant)?;
                            self.env.insert(l, x.clone());
                        }
                    }
                }
                true
            }
            PatternKind::Elided | PatternKind::Error => return Err(Stop::NotConstant),
        })
    }
}

pub(super) fn compare<T: Ord>(op: BinOp, a: T, b: T) -> bool {
    match op {
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        _ => a >= b,
    }
}

pub(super) fn constant(c: Constant) -> Value {
    match c {
        Constant::HostKey(k) => Value::HostKey(k),
        Constant::Modifier(m) => Value::Modifier(m),
        Constant::Consumer(c) => Value::Consumer(c),
        Constant::HostLed(l) => Value::HostLed(l),
    }
}

/// The variable at the root of the place `place`, with the names of the
/// fields from it to `place`, in that order.
fn field_path<'e>(place: &'e Expr, path: &mut Vec<&'e str>) -> Option<&'e Name> {
    match &place.kind {
        ExprKind::Name(name) => Some(name),
        ExprKind::Field { expr, name } => {
            let root = field_path(expr, path)?;
            path.push(name.text.as_str());
            Some(root)
        }
        _ => None,
    }
}
