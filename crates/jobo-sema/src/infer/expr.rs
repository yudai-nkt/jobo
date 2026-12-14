//! Expressions and patterns: the type of each, without coercions.

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use super::{Body, Ctx, DeclTy, Deferred, ParamTy};
use crate::builtins::{Constant, HOST_FIELDS, Limit, Vocab};
use crate::diag::{DiagKind, SetSite};
use crate::features::Feature;
use crate::names::{Entity, TypeId};
use crate::types::{Ty, TyId, lower_builtin};

impl Body {
    /// A layer chain (Rules 8.7, 8.10): a `Behavior`. Each entry's layer
    /// is looked up among the variants of the layer set's element type,
    /// and recorded by its name's span.
    fn chain(&mut self, cx: &mut Ctx, head: &Expr, entries: &[(Name, Expr)], over: &Expr) -> TyId {
        let behavior = cx.intern(Ty::Behavior);
        let option = cx.intern(Ty::Option(behavior));
        let h = self.expr(cx, head);
        let layers = self.layer_type(cx, head, h);
        let mut seen: Vec<(u32, Span)> = Vec::new();
        for (name, value) in entries {
            if let Some(t) = layers {
                let found = cx.table.types[t.0 as usize]
                    .variants
                    .iter()
                    .position(|v| *v == name.text);
                match found {
                    Some(v) => {
                        let v = v as u32;
                        match seen.iter().find(|(w, _)| *w == v) {
                            Some(&(_, first)) => {
                                cx.report(name.span, DiagKind::DuplicateLayer { first })
                            }
                            None => {
                                seen.push((v, name.span));
                                cx.typed.layers.insert(name.span, v);
                            }
                        }
                    }
                    None => {
                        let set = cx.describe(h);
                        cx.report(name.span, DiagKind::NotALayer { set });
                    }
                }
            }
            self.expr_at(cx, value, option);
        }
        self.expr_at(cx, over, behavior);
        behavior
    }

    /// The element type of a chain's layer set, an enumeration whose
    /// variants carry no values; `None` when the head is not a state
    /// (already reported) or not of such a type (reported here).
    fn layer_type(&mut self, cx: &mut Ctx, head: &Expr, h: TyId) -> Option<TypeId> {
        let ExprKind::Name(n) = &head.kind else {
            return None;
        };
        if !matches!(cx.entity(n.span), Entity::State(_)) {
            return None;
        }
        let t = cx.shallow(h);
        if cx.is_error(t) {
            return None;
        }
        if let Ty::Set(elem) = *cx.types.get(t) {
            let elem = cx.shallow(elem);
            match *cx.types.get(elem) {
                Ty::Enum(id) if !cx.table.types[id.0 as usize].has_values => return Some(id),
                // A set of variants with values is reported at its
                // type (Rule 7.11).
                Ty::Enum(_) | Ty::Error => return None,
                _ if cx.is_error(elem) => return None,
                _ => {}
            }
        }
        let found = cx.describe(h);
        cx.report(
            head.span,
            DiagKind::NotSet {
                site: SetSite::Chain,
                found,
            },
        );
        None
    }

    /// The type of `e`, recorded for the later passes.
    pub(crate) fn expr(&mut self, cx: &mut Ctx, e: &Expr) -> TyId {
        let t = self.expr_inner(cx, e);
        self.exprs.push((e.span, t));
        t
    }

    fn expr_inner(&mut self, cx: &mut Ctx, e: &Expr) -> TyId {
        match &e.kind {
            ExprKind::Int(_) => cx.intern(Ty::Int),
            ExprKind::Duration(_) => cx.intern(Ty::Duration),
            ExprKind::Bool(_) => cx.intern(Ty::Bool),
            ExprKind::Unit => cx.intern(Ty::Unit),
            ExprKind::Name(_) => self.value(cx, e.span),
            ExprKind::SelfValue => cx.program_input_source(),
            ExprKind::Field { expr, name } => self.field(cx, e.span, expr, name),
            ExprKind::Binary { op, lhs, rhs } => self.binary(cx, e.span, *op, lhs, rhs),
            ExprKind::Prefix { op, expr } => {
                let t = self.expr(cx, expr);
                let want = match op {
                    PrefixOp::Neg => cx.intern(Ty::Int),
                    PrefixOp::Not => cx.intern(Ty::Bool),
                };
                cx.expect(expr.span, want, t);
                want
            }
            ExprKind::Call { callee, args } => self.call(cx, e.span, callee, args),
            ExprKind::Set(xs) => {
                let elem = cx.fresh();
                for x in xs {
                    let t = self.expr(cx, x);
                    cx.expect(x.span, elem, t);
                }
                self.sets.push((elem, e.span));
                cx.intern(Ty::Set(elem))
            }
            ExprKind::Record { path, fields } => self.record(cx, e.span, path, fields),
            ExprKind::Block(b) => self.block(cx, b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                self.condition(cx, cond);
                match otherwise {
                    Some(o) => {
                        let t = self.block(cx, then);
                        let u = self.expr(cx, o);
                        cx.expect(o.span, t, u);
                        t
                    }
                    None => {
                        self.block_unit(cx, then);
                        cx.intern(Ty::Unit)
                    }
                }
            }
            ExprKind::Match { head, body } => {
                let h = self.expr(cx, head);
                self.match_value(cx, body, h)
            }
            ExprKind::Wait { branches, .. } => self.wait(cx, branches),
            ExprKind::Loop(b) => {
                self.block_unit(cx, b);
                cx.intern(Ty::Unit)
            }
            ExprKind::While { cond, body } => {
                self.condition(cx, cond);
                self.block_unit(cx, body);
                cx.intern(Ty::Unit)
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
            } => {
                let s = self.expr(cx, start);
                let elem = match end {
                    // `for i in a..b`: integers.
                    Some(end) => {
                        let int = cx.intern(Ty::Int);
                        cx.expect(start.span, int, s);
                        let t = self.expr(cx, end);
                        cx.expect(end.span, int, t);
                        int
                    }
                    // `for x in s`: the elements of a set.
                    None => {
                        let elem = cx.fresh();
                        let set = cx.intern(Ty::Set(elem));
                        cx.expect(start.span, set, s);
                        elem
                    }
                };
                if let Some(l) = cx.local_of(var) {
                    self.locals.insert(l, elem);
                }
                self.block_unit(cx, body);
                cx.intern(Ty::Unit)
            }
            ExprKind::Chain {
                head,
                entries,
                over,
            } => self.chain(cx, head, entries, over),
            ExprKind::AnonFn { params, ret, body } => {
                self.anonymous(cx, params, ret.as_ref(), body, None)
            }
            // Left out (Rule 7.26) or reported: nothing more.
            ExprKind::List(_) | ExprKind::Annotated { .. } | ExprKind::Elided | ExprKind::Error => {
                cx.error_ty()
            }
        }
    }

