//! Calls in the evaluating machine: of declared and anonymous
//! functions, in the callee's own module, and of the vocabulary.

use super::*;

impl<'a, 'p> Machine<'a, 'p> {
    pub(super) fn call(&mut self, callee: &Expr, args: &[Arg]) -> Eval {
        let cx = self.cx();
        let p = &cx.p;
        let named = match &callee.kind {
            ExprKind::Name(_) => {
                !matches!(p.entity(callee.span), Entity::Local(_) | Entity::Const(_))
            }
            ExprKind::Field { .. } => p.res.entities.contains_key(&callee.span),
            _ => false,
        };
        if !named {
            // A call through a value (Rule 7.13): positional arguments.
            let Value::Function(f) = self.expr(callee)? else {
                return Err(Stop::NotConstant);
            };
            let mut values = Vec::new();
            for a in args {
                values.push(self.expr(&a.value)?);
            }
            return match f {
                FnRef::Decl(id) => self.call_fn(id, values, callee.span),
                FnRef::Anon { unit, start } => self.call_anon(unit, start, values, callee.span),
            };
        }
        let entity = p.entity(callee.span);
        match entity {
            Entity::Variant(t, i) => {
                let mut vs = Vec::new();
                for a in args {
                    vs.push(self.expr(&a.value)?);
                }
                Ok(Value::Variant(t, i, vs))
            }
            Entity::Behavior(_) | Entity::Block(_) => {
                for a in args {
                    self.expr(&a.value)?;
                }
                Ok(Value::Behavior)
            }
            Entity::Imported(m, i) => match p.table.imported[m as usize].decl(i).map(|d| &d.kind) {
                Some(DeclKind::Behavior { .. }) => {
                    for a in args {
                        self.expr(&a.value)?;
                    }
                    Ok(Value::Behavior)
                }
                // A function of another module, evaluated there.
                Some(DeclKind::Fn { params, .. }) => {
                    let unit = self.pass.units.of(p.table, m).ok_or(Stop::NotConstant)?;
                    let values = self.arguments(params, args)?;
                    let f = FnId {
                        unit: Some(unit),
                        item: i,
                    };
                    self.call_fn(f, values, callee.span)
                }
                _ => Err(Stop::NotConstant),
            },
            Entity::Fn(d) => {
                let TopItem::Decl(decl) = &p.module.items[d.0 as usize] else {
                    return Err(Stop::NotConstant);
                };
                let DeclKind::Fn { params, .. } = &decl.kind else {
                    return Err(Stop::NotConstant);
                };
                let values = self.arguments(params, args)?;
                let f = FnId {
                    unit: cx.unit,
                    item: d.0,
                };
                self.call_fn(f, values, callee.span)
            }
            Entity::Vocab(v) => self.vocab(callee.span, v, args),
            _ => Err(Stop::NotConstant),
        }
    }

    /// The values of the arguments `args` gives `params`.
    pub(super) fn arguments(&mut self, params: &[Param], args: &[Arg]) -> Result<Vec<Value>, Stop> {
        let given = arguments(params, args);
        let mut values = Vec::new();
        for a in &given {
            values.push(self.expr(a.ok_or(Stop::NotConstant)?)?);
        }
        Ok(values)
    }

    /// The context being evaluated in.
    pub(super) fn cx(&self) -> &'a Context<'p> {
        &self.pass.contexts[self.here]
    }

    /// Enters context `to` for a call at `at`; gives what to restore.
    pub(super) fn enter(&mut self, to: usize, at: Span) -> (usize, Option<Span>) {
        let saved = (self.here, self.boundary);
        if self.here == 0 && to != 0 {
            self.boundary = Some(at);
        }
        self.here = to;
        saved
    }

    /// A call of the pure function `f` with these arguments (in the
    /// current context's numbers), at `at`; evaluated once per module
    /// checked: later calls replay what the first found. A function of
    /// another module is evaluated there, its arguments and result
    /// translated at the boundary.
    pub(super) fn call_fn(&mut self, f: FnId, values: Vec<Value>, at: Span) -> Eval {
        let pass = self.pass;
        let target = pass.context(f.unit).ok_or(Stop::NotConstant)?;
        let tcx = &pass.contexts[target];
        let pure = pass.is_pure(FnRef::Decl(f));
        if !pure || self.depth >= DEPTH {
            return Err(Stop::NotConstant);
        }
        let TopItem::Decl(decl) = &tcx.p.module.items[f.item as usize] else {
            return Err(Stop::NotConstant);
        };
        let DeclKind::Fn { params, body, .. } = &decl.kind else {
            return Err(Stop::NotConstant);
        };
        let values = values
            .iter()
            .map(|v| pass.cross(self.here, target, v))
            .collect::<Option<Vec<_>>>()
            .ok_or(Stop::NotConstant)?;
        let key = (f, values);
        let memo = pass.calls.borrow().get(&key).cloned();
        let memo = match memo {
            Some(m) => m,
            None => {
                let mut frame = HashMap::new();
                for (q, v) in params.iter().zip(&key.1) {
                    let l = tcx.p.local(&q.name).ok_or(Stop::NotConstant)?;
                    frame.insert(l, v.clone());
                }
                let saved_env = std::mem::replace(&mut self.env, frame);
                let saved_found = std::mem::take(&mut self.found);
                let saved_cx = self.enter(target, at);
                self.depth += 1;
                let value = match self.block(body) {
                    Ok(v) | Err(Stop::Return(v)) => Some(v),
                    Err(Stop::NotConstant) => None,
                };
                self.depth -= 1;
                (self.here, self.boundary) = saved_cx;
                self.env = saved_env;
                let found = std::mem::replace(&mut self.found, saved_found);
                let m = Memo {
                    value,
                    saturated: found.saturated,
                    problems: found.problems.into_iter().map(|(_, k)| k).collect(),
                };
                pass.calls.borrow_mut().insert(key, m.clone());
                m
            }
        };
        // What the call found is the context's (Rule 7.10): reported
        // there, since the function's text is outside it.
        let span = if target == 0 { decl.span } else { at };
        self.found.saturated |= memo.saturated;
        for k in memo.problems {
            self.problem(span, k);
        }
        let value = memo.value.ok_or(Stop::NotConstant)?;
        pass.cross(target, self.here, &value)
            .ok_or(Stop::NotConstant)
    }

