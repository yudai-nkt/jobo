//! Features of later steps (Rule 7.26): a program that uses one is an
//! error naming it. The gate walks the tree before name resolution and
//! tells the later passes what to leave alone, so that nothing else is
//! reported about a left-out construct.

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use crate::diag::{DiagKind, Diagnostic};
use crate::modules;

/// A construct of a later step of `docs/implementation/order.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// `state` (Rule 3.6).
    State,
    /// `resident` (Rule 3.10).
    Resident,
    /// `layer` blocks (Rule 8.6).
    LayerBlock,
    /// `chain … over …` (Rule 8.7).
    LayerChain,
    /// `scoped x |= s` (Rule 8.8).
    ScopedAdd,
    /// `mapping` (Rule 5.16).
    Mapping,
    /// `defer await`, `deferred`, `full` (Rules 5.6, 5.7, 5.13).
    Defer,
    /// `become` (Rule 5.10).
    Become,
    /// `tap` of a behavior, which is a `become` (Rules 5.10, 5.11). The
    /// operand's type tells, so the lowering reports it, not the gate.
    TapBehavior,
    /// `test` blocks (Rules 6.12, 10.15).
    TestBlock,
    /// `fn(…) { … }` as a value (Rule 7.13).
    AnonymousFunction,
    /// `(T) -> U` (Rule 7.13).
    FunctionType,
    /// A function or behavior name used as a value, not called (Rule 7.13).
    FunctionValue,
    /// `export` (Rule 10.4).
    Export,
    /// An import of a module outside the standard library and the
    /// package `intrinsic` (Rule 10.3).
    UserImport,
    /// An imported declaration that uses a feature of a later step, or
    /// that this implementation cannot run.
    Imported,
    /// A construct this implementation checks but cannot run yet.
    NotRun,
    /// `@expect`, `@promote` (Rule 7.25).
    Annotation,
    /// A `keyset` declaration (Rules 10.6, 10.7).
    Keyset,
    /// `began` and `ended` outcomes (Rule 5.15).
    ClaimChange,
    /// Split halves (Rule 4.10).
    SplitHalves,
    /// Round-robin matrices (Rule 4.7).
    RoundRobin,
    /// `deferral_capacity` in `main` (Rule 5.13).
    DeferralCapacity,
}

/// What the later passes leave alone.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    /// Per top-level item: the whole declaration is left out; its name,
    /// if any, refers to nothing that can be checked.
    pub declaration: Vec<bool>,
    /// Per top-level item: the declaration's body uses a left-out
    /// construct, so it is not checked.
    pub body: Vec<bool>,
    /// Per import: it brings in nothing that can be checked.
    pub import: Vec<bool>,
}

/// `imported`: the module is one the program imports, whose `export`s
/// are what makes it usable; in the entry module, `export` is left out
/// (Rule 10.4 comes with several user modules).
pub(crate) fn gate(module: &Module, imported: bool, out: &mut Vec<Diagnostic>) -> Gate {
    let mut g = Gate::default();
    for import in &module.imports {
        let path: Vec<&str> = import.path.iter().map(|n| n.text.as_str()).collect();
        // One entry module with imports of the standard library and of
        // the implementation's package (order.md's step 1); what an
        // imported declaration uses is noted when it is loaded
        // (`modules`).
        let left_out = (!matches!(path.first(), Some(&"std" | &modules::INTRINSIC)))
            .then_some(Feature::UserImport);
        if let Some(feature) = left_out {
            report(out, import.span, feature);
        }
        g.import.push(left_out.is_some());
    }
    for item in &module.items {
        let mut walk = Walk {
            out: &mut *out,
            found: false,
            imported,
        };
        let declaration = match item {
            TopItem::Test(t) => {
                walk.report(t.span, Feature::TestBlock);
                true
            }
            TopItem::Elided(_) => false,
            TopItem::Decl(d) => walk.decl(d),
        };
        let body = walk.found;
        g.declaration.push(declaration);
        g.body.push(body);
    }
    g
}

fn report(out: &mut Vec<Diagnostic>, span: Span, feature: Feature) {
    out.push(Diagnostic::new(span, DiagKind::LeftOut { feature }));
}