    /// `e` at a coercion site of type `want` (Rule 7.7). The site's type
    /// is passed inward: into the branches of an `if`, a `match` or a
    /// block, and into the components of a construction.
    pub(crate) fn expr_at(&mut self, cx: &mut Ctx, e: &Expr, want: TyId) -> TyId {
        if let Some(args) = self.as_action(cx, e) {
            // At a `Behavior` site they stand for a behavior (Rule 7.7).
            let behavior = cx.intern(Ty::Behavior);
            let w = cx.shallow(want);
            let fits = w == behavior
                || matches!(cx.types.get(w), Ty::Option(i) if cx.shallow(*i) == behavior);
            if fits {
                self.action_args(cx, args);
                self.exprs.push((e.span, want));
                return want;
            }
        }
        if cx.has_var(want) {
            let t = self.expr(cx, e);
            self.site(t, want, e.span);
            return t;
        }
        let t = self.expr_at_inner(cx, e, want);
        if t == want {
            self.exprs.push((e.span, want));
        }
        t
    }

    /// `expr_at` for a wanted type already determined. Returns `want`
    /// when the expression takes the site's type inward; otherwise the
    /// expression's own type, recorded where it was typed.
    fn expr_at_inner(&mut self, cx: &mut Ctx, e: &Expr, want: TyId) -> TyId {
        match &e.kind {
            ExprKind::If {
                cond,
                then,
                otherwise: Some(otherwise),
            } => {
                self.condition(cx, cond);
                self.block_at(cx, then, want);
                self.expr_at(cx, otherwise, want);
                want
            }
            ExprKind::Block(b) => {
                self.block_at(cx, b, want);
                want
            }
            ExprKind::Match { head, body } => {
                let h = self.expr(cx, head);
                for item in &body.items {
                    match &item.kind {
                        MatchItemKind::Branch(b) => {
                            self.pattern(cx, &b.pattern, h);
                            if let Some(g) = &b.guard {
                                self.condition(cx, g);
                            }
                            self.stmt_at(cx, &b.body, want);
                        }
                        MatchItemKind::Grid(g) => {
                            for cell in g.rows.iter().flatten() {
                                if let Cell::Expr(e) = cell {
                                    self.expr_at(cx, e, want);
                                }
                            }
                        }
                        MatchItemKind::Elided(_) => {}
                    }
                }
                want
            }
            ExprKind::Set(xs) => match cx.types.get(cx.shallow(want)).clone() {
                Ty::Set(elem) => {
                    for x in xs {
                        self.expr_at(cx, x, elem);
                    }
                    want
                }
                _ => self.synth_at(cx, e, want),
            },
            // An anonymous function takes its types from the site (Rule
            // 7.13).
            ExprKind::AnonFn { params, ret, body } => {
                let t = match cx.types.get(cx.shallow(want)).clone() {
                    Ty::Fn(ps, r) if ps.len() == params.len() => {
                        self.anonymous(cx, params, ret.as_ref(), body, Some((ps, r)))
                    }
                    _ => self.anonymous(cx, params, ret.as_ref(), body, None),
                };
                self.exprs.push((e.span, t));
                self.site(t, want, e.span);
                t
            }
            ExprKind::Call { callee, args }
                if matches!(cx.entity(callee.span), Entity::Vocab(Vocab::Some)) =>
            {
                match (cx.types.get(cx.shallow(want)).clone(), args.as_slice()) {
                    (Ty::Option(inner), [a]) if a.label.is_none() => {
                        self.expr_at(cx, &a.value, inner);
                        want
                    }
                    _ => self.synth_at(cx, e, want),
                }
            }
            _ => self.synth_at(cx, e, want),
        }
    }

    fn synth_at(&mut self, cx: &mut Ctx, e: &Expr, want: TyId) -> TyId {
        let t = self.expr(cx, e);
        self.site(t, want, e.span);
        t
    }

    fn condition(&mut self, cx: &mut Ctx, cond: &Expr) {
        let t = self.expr(cx, cond);
        let b = cx.intern(Ty::Bool);
        cx.expect(cond.span, b, t);
    }

