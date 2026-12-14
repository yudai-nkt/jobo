//! Names in bodies: lexical scopes without shadowing of locals (Rule
//! 7.17), `let`, `var` and parameters (Rule 7.5), names in patterns
//! (Rules 8.2, 11.16) and duplicate keymap entries (Rule 7.17).

use std::collections::HashMap;

use jobo_syntax::Span;
use jobo_syntax::ast::*;

use super::{Entity, LocalId, LocalInfo, LocalKind, Lookup, ModuleTable, Resolutions};
use crate::builtins::{self, Vocab};
use crate::diag::{DiagKind, Diagnostic, Immutable, StateUse};
use crate::features::Gate;

pub(super) fn resolve_bodies(
    module: &Module,
    gate: &Gate,
    table: &ModuleTable,
    out: &mut Vec<Diagnostic>,
) -> Resolutions {
    let mut r = Resolver {
        table,
        res: Resolutions::default(),
        out,
        scopes: Vec::new(),
        in_keymap: false,
    };
    for (i, item) in module.items.iter().enumerate() {
        let TopItem::Decl(d) = item else { continue };
        if gate.declaration[i] || gate.body[i] {
            continue;
        }
        r.scopes.clear();
        r.scopes.push(Vec::new());
        r.in_keymap = matches!(d.kind, DeclKind::Keymap { .. });
        r.decl(d);
    }
    r.res
}

struct Resolver<'a> {
    table: &'a ModuleTable,
    res: Resolutions,
    out: &'a mut Vec<Diagnostic>,
    /// The locals in scope, innermost last.
    scopes: Vec<Vec<LocalId>>,
    /// Whether the declaration being resolved is a keymap declaration,
    /// the only place a layer chain may stand (Rule 8.7).
    in_keymap: bool,
}