    /// A call of the anonymous function at `start` of module `unit`, if
    /// it is pure, at `at`.
    pub(super) fn call_anon(
        &mut self,
        unit: Option<UnitId>,
        start: u32,
        values: Vec<Value>,
        at: Span,
    ) -> Eval {
        let pass = self.pass;
        let target = pass.context(unit).ok_or(Stop::NotConstant)?;
        let tcx = &pass.contexts[target];
        if !pass.is_pure(FnRef::Anon { unit, start }) || self.depth >= DEPTH {
            return Err(Stop::NotConstant);
        }
        let Some(ExprKind::AnonFn { params, body, .. }) = tcx.anons.get(&start).map(|e| &e.kind)
        else {
            return Err(Stop::NotConstant);
        };
        let mut frame = HashMap::new();
        for (q, v) in params.iter().zip(values) {
            let l = tcx.p.local(&q.name).ok_or(Stop::NotConstant)?;
            let v = pass.cross(self.here, target, &v).ok_or(Stop::NotConstant)?;
            frame.insert(l, v);
        }
        let saved = std::mem::replace(&mut self.env, frame);
        let saved_cx = self.enter(target, at);
        self.depth += 1;
        let value = match self.block(body) {
            Ok(v) | Err(Stop::Return(v)) => Ok(v),
            Err(e) => Err(e),
        };
        self.depth -= 1;
        (self.here, self.boundary) = saved_cx;
        self.env = saved;
        pass.cross(target, self.here, &value?)
            .ok_or(Stop::NotConstant)
    }

    pub(super) fn vocab(&mut self, at: Span, v: Vocab, args: &[Arg]) -> Eval {
        let one = |m: &mut Self| -> Eval {
            match args {
                [a] => m.expr(&a.value),
                _ => Err(Stop::NotConstant),
            }
        };
        match v {
            Vocab::Some => Ok(Value::Option(Some(Box::new(one(self)?)))),
            Vocab::Kb | Vocab::Consumer => Ok(Value::Output(Box::new(one(self)?))),
            Vocab::Key => match one(self)? {
                Value::Key(k, i) => Ok(Value::SourceKey(k, i)),
                _ => Err(Stop::NotConstant),
            },
            Vocab::Size => match one(self)? {
                Value::Set(vs) => Ok(Value::Int(vs.len() as i32)),
                _ => Err(Stop::NotConstant),
            },
            Vocab::Intent => {
                let (mut key, mut add, mut suppress) = (None, 0u8, 0u8);
                for (i, a) in args.iter().enumerate() {
                    let v = self.expr(&a.value)?;
                    match (i, a.label.as_ref().map(|l| l.text.as_str())) {
                        (0, None) => {
                            key = match v {
                                Value::Option(None) => None,
                                Value::Option(Some(k)) | Value::Output(k) => match *k {
                                    Value::HostKey(k) => Some(k),
                                    _ => return Err(Stop::NotConstant),
                                },
                                Value::HostKey(k) => Some(k),
                                _ => return Err(Stop::NotConstant),
                            }
                        }
                        (_, Some(label @ ("add" | "suppress"))) => {
                            let Value::Set(ms) = v else {
                                return Err(Stop::NotConstant);
                            };
                            let mut bits = 0u8;
                            for m in ms {
                                let Value::Modifier(m) = m else {
                                    return Err(Stop::NotConstant);
                                };
                                bits |= 1 << m;
                            }
                            if label == "add" {
                                add = bits;
                            } else {
                                suppress = bits;
                            }
                        }
                        _ => return Err(Stop::NotConstant),
                    }
                }
                Ok(self.intent(at, key, add, suppress))
            }
            Vocab::Bootloader | Vocab::Reset => {
                for a in args {
                    self.expr(&a.value)?;
                }
                Ok(Value::Behavior)
            }
            _ => Err(Stop::NotConstant),
        }
    }
}