    /// The type of a name, by what it refers to.
    fn value(&mut self, cx: &mut Ctx, span: Span) -> TyId {
        match cx.entity(span) {
            Entity::Local(l) => match self.locals.get(&l) {
                Some(&t) => t,
                None => {
                    // A pattern's binding typed before its use always has
                    // one; anything else is already reported.
                    let v = cx.fresh();
                    self.locals.insert(l, v);
                    v
                }
            },
            Entity::Const(d) | Entity::State(d) => match cx.decl_ty(d) {
                DeclTy::Value(t) => t,
                _ => cx.error_ty(),
            },
            Entity::Variant(t, i) => {
                if cx.info.defs[t.0 as usize].variants[i as usize].is_empty() {
                    cx.intern(Ty::Enum(t))
                } else {
                    // A variant with values is built by a call.
                    cx.report(span, DiagKind::NotAValue);
                    cx.error_ty()
                }
            }
            Entity::Constant(c) => cx.intern(match c {
                Constant::HostKey(_) => Ty::HostKey,
                Constant::Modifier(_) => Ty::Modifier,
                Constant::Consumer(_) => Ty::ConsumerControl,
                Constant::HostLed(_) => Ty::HostLed,
            }),
            Entity::Limit(l) => cx.intern(match l {
                Limit::IntMin | Limit::IntMax => Ty::Int,
                Limit::DurationMax => Ty::Duration,
            }),
            Entity::Key(k, _) => cx.intern(Ty::PhysicalKey(k)),
            Entity::Vocab(Vocab::None) => {
                let v = cx.fresh();
                cx.intern(Ty::Option(v))
            }
            Entity::Imported(m, i) => {
                let decl = cx.table.imported[m as usize].decl(i).map(|d| &d.kind);
                match decl {
                    Some(DeclKind::Const { ty: Some(t), .. }) => lower_builtin(cx.types, t),
                    // Imported function values come with types across
                    // modules (plan 3d).
                    Some(DeclKind::Fn { .. }) => {
                        cx.report(
                            span,
                            DiagKind::LeftOut {
                                feature: Feature::Imported,
                            },
                        );
                        cx.error_ty()
                    }
                    Some(DeclKind::Behavior { .. }) => {
                        cx.report(span, DiagKind::NotAValue);
                        cx.error_ty()
                    }
                    _ => {
                        cx.report(span, DiagKind::NotAValue);
                        cx.error_ty()
                    }
                }
            }
            Entity::LeftOut => {
                cx.report(
                    span,
                    DiagKind::LeftOut {
                        feature: Feature::Imported,
                    },
                );
                cx.error_ty()
            }
            // A function name used as a value (Rule 7.13).
            Entity::Fn(d) => match cx.decl_ty(d) {
                DeclTy::Callable { params, ret } => {
                    let ps = params.iter().map(|p| p.ty).collect();
                    cx.intern(Ty::Fn(ps, ret))
                }
                // On a call cycle, which Rule 7.16 reports.
                _ => cx.error_ty(),
            },
            // A behavior, block or keymap name is no function value; a
            // keymap appears as a name only in `main`, which `assembly`
            // checks.
            Entity::Behavior(_) | Entity::Block(_) | Entity::Keymap(_) => {
                cx.report(span, DiagKind::NotAValue);
                cx.error_ty()
            }
            Entity::Error => cx.error_ty(),

            _ => {
                cx.report(span, DiagKind::NotAValue);
                cx.error_ty()
            }
        }
    }

    fn field(&mut self, cx: &mut Ctx, span: Span, base: &Expr, name: &Name) -> TyId {
        // A qualified name (`Layer.Nav`, `HostKey.A`, `Int.MAX`).
        if cx.res.entities.contains_key(&span) {
            return self.value(cx, span);
        }
        match (&base.kind, cx.entity(base.span)) {
            (ExprKind::Name(_), Entity::Vocab(Vocab::Host)) => {
                if HOST_FIELDS.contains(&name.text.as_str()) {
                    return cx.intern(Ty::Bool);
                }
                cx.report(name.span, DiagKind::UnknownField);
                return cx.error_ty();
            }
            (ExprKind::Name(_), Entity::Encoder(k, _)) => {
                if name.text == "cw" || name.text == "ccw" {
                    return cx.intern(Ty::InputSource(k));
                }
                cx.report(name.span, DiagKind::UnknownField);
                return cx.error_ty();
            }
            _ => {}
        }
        let b = self.expr(cx, base);
        let result = cx.fresh();
        let d = Deferred::Field {
            base: b,
            name: name.text.clone(),
            result,
            span: name.span,
        };
        if !try_deferred(cx, &d) {
            self.deferred.push(d);
        }
        result
    }

    fn binary(&mut self, cx: &mut Ctx, span: Span, op: BinOp, lhs: &Expr, rhs: &Expr) -> TyId {
        let l = self.expr(cx, lhs);
        // `x + y` on key intents: when either operand is a host key, a
        // modifier or a key intent, both are coercion sites of type
        // `KeyIntent` (Rules 3.12, 7.7).
        let intent_like = |cx: &Ctx, t: TyId| {
            matches!(
                cx.types.get(cx.shallow(t)),
                Ty::HostKey | Ty::Modifier | Ty::KeyIntent
            )
        };
        if op == BinOp::Add && intent_like(cx, l) {
            let ki = cx.intern(Ty::KeyIntent);
            self.site(l, ki, lhs.span);
            self.expr_at(cx, rhs, ki);
            return ki;
        }
        let r = self.expr(cx, rhs);
        if op == BinOp::Add && intent_like(cx, r) {
            let ki = cx.intern(Ty::KeyIntent);
            self.site(l, ki, lhs.span);
            self.site(r, ki, rhs.span);
            return ki;
        }
        match op {
            BinOp::Or | BinOp::And => {
                let b = cx.intern(Ty::Bool);
                cx.expect(lhs.span, b, l);
                cx.expect(rhs.span, b, r);
                b
            }
            BinOp::Eq | BinOp::Ne => {
                // Two values of one type, never coerced (Rule 7.12).
                cx.expect(rhs.span, l, r);
                let d = Deferred::Equality { ty: l, span };
                if !try_deferred(cx, &d) {
                    self.deferred.push(d);
                }
                cx.intern(Ty::Bool)
            }
            BinOp::In => {
                let set = cx.intern(Ty::Set(l));
                cx.expect(rhs.span, set, r);
                cx.intern(Ty::Bool)
            }
            _ => {
                let result = cx.fresh();
                let d = Deferred::Op {
                    op,
                    l,
                    r,
                    result,
                    span,
                };
                if !try_deferred(cx, &d) {
                    self.deferred.push(d);
                }
                result
            }
        }
    }

