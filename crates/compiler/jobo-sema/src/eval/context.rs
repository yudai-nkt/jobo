//! The modules the evaluator can be in, and values crossing between
//! them: each module's context, the unit a value belongs to, and the
//! translation of a value from one module's numbers to another's.

use super::*;

/// Each anonymous function of `p`, by its span's start.
pub(super) fn anonymous_functions<'p>(p: &Program<'p>) -> HashMap<u32, &'p Expr> {
    let module: &'p Module = p.module;
    let mut anons = HashMap::new();
    for (i, item) in module.items.iter().enumerate() {
        if p.gate.declaration[i] || p.gate.body[i] {
            continue;
        }
        if let TopItem::Decl(d) = item {
            walk::decl(d, &mut |n| {
                if let Node::Expr(e) = n
                    && matches!(e.kind, ExprKind::AnonFn { .. })
                {
                    anons.insert(e.span.start, e);
                }
            });
        }
    }
    anons
}

impl<'p> Pass<'p> {
    /// The context of module `unit`, by index.
    pub(super) fn context(&self, unit: Option<UnitId>) -> Option<usize> {
        if unit == self.here {
            return Some(0);
        }
        let u = unit?;
        (self.contexts.len() > u.0 as usize + 1).then_some(u.0 as usize + 1)
    }

    /// `v`, a value of context `from`, in context `to`'s numbers.
    pub(super) fn cross(&self, from: usize, to: usize, v: &Value) -> Option<Value> {
        if from == to {
            return Some(v.clone());
        }
        let (a, b) = (&self.contexts[from], &self.contexts[to]);
        translate(self.units, (a.unit, a.p.table), (b.unit, b.p.table), v)
    }

    /// The value of imported constant `i` of `table.imported[m]` of
    /// context `at`, as its own module computed it, in that context's
    /// numbers; `None` if its module has an error in it (Rule 9.1) or
    /// the value cannot cross.
    pub(super) fn imported_const(&self, at: usize, m: u32, i: u32) -> Option<Value> {
        let u = self.units.of(self.contexts[at].p.table, m)?;
        let unit = &self.units.list[u.0 as usize];
        if unit.has_error_in(unit.module.decl(i)?.span) {
            return None;
        }
        let from = self.context(Some(u))?;
        self.cross(from, at, unit.consts.get(&i)?)
    }

    /// Whether a call of `f` performs nothing, so that it can be
    /// evaluated at compile time.
    pub(super) fn is_pure(&self, f: FnRef) -> bool {
        let fx = match f {
            FnRef::Decl(id) => self
                .context(id.unit)
                .and_then(|c| self.contexts[c].lists.get(&id.item)),
            FnRef::Anon { unit, start } => self
                .context(unit)
                .and_then(|c| self.contexts[c].anon_fx.get(&start)),
        };
        fx.is_some_and(|l| l.kinds == 0 && l.params.is_empty())
    }
}

/// `v`, a value of module `from` (its unit, `None` for the entry
/// module, and its table), in the numbers of module `to`; `None` for
/// what cannot cross: a type `to` has no mirror of, or a key of another
/// keyset than the program's.
pub(super) fn translate(
    units: &Units,
    from: (Option<UnitId>, &ModuleTable),
    to: (Option<UnitId>, &ModuleTable),
    v: &Value,
) -> Option<Value> {
    let all = |vs: &[Value]| -> Option<Vec<Value>> {
        vs.iter().map(|x| translate(units, from, to, x)).collect()
    };
    let ty = |t: TypeId| -> Option<TypeId> {
        let o = match from.1.types[t.0 as usize].origin {
            Some(o) => o,
            None => Origin {
                unit: from.0?,
                ty: t,
            },
        };
        let o = mirror_origin(units, o.unit, o.ty);
        if to.0 == Some(o.unit) {
            Some(o.ty)
        } else {
            to.1.mirrors.get(&o).copied()
        }
    };
    // The program's keyset, which every module has, by index (Rule
    // 10.8).
    let keyset = |k: KeysetId| -> Option<KeysetId> {
        (from.1.program_keyset == Some(k)).then_some(to.1.program_keyset)?
    };
    Some(match v {
        Value::Variant(t, i, vs) => Value::Variant(ty(*t)?, *i, all(vs)?),
        Value::Record(t, vs) => Value::Record(ty(*t)?, all(vs)?),
        Value::Set(vs) => Value::Set(all(vs)?),
        Value::Option(x) => Value::Option(match x {
            Some(x) => Some(Box::new(translate(units, from, to, x)?)),
            None => None,
        }),
        Value::Output(x) => Value::Output(Box::new(translate(units, from, to, x)?)),
        Value::Key(k, i) => Value::Key(keyset(*k)?, *i),
        Value::SourceKey(k, i) => Value::SourceKey(keyset(*k)?, *i),
        Value::SourceStep(k, e, cw) => Value::SourceStep(keyset(*k)?, *e, *cw),
        other => other.clone(),
    })
}