struct Walk<'a> {
    out: &'a mut Vec<Diagnostic>,
    /// A left-out construct was found in the current declaration.
    found: bool,
    imported: bool,
}

impl Walk<'_> {
    fn report(&mut self, span: Span, feature: Feature) {
        self.found = true;
        report(self.out, span, feature);
    }

    /// Reports what `d` uses; true when the whole declaration is left out.
    fn decl(&mut self, d: &Decl) -> bool {
        if let Some(a) = d.annotations.first() {
            self.report(a.span, Feature::Annotation);
        }
        let whole = match &d.kind {
            DeclKind::Resident { .. } => Some(Feature::Resident),
            DeclKind::Layer { .. } => Some(Feature::LayerBlock),
            DeclKind::Mapping { .. } => Some(Feature::Mapping),
            DeclKind::Keyset { .. } => Some(Feature::Keyset),
            _ => None,
        };
        if let Some(feature) = whole {
            self.report(d.span, feature);
            return true;
        }
        if d.export && !self.imported {
            self.report(d.span, Feature::Export);
        }
        match &d.kind {
            DeclKind::Type { body, .. } => match body {
                TypeBody::Variants(vs) => {
                    vs.iter().flat_map(|v| &v.fields).for_each(|t| self.ty(t))
                }
                TypeBody::Record(fs) => fs.iter().for_each(|f| self.ty(&f.ty)),
            },
            DeclKind::Const { ty, value, .. } => {
                if let Some(t) = ty {
                    self.ty(t);
                }
                self.expr(value);
            }
            DeclKind::State { ty, value, .. } => {
                self.ty(ty);
                self.expr(value);
            }
            DeclKind::Main { value } => self.expr(value),
            DeclKind::Fn {
                params, ret, body, ..
            } => {
                self.params(params);
                if let Some(t) = ret {
                    self.ty(t);
                }
                self.block(body);
            }
            DeclKind::Behavior { params, body, .. } => {
                self.params(params);
                self.block(body);
            }
            DeclKind::Keymap { form, .. } => match form {
                KeymapForm::Match { param, body } => {
                    self.params(param.as_slice());
                    self.match_body(body);
                }
                KeymapForm::Expr { params, value } => {
                    self.params(params);
                    self.expr(value);
                }
            },
            DeclKind::Base { param, body, .. } => {
                self.params(param.as_slice());
                self.match_body(body);
            }
            DeclKind::Bind { target, value } => {
                self.expr(target);
                self.expr(value);
            }
            DeclKind::Hardware { parts, .. }
            | DeclKind::Board { parts, .. }
            | DeclKind::Connector { parts, .. } => self.parts(parts),
            DeclKind::Resident { .. }
            | DeclKind::Layer { .. }
            | DeclKind::Mapping { .. }
            | DeclKind::Keyset { .. } => {}
        }
        false
    }

    fn params(&mut self, params: &[Param]) {
        for p in params {
            if let Some(t) = &p.ty {
                self.ty(t);
            }
        }
    }

    fn ty(&mut self, t: &Type) {
        match t {
            Type::Fn { span, .. } => self.report(*span, Feature::FunctionType),
            Type::Path { args, .. } => args.iter().for_each(|a| self.ty(a)),
            Type::Unit(_) | Type::Error(_) => {}
        }
    }

    fn parts(&mut self, parts: &[Part]) {
        for p in parts {
            if let Some(a) = p.annotations.first() {
                self.report(a.span, Feature::Annotation);
            }
            match &p.kind {
                PartKind::Half { .. } => self.report(p.span, Feature::SplitHalves),
                PartKind::Wiring { value, .. } if is_call_to(value, "round_robin") => {
                    self.report(p.span, Feature::RoundRobin)
                }
                PartKind::Named { kind, .. } if kind.text == "round_robin" => {
                    self.report(p.span, Feature::RoundRobin)
                }
                PartKind::Section { parts, .. } => self.parts(parts),
                _ => {}
            }
        }
    }

    fn block(&mut self, b: &Block) {
        for item in &b.items {
            if let Some(a) = item.annotations.first() {
                self.report(a.span, Feature::Annotation);
            }
            self.stmt(&item.stmt);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { ty, value, .. } => {
                if let Some(t) = ty {
                    self.ty(t);
                }
                self.expr(value);
            }
            Stmt::Assign { place, value, .. } => {
                self.expr(place);
                self.expr(value);
            }
            // A scoped write (Rule 6.7); a scoped add comes with layers.
            Stmt::Scoped {
                place,
                op: AssignOp::Set,
                value,
            } => {
                self.expr(place);
                self.expr(value);
            }
            Stmt::Scoped { place, .. } => self.report(place.span, Feature::ScopedAdd),
            Stmt::Become(e) => self.report(e.span, Feature::Become),
            Stmt::Tap(e) | Stmt::Claim(e) | Stmt::End(e) | Stmt::Expr(e) => self.expr(e),
            Stmt::Return(Some(e), _) => self.expr(e),
            Stmt::Return(None, _) | Stmt::Take(_) | Stmt::Elided(_) => {}
        }
    }

    fn match_body(&mut self, body: &MatchBody) {
        for item in &body.items {
            if let Some(a) = item.annotations.first() {
                self.report(a.span, Feature::Annotation);
            }
            match &item.kind {
                MatchItemKind::Branch(b) => {
                    if let Some(g) = &b.guard {
                        self.expr(g);
                    }
                    self.stmt(&b.body);
                }
                MatchItemKind::Grid(g) => {
                    for cell in g.rows.iter().flatten() {
                        if let Cell::Expr(e) = cell {
                            self.expr(e);
                        }
                    }
                }
                MatchItemKind::Elided(_) => {}
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Binary { lhs, rhs, .. } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            ExprKind::Prefix { expr, .. } | ExprKind::Field { expr, .. } => self.expr(expr),
            ExprKind::Call { callee, args } => {
                self.expr(callee);
                args.iter().for_each(|a| self.expr(&a.value));
            }
            ExprKind::Set(xs) | ExprKind::List(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Record { fields, .. } => fields.iter().for_each(|(_, v)| self.expr(v)),
            ExprKind::Block(b) | ExprKind::Loop(b) => self.block(b),
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                self.expr(cond);
                self.block(then);
                if let Some(o) = otherwise {
                    self.expr(o);
                }
            }
            ExprKind::Match { head, body } => {
                self.expr(head);
                self.match_body(body);
            }
            ExprKind::Wait {
                deferring,
                branches,
            } => {
                if *deferring {
                    self.report(e.span, Feature::Defer);
                    return;
                }
                for b in branches {
                    if let Some(a) = b.annotations.first() {
                        self.report(a.span, Feature::Annotation);
                    }
                    for o in &b.outcomes {
                        let deferred = matches!(
                            o,
                            Outcome::Full
                                | Outcome::Press(Subject::Deferred(_))
                                | Outcome::Release(Subject::Deferred(_))
                        );
                        if deferred {
                            self.report(e.span, Feature::Defer);
                            return;
                        }
                        if matches!(o, Outcome::Began(_) | Outcome::Ended(_)) {
                            self.report(e.span, Feature::ClaimChange);
                            return;
                        }
                        if let Outcome::After(d) = o {
                            self.expr(d);
                        }
                    }
                    if let Some(g) = &b.guard {
                        self.expr(g);
                    }
                    self.stmt(&b.body);
                }
            }
            ExprKind::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            ExprKind::For {
                start, end, body, ..
            } => {
                self.expr(start);
                if let Some(end) = end {
                    self.expr(end);
                }
                self.block(body);
            }
            ExprKind::Chain { .. } => self.report(e.span, Feature::LayerChain),
            ExprKind::AnonFn { .. } => self.report(e.span, Feature::AnonymousFunction),
            ExprKind::Annotated { annotation, .. } => {
                self.report(annotation.span, Feature::Annotation)
            }
            ExprKind::Int(_)
            | ExprKind::Duration(_)
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Name(_)
            | ExprKind::SelfValue
            | ExprKind::Elided
            | ExprKind::Error => {}
        }
    }
}

fn is_call_to(e: &Expr, name: &str) -> bool {
    matches!(&e.kind, ExprKind::Call { callee, .. }
        if matches!(&callee.kind, ExprKind::Name(n) if n.text == name))
}