    fn call(&mut self, cx: &mut Ctx, span: Span, callee: &Expr, args: &[Arg]) -> TyId {
        // A name of a declaration, or a qualified one, is called by its
        // signature; anything else is a value of function type (Rule
        // 7.13): a parameter, a local, a constant, a field.
        let named = match &callee.kind {
            ExprKind::Name(_) => !matches!(
                cx.entity(callee.span),
                Entity::Local(_) | Entity::Const(_) | Entity::State(_)
            ),
            ExprKind::Field { .. } => cx.res.entities.contains_key(&callee.span),
            _ => false,
        };
        if !named {
            return self.call_value(cx, span, callee, args);
        }
        let entity = cx.entity(callee.span);
        let sig = match entity {
            Entity::Fn(d) | Entity::Behavior(d) | Entity::Block(d) | Entity::Keymap(d) => {
                match cx.decl_ty(d) {
                    DeclTy::Callable { params, ret } => Some((params, ret)),
                    _ => None,
                }
            }
            Entity::Imported(m, i) => {
                let sig = imported_signature(cx, m, i, callee.span);
                // The lowering places arguments with it.
                if let Some((params, ret)) = &sig {
                    cx.typed.imported.insert(
                        (m, i),
                        DeclTy::Callable {
                            params: params.clone(),
                            ret: *ret,
                        },
                    );
                }
                sig
            }
            Entity::LeftOut => {
                cx.report(
                    callee.span,
                    DiagKind::LeftOut {
                        feature: Feature::Imported,
                    },
                );
                None
            }
            Entity::Variant(t, i) => {
                let params = cx.info.defs[t.0 as usize].variants[i as usize]
                    .iter()
                    .map(|&ty| ParamTy {
                        label: String::new(),
                        name_span: callee.span,
                        ty,
                    })
                    .collect();
                let ret = cx.intern(Ty::Enum(t));
                Some((params, ret))
            }
            Entity::Vocab(v) => return self.vocab_call(cx, span, callee.span, v, args),
            Entity::Error => None,
            _ => {
                cx.report(callee.span, DiagKind::NotAValue);
                None
            }
        };
        let Some((params, ret)) = sig else {
            for a in args {
                self.expr(cx, &a.value);
            }
            return cx.error_ty();
        };
        self.arguments(cx, span, &params, args);
        ret
    }

    /// An anonymous function (Rule 7.13): its parameters take their
    /// written types, else those of `given` (the site's function type),
    /// else variables the body determines; its body is typed as a
    /// function's, with its own result.
    fn anonymous(
        &mut self,
        cx: &mut Ctx,
        params: &[Param],
        ret: Option<&Type>,
        body: &Block,
        given: Option<(Vec<TyId>, TyId)>,
    ) -> TyId {
        let typed = self.params(cx, params);
        let mut ps = Vec::with_capacity(typed.len());
        for (i, p) in typed.iter().enumerate() {
            if let Some((want, _)) = &given {
                cx.expect(p.name_span, want[i], p.ty);
            }
            ps.push(p.ty);
        }
        let r = match (ret, &given) {
            (Some(t), _) => cx.annotation(t),
            (None, Some((_, r))) => *r,
            (None, None) => cx.fresh(),
        };
        let outer = self.ret.replace(r);
        self.block_at(cx, body, r);
        self.ret = outer;
        if let (Some(t), Some((_, want))) = (ret, &given) {
            let written = cx.annotation(t);
            cx.expect(body.span, *want, written);
        }
        cx.intern(Ty::Fn(ps, r))
    }

    /// A call through a value of function type: its arguments are
    /// positional, since a function type has no labels.
    fn call_value(&mut self, cx: &mut Ctx, span: Span, callee: &Expr, args: &[Arg]) -> TyId {
        let t = self.expr(cx, callee);
        let t = cx.shallow(t);
        let (params, ret) = match cx.types.get(t).clone() {
            Ty::Fn(ps, r) => (ps, r),
            Ty::Var(_) => {
                let ps: Vec<TyId> = args.iter().map(|_| cx.fresh()).collect();
                let r = cx.fresh();
                let f = cx.intern(Ty::Fn(ps.clone(), r));
                cx.expect(callee.span, f, t);
                (ps, r)
            }
            Ty::Error => {
                for a in args {
                    self.expr(cx, &a.value);
                }
                return cx.error_ty();
            }
            _ => {
                cx.report(callee.span, DiagKind::NotAValue);
                for a in args {
                    self.expr(cx, &a.value);
                }
                return cx.error_ty();
            }
        };
        let params: Vec<ParamTy> = params
            .into_iter()
            .map(|ty| ParamTy {
                label: String::new(),
                name_span: callee.span,
                ty,
            })
            .collect();
        self.arguments(cx, span, &params, args);
        ret
    }

    /// Matches arguments to parameters (Rule 11.12): positional ones
    /// first, in order, then named ones in any order. Each argument is a
    /// coercion site of its parameter's type.
    pub(crate) fn arguments(&mut self, cx: &mut Ctx, span: Span, params: &[ParamTy], args: &[Arg]) {
        let mut filled = vec![false; params.len()];
        let mut seen_named = false;
        let before = cx.out.len();
        let mut next = 0;
        for a in args {
            let slot = match &a.label {
                None if seen_named => {
                    cx.report(a.value.span, DiagKind::PositionalAfterNamed);
                    None
                }
                None => {
                    let i = next;
                    next += 1;
                    if i >= params.len() {
                        cx.report(a.value.span, DiagKind::TooManyArguments);
                        None
                    } else {
                        Some(i)
                    }
                }
                Some(label) => {
                    seen_named = true;
                    match params.iter().position(|p| p.label == label.text) {
                        Some(i) => Some(i),
                        None => {
                            cx.report(label.span, DiagKind::UnknownArgument);
                            None
                        }
                    }
                }
            };
            match slot {
                Some(i) if filled[i] => {
                    cx.report(a.value.span, DiagKind::DuplicateArgument);
                    self.expr(cx, &a.value);
                }
                Some(i) => {
                    filled[i] = true;
                    self.expr_at(cx, &a.value, params[i].ty);
                }
                None => {
                    self.expr(cx, &a.value);
                }
            }
        }
        // A missing argument after a misplaced one says it again.
        let reported = cx.out.len() > before;
        for (i, p) in params.iter().enumerate() {
            if !filled[i] && !reported {
                cx.report(span, DiagKind::MissingArgument { param: p.name_span });
            }
        }
    }

