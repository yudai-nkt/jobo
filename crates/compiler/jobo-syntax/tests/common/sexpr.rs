//! An S-expression rendering of parts of the tree, so that tests can
//! state the shape a parse must have in one line.

use jobo_syntax::ast::*;

/// Renders a duration in its largest exact unit.
fn duration(us: u64) -> String {
    if us != 0 && us.is_multiple_of(1_000_000) {
        format!("{}s", us / 1_000_000)
    } else if us != 0 && us.is_multiple_of(1_000) {
        format!("{}ms", us / 1_000)
    } else {
        format!("{us}us")
    }
}

fn list<T>(items: &[T], f: impl Fn(&T) -> String) -> String {
    items.iter().map(f).collect::<Vec<_>>().join(" ")
}

fn spaced(head: &str, rest: String) -> String {
    if rest.is_empty() {
        format!("({head})")
    } else {
        format!("({head} {rest})")
    }
}

pub fn sexpr_expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Int(v) => v.to_string(),
        ExprKind::Duration(v) => duration(*v),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Unit => "()".into(),
        ExprKind::Name(n) => n.text.clone(),
        ExprKind::SelfValue => "self".into(),
        ExprKind::Binary { op, lhs, rhs } => {
            format!("({} {} {})", op.as_str(), sexpr_expr(lhs), sexpr_expr(rhs))
        }
        ExprKind::Prefix { op, expr } => {
            let o = match op {
                PrefixOp::Neg => "-",
                PrefixOp::Not => "!",
            };
            format!("({o} {})", sexpr_expr(expr))
        }
        ExprKind::Call { callee, args } => {
            let mut parts = vec![sexpr_expr(callee)];
            parts.extend(args.iter().map(|a| match &a.label {
                Some(l) => format!("({}: {})", l.text, sexpr_expr(&a.value)),
                None => sexpr_expr(&a.value),
            }));
            format!("(call {})", parts.join(" "))
        }
        ExprKind::Field { expr, name } => format!("(. {} {})", sexpr_expr(expr), name.text),
        ExprKind::Set(xs) => format!("#({})", list(xs, sexpr_expr)),
        ExprKind::List(xs) => format!("[{}]", list(xs, sexpr_expr)),
        ExprKind::Record { path, fields } => {
            let mut parts = vec![path_text(path)];
            parts.extend(
                fields
                    .iter()
                    .map(|(l, v)| format!("({}: {})", l.text, sexpr_expr(v))),
            );
            format!("(record {})", parts.join(" "))
        }
        ExprKind::Block(b) => block(b),
        ExprKind::If {
            cond,
            then,
            otherwise,
        } => {
            let mut s = format!("(if {} {}", sexpr_expr(cond), block(then));
            if let Some(o) = otherwise {
                s.push(' ');
                s.push_str(&sexpr_expr(o));
            }
            s.push(')');
            s
        }
        ExprKind::Match { head, body } => {
            format!("(match {} {})", sexpr_expr(head), match_body(body))
        }
        ExprKind::Wait {
            deferring,
            branches,
        } => {
            let head = if *deferring {
                "await-deferring"
            } else {
                "await"
            };
            spaced(head, list(branches, |b| stmt(&b.body)))
        }
        ExprKind::Loop(b) => format!("(loop {})", block(b)),
        ExprKind::While { cond, body } => format!("(while {} {})", sexpr_expr(cond), block(body)),
        ExprKind::For {
            var,
            start,
            end,
            body,
        } => match end {
            Some(end) => format!(
                "(for {} (.. {} {}) {})",
                var.text,
                sexpr_expr(start),
                sexpr_expr(end),
                block(body)
            ),
            None => format!("(for {} {} {})", var.text, sexpr_expr(start), block(body)),
        },
        ExprKind::Chain {
            head,
            entries,
            over,
        } => format!(
            "(chain {} {} (over {}))",
            sexpr_expr(head),
            list(entries, |(n, e)| format!("({} {})", n.text, sexpr_expr(e))),
            sexpr_expr(over)
        ),
        ExprKind::AnonFn { body, .. } => format!("(fn {})", block(body)),
        ExprKind::Annotated { annotation, expr } => {
            format!("(@{} {})", annotation.name.text, sexpr_expr(expr))
        }
        ExprKind::Elided => "…".into(),
        ExprKind::Error => "<error>".into(),
    }
}

