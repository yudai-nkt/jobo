//! The compile-time contexts in a declaration's body (Rule 7.10):
//! divisors, loop bounds and arguments of compile-time parameters, and
//! the instantiations of a function at its compile-time arguments.

use super::*;

impl<'p> Pass<'p> {
    /// The checks of one declaration's bodies: divisors, arguments of
    /// compile-time parameters, and the contexts that depend on no
    /// parameter.
    pub(super) fn body(&mut self, i: u32, d: &'p Decl) {
        let p = self.p;
        let scope = scope_of(p, d);
        let anons = walk::anonymous_spans(d);
        // Inside an anonymous function, its own parameters are the ones
        // a divisor or bound may need; needing one makes it a function
        // with a compile-time parameter, which cannot be a value (Rule
        // 7.13), and an anonymous function is always one.
        let anon_scopes: HashMap<u32, Scope> = anons
            .iter()
            .filter_map(|a| {
                let ExprKind::AnonFn { params, .. } = &self.anons.get(&a.start)?.kind else {
                    return None;
                };
                let params = params
                    .iter()
                    .enumerate()
                    .filter_map(|(k, q)| Some((p.local(&q.name)?, k as u32)))
                    .collect();
                Some((
                    a.start,
                    Scope {
                        params,
                        lets: scope.lets.clone(),
                    },
                ))
            })
            .collect();
        let scope_at = |span: Span| -> (&Scope, Option<Span>) {
            match walk::innermost(&anons, span) {
                Some(a) => (anon_scopes.get(&a.start).unwrap_or(&scope), Some(a)),
                None => (&scope, None),
            }
        };
        let callable = matches!(d.kind, DeclKind::Fn { .. } | DeclKind::Behavior { .. });
        let mut deps: HashMap<Span, Dep> = HashMap::new();
        let mut divisors: Vec<&Expr> = Vec::new();
        let mut bounds: Vec<&Expr> = Vec::new();
        let mut calls: Vec<(&Expr, &Expr, &[Arg])> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Binary {
                        op: BinOp::Div | BinOp::Rem,
                        rhs,
                        ..
                    } => divisors.push(rhs),
                    ExprKind::Call { callee, args } => calls.push((e, callee, args)),
                    // A range loop that does not wait has compile-time
                    // bounds (Rule 7.16).
                    ExprKind::For {
                        start,
                        end: Some(end),
                        body,
                        ..
                    } if !crate::control::waits_block(p, body) => {
                        bounds.push(start);
                        bounds.push(end);
                    }
                    _ => {}
                }
            }
        });
        let mut needed: Vec<u32> = Vec::new();
        let mut anon_needs: Vec<Span> = Vec::new();
        for bound in bounds {
            let (sc, anon) = scope_at(bound.span);
            match self.dep(sc, bound, &mut deps) {
                Dep::Const => {}
                Dep::Params(_) if anon.is_some() => anon_needs.extend(anon),
                Dep::Params(ps) if callable => needed.extend(ps),
                _ => self.report(bound.span, DiagKind::UnboundedLoop),
            }
        }
        for rhs in divisors {
            let (sc, anon) = scope_at(rhs.span);
            match self.dep(sc, rhs, &mut deps) {
                Dep::Const => {
                    if let (Some(Value::Int(0)), _) =
                        self.evaluate(rhs, HashMap::new(), &scope.lets)
                    {
                        self.report(rhs.span, DiagKind::DivisionByZero);
                    }
                }
                Dep::Params(_) if anon.is_some() => anon_needs.extend(anon),
                Dep::Params(ps) if callable => needed.extend(ps),
                _ => self.report(rhs.span, DiagKind::DivisorNotConstant),
            }
        }
        for &(call, callee, args) in &calls {
            let Some((c, cparams, ct)) = self.ct_of(callee) else {
                continue;
            };
            let given = arguments(cparams, args);
            let mut all_const = true;
            for (j, arg) in given.iter().enumerate() {
                if !ct.get(j).copied().unwrap_or(false) {
                    continue;
                }
                let Some(arg) = arg else { continue };
                let (sc, anon) = scope_at(arg.span);
                match self.dep(sc, arg, &mut deps) {
                    Dep::Const => {}
                    Dep::Params(_) if anon.is_some() => {
                        all_const = false;
                        anon_needs.extend(anon);
                    }
                    Dep::Params(ps) if callable => {
                        all_const = false;
                        needed.extend(ps);
                    }
                    _ => {
                        all_const = false;
                        self.report(
                            arg.span,
                            DiagKind::NotCompileTime {
                                site: CompileTimeSite::Argument,
                            },
                        );
                    }
                }
            }
            if all_const && let Some(c) = c {
                let mut env = HashMap::new();
                let mut ok = true;
                for (j, arg) in given.iter().enumerate() {
                    if !ct.get(j).copied().unwrap_or(false) {
                        continue;
                    }
                    let (Some(arg), Some(l)) = (arg, p.local(&cparams[j].name)) else {
                        continue;
                    };
                    match self.evaluate(arg, HashMap::new(), &scope.lets) {
                        (Some(v), _) => {
                            env.insert(l, v);
                        }
                        (None, _) => ok = false,
                    }
                }
                if ok {
                    self.instantiate(c, env, call.span, 0);
                }
            }
        }
        if callable && let Some(ct) = self.ct.get_mut(&i) {
            for q in needed {
                if let Some(slot) = ct.get_mut(q as usize) {
                    *slot = true;
                }
            }
        }
        for a in anon_needs {
            self.report(a, DiagKind::CompileTimeFunctionValue);
        }
        // A function with compile-time parameters used as a value.
        let mut callees: Vec<Span> = Vec::new();
        let mut names: Vec<&Expr> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Call { callee, .. } => callees.push(callee.span),
                    ExprKind::Name(_) => names.push(e),
                    _ => {}
                }
            }
        });
        for e in names {
            if callees.contains(&e.span) {
                continue;
            }
            let ct = match p.entity(e.span) {
                Entity::Fn(f) => self.ct.get(&f.0).is_some_and(|ct| ct.iter().any(|c| *c)),
                // An imported function marks its compile-time parameters
                // (Rule 7.6).
                Entity::Imported(m, i) => {
                    match p.table.imported[m as usize].decl(i).map(|d| &d.kind) {
                        Some(DeclKind::Fn { params, .. }) => params.iter().any(|q| q.is_const),
                        _ => false,
                    }
                }
                _ => false,
            };
            if ct {
                self.report(e.span, DiagKind::CompileTimeFunctionValue);
            }
        }
        if matches!(d.kind, DeclKind::Const { .. }) {
            return;
        }
        // The contexts that depend on no parameter, outermost first.
        let mut nodes: Vec<&Expr> = Vec::new();
        walk::decl(d, &mut |n| {
            if let Node::Expr(e) = n {
                nodes.push(e);
            }
        });
        let mut inside: Option<Span> = None;
        for e in nodes {
            if inside.is_some_and(|s| s.start <= e.span.start && e.span.end <= s.end) {
                continue;
            }
            if self.dep(&scope, e, &mut deps) == Dep::Const {
                inside = Some(e.span);
                if let (Some(_), found) = self.evaluate(e, HashMap::new(), &scope.lets) {
                    self.findings(e.span, found);
                }
            }
        }
    }

    /// The local function a call names, its parameters, and which are
    /// compile-time; for an imported one, its marked parameters.
    pub(super) fn ct_of(&self, callee: &Expr) -> Option<(Option<DeclId>, &'p [Param], Vec<bool>)> {
        let p = self.p;
        match p.entity(callee.span) {
            Entity::Fn(d) | Entity::Behavior(d) => {
                let TopItem::Decl(decl) = &p.module.items[d.0 as usize] else {
                    return None;
                };
                let params = params_of(decl);
                let ct = self.ct.get(&d.0)?.clone();
                ct.iter().any(|c| *c).then_some((Some(d), params, ct))
            }
            Entity::Imported(m, i) => {
                let decl = p.table.imported[m as usize].decl(i)?;
                let params = params_of(decl);
                let ct: Vec<bool> = params.iter().map(|q| q.is_const).collect();
                ct.iter().any(|c| *c).then_some((None, params, ct))
            }
            _ => None,
        }
    }

    /// Checks the divisors of `d` that its compile-time parameters fix,
    /// with their values `env`, and the calls it makes with them; a zero
    /// divisor is reported at `at`.
    pub(super) fn instantiate(
        &mut self,
        d: DeclId,
        env: HashMap<LocalId, Value>,
        at: Span,
        depth: u32,
    ) {
        let p = self.p;
        if depth > DEPTH || self.fuel.get() == 0 {
            return;
        }
        let mut key: Vec<(LocalId, Value)> = env.iter().map(|(l, v)| (*l, v.clone())).collect();
        key.sort();
        if !self.instantiated.insert((d.0, key)) {
            return;
        }
        self.fuel.set(self.fuel.get().saturating_sub(1));
        let TopItem::Decl(decl) = &p.module.items[d.0 as usize] else {
            return;
        };
        let scope = scope_of(p, decl);
        let mut divisors: Vec<&Expr> = Vec::new();
        let mut calls: Vec<(&Expr, &[Arg])> = Vec::new();
        walk::decl(decl, &mut |n| {
            if let Node::Expr(e) = n {
                match &e.kind {
                    ExprKind::Binary {
                        op: BinOp::Div | BinOp::Rem,
                        rhs,
                        ..
                    } => divisors.push(rhs),
                    ExprKind::Call { callee, args } => calls.push((callee, args)),
                    _ => {}
                }
            }
        });
        for rhs in divisors {
            if let (Some(Value::Int(0)), _) = self.evaluate(rhs, env.clone(), &scope.lets) {
                self.report(at, DiagKind::DivisionByZero);
                return;
            }
        }
        for (callee, args) in calls {
            let Some((Some(c), cparams, ct)) = self.ct_of(callee) else {
                continue;
            };
            let given = arguments(cparams, args);
            let mut inner = HashMap::new();
            for (j, arg) in given.iter().enumerate() {
                if !ct.get(j).copied().unwrap_or(false) {
                    continue;
                }
                let (Some(arg), Some(l)) = (arg, p.local(&cparams[j].name)) else {
                    continue;
                };
                if let (Some(v), _) = self.evaluate(arg, env.clone(), &scope.lets) {
                    inner.insert(l, v);
                }
            }
            if !inner.is_empty() {
                self.instantiate(c, inner, at, depth + 1);
            }
        }
    }
}