    /// The built-in functions and constructors of the language.
    fn vocab_call(
        &mut self,
        cx: &mut Ctx,
        span: Span,
        callee: Span,
        v: Vocab,
        args: &[Arg],
    ) -> TyId {
        let one = |b: &mut Body, cx: &mut Ctx, want: Option<TyId>| -> TyId {
            match args {
                [a] if a.label.is_none() => match want {
                    Some(w) => b.expr_at(cx, &a.value, w),
                    None => b.expr(cx, &a.value),
                },
                _ => {
                    for a in args {
                        b.expr(cx, &a.value);
                    }
                    cx.report(span, DiagKind::TooManyArguments);
                    cx.error_ty()
                }
            }
        };
        match v {
            Vocab::Some => {
                let t = one(self, cx, None);
                cx.intern(Ty::Option(t))
            }
            Vocab::Kb => {
                let ki = cx.intern(Ty::KeyIntent);
                one(self, cx, Some(ki));
                cx.intern(Ty::Output)
            }
            Vocab::Consumer => {
                let cc = cx.intern(Ty::ConsumerControl);
                one(self, cx, Some(cc));
                cx.intern(Ty::Output)
            }
            Vocab::Key => match cx.table.program_keyset {
                Some(k) => {
                    let pk = cx.intern(Ty::PhysicalKey(k));
                    one(self, cx, Some(pk));
                    cx.intern(Ty::InputSource(k))
                }
                None => {
                    one(self, cx, None);
                    cx.error_ty()
                }
            },
            Vocab::Half => {
                let t = one(self, cx, None);
                let t = cx.shallow(t);
                match cx.types.get(t).clone() {
                    Ty::PhysicalKey(k) => {
                        if cx.table.keysets[k.0 as usize].halves.is_empty() {
                            cx.report(callee, DiagKind::NoHalves);
                            return cx.error_ty();
                        }
                        cx.intern(Ty::Half(k))
                    }
                    Ty::Error => cx.error_ty(),
                    _ => {
                        let want = self.any_physical_key(cx);
                        cx.mismatch(span, want, t);
                        cx.error_ty()
                    }
                }
            }
            // `base_value(x)` has the type of `x`, a state variable (Rule
            // 6.7); names check that it is one.
            Vocab::BaseValue => one(self, cx, None),
            Vocab::Size => {
                let elem = cx.fresh();
                let set = cx.intern(Ty::Set(elem));
                let t = one(self, cx, None);
                cx.expect(span, set, t);
                cx.intern(Ty::Int)
            }
            Vocab::Intent => {
                // `intent(k, add: a, suppress: s)` (Rule 3.12).
                let hk = cx.intern(Ty::HostKey);
                let key = cx.intern(Ty::Option(hk));
                let m = cx.intern(Ty::Modifier);
                let mods = cx.intern(Ty::Set(m));
                for (i, a) in args.iter().enumerate() {
                    let want = match (i, a.label.as_ref().map(|l| l.text.as_str())) {
                        (0, None) => key,
                        (_, Some("add")) | (_, Some("suppress")) => mods,
                        _ => {
                            cx.report(a.value.span, DiagKind::UnknownArgument);
                            self.expr(cx, &a.value);
                            continue;
                        }
                    };
                    self.expr_at(cx, &a.value, want);
                }
                cx.intern(Ty::KeyIntent)
            }
            Vocab::Bootloader | Vocab::Reset => {
                // No type (Rule 7.7): here a value is wanted.
                cx.report(callee, DiagKind::NoType);
                self.action_args(cx, args);
                cx.error_ty()
            }
            Vocab::None | Vocab::Host => {
                cx.report(callee, DiagKind::NotAValue);
                for a in args {
                    self.expr(cx, &a.value);
                }
                cx.error_ty()
            }
        }
    }

    /// Rule 6.9's arguments are checked with effects (plan 3b).
    fn action_args(&mut self, cx: &mut Ctx, args: &[Arg]) {
        for a in args {
            self.expr(cx, &a.value);
        }
    }