fn path_text(path: &[Name]) -> String {
    path.iter()
        .map(|n| n.text.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

fn block(b: &Block) -> String {
    format!("{{{}}}", list(&b.items, |i| stmt(&i.stmt)))
}

fn stmt(s: &Stmt) -> String {
    match s {
        Stmt::Expr(e) => sexpr_expr(e),
        Stmt::Let { name, value, .. } => format!("(let {} {})", name.text, sexpr_expr(value)),
        Stmt::Assign { place, value, .. } | Stmt::Scoped { place, value, .. } => {
            format!("(:= {} {})", sexpr_expr(place), sexpr_expr(value))
        }
        Stmt::Tap(e) => format!("(tap {})", sexpr_expr(e)),
        Stmt::Become { tap: false, target } => format!("(become {})", sexpr_expr(target)),
        Stmt::Become { tap: true, target } => format!("(become tap {})", sexpr_expr(target)),
        Stmt::Claim(e) => format!("(claim {})", sexpr_expr(e)),
        Stmt::End(e) => format!("(end {})", sexpr_expr(e)),
        Stmt::Take(_) => "take".into(),
        Stmt::Return(e, _) => match e {
            Some(e) => format!("(return {})", sexpr_expr(e)),
            None => "(return)".into(),
        },
        Stmt::Elided(_) => "…".into(),
    }
}

fn match_body(b: &MatchBody) -> String {
    format!(
        "{{{}}}",
        list(&b.items, |i| match &i.kind {
            MatchItemKind::Branch(b) => {
                format!("(=> {} {})", sexpr_pattern(&b.pattern), stmt(&b.body))
            }
            MatchItemKind::Grid(g) => grid(g),
            MatchItemKind::Elided(_) => "…".into(),
        })
    )
}

/// `(grid NAME? (row c1 c2 …) …)`, `_` for a gap.
pub fn grid(g: &Grid) -> String {
    let mut parts = Vec::new();
    if let Some(n) = &g.name {
        parts.push(n.text.clone());
    }
    for row in &g.rows {
        parts.push(format!("(row {})", list(row, cell)));
    }
    spaced("grid", parts.join(" "))
}

fn cell(c: &Cell) -> String {
    match c {
        Cell::Gap(_) => "_".into(),
        Cell::Expr(e) => sexpr_expr(e),
    }
}

pub fn sexpr_pattern(p: &Pattern) -> String {
    match &p.kind {
        PatternKind::Wildcard => "_".into(),
        PatternKind::Bind(n) => n.text.clone(),
        PatternKind::Int(v) => v.to_string(),
        PatternKind::Duration(v) => duration(*v),
        PatternKind::Bool(b) => b.to_string(),
        PatternKind::Unit => "()".into(),
        PatternKind::Path { path, args } => match args {
            Some(args) => format!("({} {})", path_text(path), list(args, sexpr_pattern)),
            None => path_text(path),
        },
        PatternKind::Record { path, fields } => {
            let fs = list(fields, |(l, p)| match p {
                Some(p) => format!("({}: {})", l.text, sexpr_pattern(p)),
                None => l.text.clone(),
            });
            format!("(record {} {fs})", path_text(path))
        }
        PatternKind::Or(ps) => format!("(| {})", list(ps, sexpr_pattern)),
        PatternKind::Elided => "…".into(),
        PatternKind::Error => "<error>".into(),
    }
}

pub fn sexpr_type(t: &Type) -> String {
    match t {
        Type::Path { path, args, .. } if args.is_empty() => path_text(path),
        Type::Path { path, args, .. } => {
            format!("({} {})", path_text(path), list(args, sexpr_type))
        }
        Type::Unit(_) => "()".into(),
        Type::Fn { params, ret, .. } => {
            format!("(fn ({}) {})", list(params, sexpr_type), sexpr_type(ret))
        }
        Type::Error(_) => "<error>".into(),
    }
}