impl Resolver<'_> {
    fn error(&mut self, span: Span, kind: DiagKind) {
        self.out.push(Diagnostic::new(span, kind));
    }

    fn record(&mut self, span: Span, entity: Entity) {
        self.res.entities.insert(span, entity);
    }

    fn local(&self, name: &str) -> Option<LocalId> {
        self.scopes
            .iter()
            .rev()
            .flatten()
            .copied()
            .find(|l| self.res.locals[l.0 as usize].name == name)
    }

    /// Declares a local in the innermost scope; another local of that
    /// name still in scope is an error (no shadowing, Rule 7.17).
    fn declare(&mut self, name: &Name, kind: LocalKind) -> LocalId {
        if builtins::vocab(&name.text).is_some() {
            self.error(name.span, DiagKind::ShadowsBuiltin);
        } else if let Some(other) = self.local(&name.text) {
            let first = self.res.locals[other.0 as usize].span;
            self.error(name.span, DiagKind::Shadowing { first });
        }
        let id = LocalId(self.res.locals.len() as u32);
        self.res.locals.push(LocalInfo {
            name: name.text.clone(),
            span: name.span,
            kind,
        });
        self.scopes.last_mut().expect("a scope").push(id);
        self.record(name.span, Entity::Local(id));
        id
    }

    fn scoped(&mut self, f: &mut dyn FnMut(&mut Self)) {
        self.scopes.push(Vec::new());
        f(self);
        self.scopes.pop();
    }

    /// An unqualified name used as a value.
    fn value_name(&mut self, n: &Name) -> Entity {
        let entity = if let Some(v) = builtins::vocab(&n.text) {
            Some(Entity::Vocab(v))
        } else if let Some(l) = self.local(&n.text) {
            Some(Entity::Local(l))
        } else {
            match self.table.lookup(&n.text) {
                Some(Lookup::Found(e)) => Some(e),
                Some(Lookup::Ambiguous) => {
                    self.error(n.span, DiagKind::AmbiguousVariant);
                    Some(Entity::Error)
                }
                None => None,
            }
        };
        let entity = entity.unwrap_or_else(|| {
            self.error(n.span, DiagKind::UnknownName);
            Entity::Error
        });
        self.record(n.span, entity);
        entity
    }

    fn decl(&mut self, d: &Decl) {
        match &d.kind {
            DeclKind::Const { value, .. } | DeclKind::Main { value } => self.expr(value),
            DeclKind::Fn { params, body, .. } | DeclKind::Behavior { params, body, .. } => {
                self.params(params);
                self.block(body);
            }
            DeclKind::Keymap { form, .. } => match form {
                KeymapForm::Match { param, body } => {
                    self.params(param.as_slice());
                    self.match_body(body, true);
                }
                KeymapForm::Expr { params, value } => {
                    self.params(params);
                    self.expr(value);
                }
            },
            DeclKind::Base { param, body, .. } | DeclKind::Layer { param, body, .. } => {
                self.params(param.as_slice());
                self.match_body(body, true);
            }
            DeclKind::State { value, .. } => self.expr(value),
            DeclKind::Bind { target, value } => {
                self.expr(target);
                self.expr(value);
            }
            // Types are resolved when they are lowered; hardware parts
            // with ch. 4 (plan 3c); left-out declarations not at all.
            DeclKind::Type { .. }
            | DeclKind::Hardware { .. }
            | DeclKind::Keyset { .. }
            | DeclKind::Board { .. }
            | DeclKind::Connector { .. }
            | DeclKind::Resident { .. }
            | DeclKind::Mapping { .. } => {}
        }
    }

    fn params(&mut self, params: &[Param]) {
        for p in params {
            self.declare(&p.name, LocalKind::Param);
        }
    }

    fn block(&mut self, b: &Block) {
        self.scoped(&mut |r| {
            for item in &b.items {
                r.stmt(&item.stmt);
            }
        });
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let {
                mutable,
                name,
                value,
                ..
            } => {
                self.expr(value);
                let kind = if *mutable {
                    LocalKind::Var
                } else {
                    LocalKind::Let
                };
                self.declare(name, kind);
            }
            Stmt::Assign { place, value, .. } => {
                self.expr(place);
                self.expr(value);
                self.check_place(place);
            }
            Stmt::Claim(e)
            | Stmt::End(e)
            | Stmt::Expr(e)
            | Stmt::Tap(e)
            | Stmt::Become { target: e, .. } => self.expr(e),
            Stmt::Scoped { place, value, .. } => {
                self.expr(place);
                self.expr(value);
                self.check_state(place, StateUse::Scoped);
            }
            Stmt::Return(e, _) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            Stmt::Take(_) | Stmt::Elided(_) => {}
        }
    }

    /// Only a `var`, or a field of one, can be assigned (Rule 7.5).
    fn check_place(&mut self, place: &Expr) {
        let mut root = place;
        while let ExprKind::Field { expr, .. } = &root.kind {
            root = expr;
        }
        let ExprKind::Name(n) = &root.kind else {
            return;
        };
        let what = match self.res.entities.get(&n.span) {
            Some(Entity::Local(l)) => match self.res.locals[l.0 as usize].kind {
                LocalKind::Var => return,
                LocalKind::Param => Immutable::Parameter,
                LocalKind::Let | LocalKind::Loop | LocalKind::Pattern => Immutable::Let,
            },
            // A plain write of shared state (Rule 3.6).
            Some(Entity::State(_) | Entity::Error) | None => return,
            Some(_) => Immutable::Declaration,
        };
        self.error(place.span, DiagKind::AssignToImmutable { what });
    }

    /// `e` must be a shared state variable, by its bare name (Rule 6.7).
    fn check_state(&mut self, e: &Expr, what: StateUse) {
        if let ExprKind::Name(n) = &e.kind
            && matches!(
                self.res.entities.get(&n.span),
                Some(Entity::State(_) | Entity::Error) | None
            )
        {
            return;
        }
        self.error(e.span, DiagKind::NotState { what });
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Name(n) => {
                let entity = self.value_name(n);
                // A parenthesized name is the name: its expression's span
                // is wider, and the passes after this one look a name
                // expression up by that span.
                if e.span != n.span {
                    self.record(e.span, entity);
                }
            }
            ExprKind::Field { expr, name } => self.field(e.span, expr, name),
            ExprKind::Binary { lhs, rhs, .. } => {
                self.expr(lhs);
                self.expr(rhs);
            }
            ExprKind::Prefix { expr, .. } => self.expr(expr),
            ExprKind::Call { callee, args } => {
                self.expr(callee);
                args.iter().for_each(|a| self.expr(&a.value));
                if let ExprKind::Name(n) = &callee.kind
                    && self.res.entities.get(&n.span) == Some(&Entity::Vocab(Vocab::BaseValue))
                    && let [a] = args.as_slice()
                {
                    self.check_state(&a.value, StateUse::BaseValue);
                }
            }
            ExprKind::Set(xs) | ExprKind::List(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Record { path, fields } => {
                self.type_path(path);
                fields.iter().for_each(|(_, v)| self.expr(v));
            }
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
                self.match_body(body, false);
            }
            ExprKind::Wait { branches, .. } => {
                for b in branches {
                    self.scoped(&mut |r| {
                        for o in &b.outcomes {
                            r.outcome(o);
                        }
                        if let Some(g) = &b.guard {
                            r.expr(g);
                        }
                        r.stmt(&b.body);
                    });
                }
            }
            ExprKind::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            ExprKind::For {
                var,
                start,
                end,
                body,
            } => {
                self.expr(start);
                if let Some(end) = end {
                    self.expr(end);
                }
                self.scoped(&mut |r| {
                    r.declare(var, LocalKind::Loop);
                    r.block(body);
                });
            }
            ExprKind::Annotated { expr, .. } => self.expr(expr),
            // A chain's layer names are resolved in the layer set's
            // element type, by inference (Rule 8.7).
            ExprKind::Chain {
                head,
                entries,
                over,
            } => {
                self.expr(head);
                if self.in_keymap {
                    self.check_state(head, StateUse::Chain);
                } else {
                    // Reported once: the later passes see no read of the
                    // head, so its effect and its value say nothing more.
                    self.error(e.span, DiagKind::ChainOutsideKeymap);
                    if let ExprKind::Name(n) = &head.kind {
                        self.record(n.span, Entity::Error);
                    }
                    self.record(head.span, Entity::Error);
                }
                entries.iter().for_each(|(_, v)| self.expr(v));
                self.expr(over);
            }
            // Names inside resolve as everywhere else (Rule 7.13); a
            // reference to a local around it is a closure, which
            // `closures` reports.
            ExprKind::AnonFn { params, body, .. } => self.scoped(&mut |r| {
                r.params(params);
                r.block(body);
            }),
            ExprKind::Int(_)
            | ExprKind::Duration(_)
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::SelfValue
            | ExprKind::Elided
            | ExprKind::Error => {}
        }
    }

    /// `X.Y`: qualified when `X` names a type, a keyset or a module;
    /// otherwise `Y` is a field, which typing checks.
    fn field(&mut self, span: Span, base: &Expr, name: &Name) {
        if let Some(b) = self.qualifier(base) {
            match self.table.qualified(b, &name.text) {
                Some(e) => self.record(span, e),
                None => {
                    self.error(name.span, DiagKind::UnknownName);
                    self.record(span, Entity::Error);
                }
            }
            return;
        }
        self.expr(base);
    }

    /// The type, keyset or module `e` names, if it is a name or a
    /// qualified name of one (`m.V` in `m.V.Vy`), recorded.
    fn qualifier(&mut self, e: &Expr) -> Option<Entity> {
        let b = match &e.kind {
            ExprKind::Name(n) if self.local(&n.text).is_none() => {
                match self.table.lookup(&n.text) {
                    Some(Lookup::Found(b)) => b,
                    _ => return None,
                }
            }
            ExprKind::Field { expr, name } => {
                let base = self.qualifier(expr)?;
                self.table.qualified(base, &name.text)?
            }
            _ => return None,
        };
        if !is_qualifier(b) {
            return None;
        }
        self.record(e.span, b);
        Some(b)
    }

    /// The type named by a record literal's path (`Firmware { … }`).
    fn type_path(&mut self, path: &[Name]) {
        match path {
            [n] => {
                self.value_name(n);
            }
            [base, name] => {
                let span = base.span.to(name.span);
                let b = self.value_name(base);
                let e = self.table.qualified(b, &name.text).unwrap_or_else(|| {
                    self.out
                        .push(Diagnostic::new(name.span, DiagKind::UnknownName));
                    Entity::Error
                });
                self.record(span, e);
            }
            _ => {}
        }
    }

    /// `in_keymap`: the branches are keymap entries, of which two for
    /// one input source are an error (Rule 7.17).
    fn match_body(&mut self, body: &MatchBody, in_keymap: bool) {
        let mut entries: HashMap<String, Span> = HashMap::new();
        for item in &body.items {
            match &item.kind {
                MatchItemKind::Branch(b) => {
                    if in_keymap {
                        for alt in alternatives(&b.pattern) {
                            if let Some(text) = entry_text(alt) {
                                if let Some(&first) = entries.get(&text) {
                                    self.error(
                                        alt.span,
                                        DiagKind::DuplicateEntry { first, key: None },
                                    );
                                } else {
                                    entries.insert(text, alt.span);
                                }
                            }
                        }
                    }
                    self.scoped(&mut |r| {
                        r.pattern(&b.pattern);
                        if let Some(g) = &b.guard {
                            r.expr(g);
                        }
                        r.stmt(&b.body);
                    });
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

    fn outcome(&mut self, o: &Outcome) {
        match o {
            Outcome::Press(s) | Outcome::Release(s) => match s {
                Subject::Other(Some(p)) | Subject::Deferred(Some(p)) | Subject::Pattern(p) => {
                    self.pattern(p)
                }
                Subject::SelfValue | Subject::Other(None) | Subject::Deferred(None) => {}
            },
            Outcome::After(e) => self.expr(e),
            Outcome::Began(p) | Outcome::Ended(p) | Outcome::Led(p, _) => self.pattern(p),
            Outcome::Full | Outcome::Suspend | Outcome::Resume | Outcome::Elided => {}
        }
    }

    fn pattern(&mut self, p: &Pattern) {
        match &p.kind {
            PatternKind::Bind(n) => {
                self.declare(n, LocalKind::Pattern);
            }
            PatternKind::Path { path, args } => {
                self.pattern_path(p.span, path);
                for a in args.iter().flatten() {
                    self.pattern(a);
                }
            }
            PatternKind::Record { path, fields } => {
                self.type_path(path);
                for (label, sub) in fields {
                    match sub {
                        Some(sub) => self.pattern(sub),
                        None => {
                            self.declare(label, LocalKind::Pattern);
                        }
                    }
                }
            }
            PatternKind::Or(ps) => ps.iter().for_each(|q| self.pattern(q)),
            PatternKind::Wildcard
            | PatternKind::Int(_)
            | PatternKind::Duration(_)
            | PatternKind::Bool(_)
            | PatternKind::Unit
            | PatternKind::Elided
            | PatternKind::Error => {}
        }
    }

    /// An upper name in a pattern is a variant, a key, a constant or a
    /// narrowing, never a binding (Rule 11.16).
    fn pattern_path(&mut self, span: Span, path: &[Name]) {
        match path {
            [n] => {
                self.value_name(n);
                let e = self.res.entities[&n.span];
                self.record(span, e);
            }
            [base, names @ ..] => {
                let mut e = self.value_name(base);
                for (k, name) in names.iter().enumerate() {
                    let last = k + 1 == names.len();
                    e = match self.table.qualified(e, &name.text) {
                        Some(q) => q,
                        // `E0.cw`: an encoder's direction, which typing
                        // reads; nothing follows it.
                        None if matches!(e, Entity::Encoder(..))
                            && last
                            && matches!(&name.text[..], "cw" | "ccw") =>
                        {
                            e
                        }
                        None => {
                            self.error(name.span, DiagKind::UnknownName);
                            Entity::Error
                        }
                    };
                }
                self.record(span, e);
            }
            [] => {}
        }
    }
}

fn is_qualifier(e: Entity) -> bool {
    matches!(
        e,
        Entity::BuiltinType(_) | Entity::Type(_) | Entity::Keyset(_) | Entity::Module(_)
    )
}

fn alternatives(p: &Pattern) -> Vec<&Pattern> {
    match &p.kind {
        PatternKind::Or(ps) => ps.iter().collect(),
        _ => vec![p],
    }
}

/// The input source a keymap entry's pattern names, as written.
fn entry_text(p: &Pattern) -> Option<String> {
    match &p.kind {
        PatternKind::Path { path, args: None } => {
            let mut s = String::new();
            for (i, n) in path.iter().enumerate() {
                if i > 0 {
                    s.push('.');
                }
                s.push_str(&n.text);
            }
            Some(s)
        }
        _ => None,
    }
}