    /// `bootloader(…)` or `reset()`, which have no type: the arguments
    /// if `e` is one.
    fn as_action<'e>(&self, cx: &Ctx, e: &'e Expr) -> Option<&'e [Arg]> {
        match &e.kind {
            ExprKind::Call { callee, args }
                if matches!(
                    cx.entity(callee.span),
                    Entity::Vocab(Vocab::Bootloader | Vocab::Reset)
                ) =>
            {
                Some(args)
            }
            _ => None,
        }
    }

    /// `e` as a statement, whose value is not used: `bootloader(…)` and
    /// `reset()` may stand there, also as branches of an `if`, a `match`
    /// or a wait in that position.
    pub(crate) fn expr_stmt(&mut self, cx: &mut Ctx, e: &Expr) {
        if let Some(args) = self.as_action(cx, e) {
            self.action_args(cx, args);
            cx.typed.actions.insert(e.span);
            return;
        }
        match &e.kind {
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                self.condition(cx, cond);
                self.block_unit(cx, then);
                if let Some(o) = otherwise {
                    self.expr_stmt(cx, o);
                }
            }
            ExprKind::Block(b) => self.block_unit(cx, b),
            ExprKind::Match { head, body } => {
                let h = self.expr(cx, head);
                for item in &body.items {
                    match &item.kind {
                        MatchItemKind::Branch(b) => {
                            self.pattern(cx, &b.pattern, h);
                            if let Some(g) = &b.guard {
                                self.condition(cx, g);
                            }
                            self.stmt_unit(cx, &b.body);
                        }
                        MatchItemKind::Grid(g) => {
                            for cell in g.rows.iter().flatten() {
                                if let Cell::Expr(e) = cell {
                                    self.expr(cx, e);
                                }
                            }
                        }
                        MatchItemKind::Elided(_) => {}
                    }
                }
            }
            ExprKind::Wait { branches, .. } => {
                for b in branches {
                    for o in &b.outcomes {
                        self.outcome(cx, o);
                    }
                    if let Some(g) = &b.guard {
                        self.condition(cx, g);
                    }
                    self.stmt_unit(cx, &b.body);
                }
            }
            _ => {
                self.expr(cx, e);
            }
        }
    }

    fn any_physical_key(&mut self, cx: &mut Ctx) -> TyId {
        match cx.table.program_keyset {
            Some(k) => cx.intern(Ty::PhysicalKey(k)),
            None => cx.error_ty(),
        }
    }

    fn record(&mut self, cx: &mut Ctx, span: Span, path: &[Name], fields: &[(Name, Expr)]) -> TyId {
        let path_span = match path {
            [n] => n.span,
            [a, b] => a.span.to(b.span),
            _ => span,
        };
        match cx.entity(path_span) {
            Entity::Type(t) if cx.table.types[t.0 as usize].is_record => {
                let defs = cx.info.defs[t.0 as usize].fields.clone();
                let mut given = Vec::new();
                for (label, value) in fields {
                    match defs.iter().find(|(f, _)| *f == label.text) {
                        Some(&(_, ty)) => {
                            given.push(label.text.clone());
                            self.expr_at(cx, value, ty);
                        }
                        None => {
                            cx.report(label.span, DiagKind::UnknownField);
                            self.expr(cx, value);
                        }
                    }
                }
                for (f, _) in &defs {
                    if !given.contains(f) {
                        cx.report(span, DiagKind::MissingField);
                    }
                }
                cx.intern(Ty::Record(t))
            }
            Entity::BuiltinType(crate::builtins::BuiltinType::Firmware) => {
                // `main`'s fields are checked with the program (plan 3c).
                cx.intern(Ty::Firmware)
            }
            Entity::Error => cx.error_ty(),
            _ => {
                cx.report(path_span, DiagKind::NotAValue);
                for (_, value) in fields {
                    self.expr(cx, value);
                }
                cx.error_ty()
            }
        }
    }

    /// A `match` that is not at a coercion site: its branches have one
    /// type (Rule 7.7).
    fn match_value(&mut self, cx: &mut Ctx, body: &MatchBody, head: TyId) -> TyId {
        let result = cx.fresh();
        for item in &body.items {
            if let MatchItemKind::Branch(b) = &item.kind {
                self.pattern(cx, &b.pattern, head);
                if let Some(g) = &b.guard {
                    self.condition(cx, g);
                }
                if let Some((t, span)) = self.stmt_value(cx, &b.body) {
                    cx.expect(span, result, t);
                }
            }
            // A grid's cells are the values for the keys (Rule 8.3).
            if let MatchItemKind::Grid(g) = &item.kind {
                for cell in g.rows.iter().flatten() {
                    if let Cell::Expr(e) = cell {
                        let t = self.expr(cx, e);
                        cx.expect(e.span, result, t);
                    }
                }
            }
        }
        result
    }

    /// Keymap and base-block entries: each a coercion site of `want`.
    pub(crate) fn match_entries(&mut self, cx: &mut Ctx, body: &MatchBody, head: TyId, want: TyId) {
        for item in &body.items {
            match &item.kind {
                MatchItemKind::Branch(b) => {
                    self.pattern(cx, &b.pattern, head);
                    if let Some(g) = &b.guard {
                        self.condition(cx, g);
                    }
                    self.stmt_at(cx, &b.body, want);
                }
                MatchItemKind::Grid(g) => {
                    for cell in g.rows.iter().flatten() {
                        if let Cell::Expr(e) = cell {
                            self.expr_at(cx, e, want);
                        }
                    }
                }
                MatchItemKind::Elided(_) => {}
            }
        }
    }

    fn wait(&mut self, cx: &mut Ctx, branches: &[WaitBranch]) -> TyId {
        let result = cx.fresh();
        for b in branches {
            for o in &b.outcomes {
                self.outcome(cx, o);
            }
            if let Some(g) = &b.guard {
                self.condition(cx, g);
            }
            if let Some((t, span)) = self.stmt_value(cx, &b.body) {
                cx.expect(span, result, t);
            }
        }
        result
    }

    /// Rule 7.19: an outcome's pattern is on `InputSource` (a physical key
    /// standing for `Key(k)`); `began`/`ended` bind an `Output`; `led`'s
    /// pattern is on `HostLed`.
    fn outcome(&mut self, cx: &mut Ctx, o: &Outcome) {
        match o {
            Outcome::Press(s) | Outcome::Release(s) => {
                let source = cx.program_input_source();
                match s {
                    Subject::Other(Some(p)) | Subject::Deferred(Some(p)) | Subject::Pattern(p) => {
                        self.pattern(cx, p, source)
                    }
                    Subject::SelfValue | Subject::Other(None) | Subject::Deferred(None) => {}
                }
            }
            Outcome::After(e) => {
                let d = cx.intern(Ty::Duration);
                let t = self.expr(cx, e);
                cx.expect(e.span, d, t);
            }
            Outcome::Began(p) | Outcome::Ended(p) => {
                let out = cx.intern(Ty::Output);
                self.pattern(cx, p, out);
            }
            Outcome::Led(p, _) => {
                let led = cx.intern(Ty::HostLed);
                self.pattern(cx, p, led);
            }
            Outcome::Full | Outcome::Suspend | Outcome::Resume | Outcome::Elided => {}
        }
    }

    /// Checks `p` against the type `ty` of the value it matches, and
    /// types its bindings.
    pub(crate) fn pattern(&mut self, cx: &mut Ctx, p: &Pattern, ty: TyId) {
        match &p.kind {
            PatternKind::Wildcard | PatternKind::Elided | PatternKind::Error => {}
            PatternKind::Bind(n) => {
                if let Some(l) = cx.local_of(n) {
                    self.locals.insert(l, ty);
                }
            }
            PatternKind::Int(_) => self.pattern_is(cx, p.span, ty, Ty::Int),
            PatternKind::Duration(_) => self.pattern_is(cx, p.span, ty, Ty::Duration),
            PatternKind::Bool(_) => self.pattern_is(cx, p.span, ty, Ty::Bool),
            PatternKind::Unit => self.pattern_is(cx, p.span, ty, Ty::Unit),
            PatternKind::Or(ps) => ps.iter().for_each(|q| self.pattern(cx, q, ty)),
            PatternKind::Path { args, .. } => self.path_pattern(cx, p.span, args.as_deref(), ty),
            PatternKind::Record { path, fields } => {
                let span = match path.as_slice() {
                    [n] => n.span,
                    [a, b] => a.span.to(b.span),
                    _ => p.span,
                };
                match cx.entity(span) {
                    Entity::Type(t) if cx.table.types[t.0 as usize].is_record => {
                        let rec = cx.intern(Ty::Record(t));
                        cx.expect(p.span, ty, rec);
                        let defs = cx.info.defs[t.0 as usize].fields.clone();
                        for (label, sub) in fields {
                            let Some(&(_, fty)) = defs.iter().find(|(f, _)| *f == label.text)
                            else {
                                cx.report(label.span, DiagKind::UnknownField);
                                continue;
                            };
                            match sub {
                                Some(sub) => self.pattern(cx, sub, fty),
                                None => {
                                    if let Some(l) = cx.local_of(label) {
                                        self.locals.insert(l, fty);
                                    }
                                }
                            }
                        }
                    }
                    Entity::Error => {}
                    _ => cx.report(span, DiagKind::NotAValue),
                }
            }
        }
    }

    fn pattern_is(&mut self, cx: &mut Ctx, span: Span, ty: TyId, t: Ty) {
        let t = cx.intern(t);
        cx.expect(span, ty, t);
    }

    fn path_pattern(&mut self, cx: &mut Ctx, span: Span, args: Option<&[Pattern]>, ty: TyId) {
        let none: &[Pattern] = &[];
        let args_or_none = args.unwrap_or(none);
        match cx.entity(span) {
            Entity::Variant(t, i) => {
                let e = cx.intern(Ty::Enum(t));
                cx.expect(span, ty, e);
                let values = cx.info.defs[t.0 as usize].variants[i as usize].clone();
                for (a, v) in args_or_none.iter().zip(values) {
                    self.pattern(cx, a, v);
                }
            }
            Entity::Key(k, _) => {
                // A physical key matches itself, or stands for `Key(k)` on
                // an input source (Rules 8.2, 7.19).
                let t = cx.shallow(ty);
                if !matches!(cx.types.get(t), Ty::InputSource(j) if *j == k) {
                    let pk = cx.intern(Ty::PhysicalKey(k));
                    cx.expect(span, ty, pk);
                }
            }
            Entity::Encoder(k, _) => {
                let src = cx.intern(Ty::InputSource(k));
                cx.expect(span, ty, src);
            }
            Entity::Constant(_) | Entity::Limit(_) | Entity::Const(_) => {
                let t = self.value(cx, span);
                cx.expect(span, ty, t);
            }
            Entity::Vocab(v) => self.vocab_pattern(cx, span, v, args_or_none, ty),
            Entity::Error => {}
            _ => cx.report(span, DiagKind::NotAValue),
        }
    }

    fn vocab_pattern(&mut self, cx: &mut Ctx, span: Span, v: Vocab, args: &[Pattern], ty: TyId) {
        let (outer, inner) = match v {
            Vocab::Some | Vocab::None => {
                let inner = cx.fresh();
                (cx.intern(Ty::Option(inner)), Some(inner))
            }
            Vocab::Kb => (cx.intern(Ty::Output), Some(cx.intern(Ty::KeyIntent))),
            Vocab::Consumer => (cx.intern(Ty::Output), Some(cx.intern(Ty::ConsumerControl))),
            Vocab::Key => match cx.table.program_keyset {
                Some(k) => (
                    cx.intern(Ty::InputSource(k)),
                    Some(cx.intern(Ty::PhysicalKey(k))),
                ),
                None => return,
            },
            _ => {
                cx.report(span, DiagKind::NotAValue);
                return;
            }
        };
        cx.expect(span, ty, outer);
        if let (Some(inner), [a]) = (inner, args) {
            self.pattern(cx, a, inner);
        }
    }
}

