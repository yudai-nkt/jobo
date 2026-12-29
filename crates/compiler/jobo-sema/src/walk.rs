//! A pre-order walk over a body: every expression, statement and pattern
//! in it, each given to one callback. The passes after typing that look
//! at nodes one by one use it, rather than each writing its own.

use jobo_syntax::ast::*;

/// A node of a body.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Node<'a> {
    Expr(&'a Expr),
    Stmt(&'a Stmt),
    /// A pattern, with the head of its `match` (none for a wait's
    /// outcome).
    Pattern {
        pattern: &'a Pattern,
        head: Option<&'a Expr>,
    },
}

/// Every body of a declaration: a constant's value, a function's or
/// behavior's block, a keymap's, base block's or binding's entries.
pub(crate) fn decl<'a>(d: &'a Decl, f: &mut dyn FnMut(Node<'a>)) {
    match &d.kind {
        DeclKind::Const { value, .. }
        | DeclKind::State { value, .. }
        | DeclKind::Main { value }
        | DeclKind::Bind { value, .. } => expr(value, f),
        DeclKind::Fn { body, .. } | DeclKind::Behavior { body, .. } => block(body, f),
        DeclKind::Keymap { form, .. } => match form {
            KeymapForm::Match { body, .. } => match_body(body, None, f),
            KeymapForm::Expr { value, .. } => expr(value, f),
        },
        DeclKind::Base { body, .. } | DeclKind::Layer { body, .. } => match_body(body, None, f),
        _ => {}
    }
}

/// The spans of the anonymous functions of `d`, outermost first.
pub(crate) fn anonymous_spans(d: &Decl) -> Vec<jobo_syntax::Span> {
    let mut spans = Vec::new();
    decl(d, &mut |n| {
        if let Node::Expr(e) = n
            && matches!(e.kind, ExprKind::AnonFn { .. })
        {
            spans.push(e.span);
        }
    });
    spans
}

/// The innermost of `anons` that holds `span` (not `span` itself): the
/// anonymous function whose body `span` belongs to, if any.
pub(crate) fn innermost(
    anons: &[jobo_syntax::Span],
    span: jobo_syntax::Span,
) -> Option<jobo_syntax::Span> {
    anons
        .iter()
        .filter(|a| **a != span && a.start <= span.start && span.end <= a.end)
        .min_by_key(|a| a.end - a.start)
        .copied()
}

/// Every block of a function's or behavior's body whose statements run in
/// order: the body, and the blocks of blocks, `if` branches and loops in
/// it. Rules 5.17 and 6.9 forbid a statement after one that ends the code.
pub(crate) fn blocks(d: &Decl) -> Vec<&Block> {
    let mut blocks: Vec<&Block> = Vec::new();
    if let DeclKind::Fn { body, .. } | DeclKind::Behavior { body, .. } = &d.kind {
        blocks.push(body);
    }
    decl(d, &mut |n| {
        if let Node::Expr(e) = n {
            match &e.kind {
                ExprKind::Block(b) | ExprKind::Loop(b) => blocks.push(b),
                ExprKind::If { then, .. } => blocks.push(then),
                ExprKind::While { body, .. } | ExprKind::For { body, .. } => blocks.push(body),
                _ => {}
            }
        }
    });
    blocks
}

pub(crate) fn block<'a>(b: &'a Block, f: &mut dyn FnMut(Node<'a>)) {
    for item in &b.items {
        stmt(&item.stmt, f);
    }
}

pub(crate) fn stmt<'a>(s: &'a Stmt, f: &mut dyn FnMut(Node<'a>)) {
    f(Node::Stmt(s));
    match s {
        Stmt::Let { value, .. } => expr(value, f),
        Stmt::Assign { place, value, .. } | Stmt::Scoped { place, value, .. } => {
            expr(place, f);
            expr(value, f);
        }
        Stmt::Tap(e)
        | Stmt::Become { target: e, .. }
        | Stmt::Claim(e)
        | Stmt::End(e)
        | Stmt::Expr(e) => expr(e, f),
        Stmt::Return(Some(e), _) => expr(e, f),
        Stmt::Return(None, _) | Stmt::Take(_) | Stmt::Elided(_) => {}
    }
}

/// A match body's branches and grids; `head` is the matched expression.
pub(crate) fn match_body<'a>(
    body: &'a MatchBody,
    head: Option<&'a Expr>,
    f: &mut dyn FnMut(Node<'a>),
) {
    for item in &body.items {
        match &item.kind {
            MatchItemKind::Branch(b) => {
                f(Node::Pattern {
                    pattern: &b.pattern,
                    head,
                });
                if let Some(g) = &b.guard {
                    expr(g, f);
                }
                stmt(&b.body, f);
            }
            MatchItemKind::Grid(g) => {
                for cell in g.rows.iter().flatten() {
                    if let Cell::Expr(e) = cell {
                        expr(e, f);
                    }
                }
            }
            MatchItemKind::Elided(_) => {}
        }
    }
}

pub(crate) fn expr<'a>(e: &'a Expr, f: &mut dyn FnMut(Node<'a>)) {
    f(Node::Expr(e));
    match &e.kind {
        ExprKind::Binary { lhs, rhs, .. } => {
            expr(lhs, f);
            expr(rhs, f);
        }
        ExprKind::Prefix { expr: x, .. } | ExprKind::Field { expr: x, .. } => expr(x, f),
        ExprKind::Annotated { expr: x, .. } => expr(x, f),
        ExprKind::Call { callee, args } => {
            expr(callee, f);
            for a in args {
                expr(&a.value, f);
            }
        }
        ExprKind::Set(xs) | ExprKind::List(xs) => xs.iter().for_each(|x| expr(x, f)),
        ExprKind::Record { fields, .. } => fields.iter().for_each(|(_, v)| expr(v, f)),
        ExprKind::Block(b) | ExprKind::Loop(b) => block(b, f),
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => {
            expr(cond, f);
            block(then, f);
            if let Some(o) = otherwise {
                expr(o, f);
            }
        }
        ExprKind::Match { head, body } => {
            expr(head, f);
            match_body(body, Some(head), f);
        }
        ExprKind::Wait { branches, .. } => {
            for b in branches {
                for o in &b.outcomes {
                    outcome(o, f);
                }
                if let Some(g) = &b.guard {
                    expr(g, f);
                }
                stmt(&b.body, f);
            }
        }
        ExprKind::While { cond, body } => {
            expr(cond, f);
            block(body, f);
        }
        ExprKind::For {
            start, end, body, ..
        } => {
            expr(start, f);
            if let Some(end) = end {
                expr(end, f);
            }
            block(body, f);
        }
        ExprKind::Chain {
            head,
            entries,
            over,
        } => {
            expr(head, f);
            entries.iter().for_each(|(_, v)| expr(v, f));
            expr(over, f);
        }
        ExprKind::AnonFn { body, .. } => block(body, f),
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

fn outcome<'a>(o: &'a Outcome, f: &mut dyn FnMut(Node<'a>)) {
    let pattern = |p: &'a Pattern, f: &mut dyn FnMut(Node<'a>)| {
        f(Node::Pattern {
            pattern: p,
            head: None,
        })
    };
    match o {
        Outcome::Press(s) | Outcome::Release(s) => match s {
            Subject::Other(Some(p)) | Subject::Deferred(Some(p)) | Subject::Pattern(p) => {
                pattern(p, f)
            }
            Subject::SelfValue | Subject::Other(None) | Subject::Deferred(None) => {}
        },
        Outcome::After(e) => expr(e, f),
        Outcome::Began(p) | Outcome::Ended(p) | Outcome::Led(p, _) => pattern(p, f),
        Outcome::Full | Outcome::Suspend | Outcome::Resume | Outcome::Elided => {}
    }
}

/// The names a pattern binds.
pub(crate) fn bindings<'a>(p: &'a Pattern, f: &mut dyn FnMut(&'a Name)) {
    match &p.kind {
        PatternKind::Bind(n) => f(n),
        PatternKind::Path {
            args: Some(args), ..
        } => args.iter().for_each(|a| bindings(a, f)),
        PatternKind::Record { fields, .. } => {
            for (label, sub) in fields {
                match sub {
                    Some(sub) => bindings(sub, f),
                    None => f(label),
                }
            }
        }
        PatternKind::Or(ps) => ps.iter().for_each(|q| bindings(q, f)),
        _ => {}
    }
}