/// Decides a deferred constraint if its types are known; true when it
/// is decided (reported or satisfied).
pub(super) fn try_deferred(cx: &mut Ctx, d: &Deferred) -> bool {
    match d {
        Deferred::Field {
            base,
            name,
            result,
            span,
        } => {
            let b = cx.shallow(*base);
            let field = match cx.types.get(b).clone() {
                Ty::Var(_) => return false,
                Ty::Error => None,
                Ty::Record(t) => match field_of(cx, t, name) {
                    Some(f) => Some(f),
                    None => {
                        cx.report(*span, DiagKind::UnknownField);
                        None
                    }
                },
                Ty::KeyIntent => key_intent_field(cx, name).or_else(|| {
                    cx.report(*span, DiagKind::UnknownField);
                    None
                }),
                _ => {
                    cx.report(*span, DiagKind::UnknownField);
                    None
                }
            };
            let f = field.unwrap_or_else(|| cx.error_ty());
            cx.unify(*result, f);
            true
        }
        Deferred::Equality { ty, span } => {
            if cx.has_var(*ty) {
                return false;
            }
            let t = cx.zonk(*ty);
            if !cx.is_error(t) && !cx.info.has_equality(cx.types, t) {
                let ty = cx.describe(t);
                cx.report(*span, DiagKind::NoEquality { ty });
            }
            true
        }
        Deferred::Op {
            op,
            l,
            r,
            result,
            span,
        } => op_rule(cx, *op, *l, *r, *result, *span),
    }
}

fn field_of(cx: &Ctx, t: TypeId, name: &str) -> Option<TyId> {
    cx.info.defs[t.0 as usize]
        .fields
        .iter()
        .find(|(f, _)| f == name)
        .map(|&(_, ty)| ty)
}

/// `KeyIntent`'s fields (Rule 7.3).
fn key_intent_field(cx: &mut Ctx, name: &str) -> Option<TyId> {
    match name {
        "key" => {
            let hk = cx.intern(Ty::HostKey);
            Some(cx.intern(Ty::Option(hk)))
        }
        "add" | "suppress" => {
            let m = cx.intern(Ty::Modifier);
            Some(cx.intern(Ty::Set(m)))
        }
        _ => None,
    }
}

/// The operators on `Int` (Rule 7.8), `Duration` (Rules 3.3, 7.9) and
/// sets (Rule 7.11); `+` on key intents is typed where it is met.
fn op_rule(cx: &mut Ctx, op: BinOp, l: TyId, r: TyId, result: TyId, span: Span) -> bool {
    let (ls, rs) = (cx.shallow(l), cx.shallow(r));
    let (lt, rt) = (cx.types.get(ls).clone(), cx.types.get(rs).clone());
    if matches!(lt, Ty::Error) || matches!(rt, Ty::Error) {
        let e = cx.error_ty();
        cx.unify(result, e);
        return true;
    }
    let int = cx.intern(Ty::Int);
    let dur = cx.intern(Ty::Duration);
    let boolean = cx.intern(Ty::Bool);
    use BinOp::*;
    let out: Option<TyId> = match (op, &lt, &rt) {
        // Comparisons: integers or durations.
        (Lt | Le | Gt | Ge, Ty::Int, _) | (Lt | Le | Gt | Ge, _, Ty::Int) => {
            (cx.unify(ls, int) && cx.unify(rs, int)).then_some(boolean)
        }
        (Lt | Le | Gt | Ge, Ty::Duration, _) | (Lt | Le | Gt | Ge, _, Ty::Duration) => {
            (cx.unify(ls, dur) && cx.unify(rs, dur)).then_some(boolean)
        }
        // `+` and `-` on integers, on durations; `-` on sets.
        (Add | Sub, Ty::Int, Ty::Int) => Some(int),
        (Add | Sub, Ty::Duration, Ty::Duration) => Some(dur),
        (Sub | Union | Inter, Ty::Set(_), _) | (Sub | Union | Inter, _, Ty::Set(_)) => {
            cx.unify(ls, rs).then_some(ls)
        }
        (Mul, Ty::Int, Ty::Int) => Some(int),
        (Mul, Ty::Duration, Ty::Int) | (Mul, Ty::Int, Ty::Duration) => Some(dur),
        (Div | Rem, Ty::Int, Ty::Int) => Some(int),
        // One side known, the other not yet: what the known side allows.
        (Add | Sub | Mul | Div | Rem, Ty::Int, Ty::Var(_)) if op != Mul => {
            cx.unify(rs, int).then_some(int)
        }
        (Add | Sub | Mul | Div | Rem, Ty::Var(_), Ty::Int) if op != Mul => {
            cx.unify(ls, int).then_some(int)
        }
        (Add | Sub, Ty::Duration, Ty::Var(_)) => cx.unify(rs, dur).then_some(dur),
        (Add | Sub, Ty::Var(_), Ty::Duration) => cx.unify(ls, dur).then_some(dur),
        (_, Ty::Var(_), _) | (_, _, Ty::Var(_)) => return false,
        _ => None,
    };
    match out {
        Some(t) => {
            cx.unify(result, t);
        }
        None => {
            let left = cx.describe(ls);
            let right = cx.describe(rs);
            cx.report(span, DiagKind::BadOperands { op, left, right });
            let e = cx.error_ty();
            cx.unify(result, e);
        }
    }
    true
}

/// The signature of an imported function or behavior, from its written
/// types (an exported declaration writes them, Rule 7.6).
fn imported_signature(cx: &mut Ctx, m: u32, i: u32, span: Span) -> Option<(Vec<ParamTy>, TyId)> {
    let (params, ret) = match cx.table.imported[m as usize].decl(i).map(|d| &d.kind) {
        Some(DeclKind::Behavior { params, .. }) => (params, None),
        Some(DeclKind::Fn { params, ret, .. }) => (params, ret.as_ref()),
        _ => {
            cx.report(span, DiagKind::NotAValue);
            return None;
        }
    };
    let params = params
        .iter()
        .map(|p| ParamTy {
            label: p.label.as_ref().unwrap_or(&p.name).text.clone(),
            // The parameter is in another module's text.
            name_span: span,
            ty: match &p.ty {
                Some(t) => lower_builtin(cx.types, t),
                None => cx.error_ty(),
            },
        })
        .collect::<Vec<_>>();
    let ret = match ret {
        Some(t) => lower_builtin(cx.types, t),
        None if matches!(
            cx.table.imported[m as usize].decl(i).map(|d| &d.kind),
            Some(DeclKind::Behavior { .. })
        ) =>
        {
            cx.intern(Ty::Behavior)
        }
        None => cx.intern(Ty::Unit),
    };
    Some((params, ret))
}
