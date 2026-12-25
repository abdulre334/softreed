//! Is every case of a `match` covered? (Maranget's usefulness algorithm.)
use crate::hir::{HPat, Lit};
use crate::types::{ids, Ty, TypeDef};

const WILD: HPat = HPat::Wild;

/// Returns an example that no row matches, or `None` if the rows cover everything.
/// `fuel` bounds the work: the problem is exponential in the worst case.
pub fn missing(types: &[TypeDef], head: &dyn Fn(&Ty) -> Ty, rows: &[Vec<&HPat>], tys: &[Ty], fuel: &mut u32) -> Option<Vec<String>> {
    let Some(first) = tys.first() else {
        return if rows.is_empty() { Some(vec![]) } else { None };
    };
    *fuel = fuel.saturating_sub(1);
    if *fuel == 0 {
        return Some(vec!["_".into(); tys.len()]);
    }
    if rows.iter().any(|r| matches!(r[0], HPat::Or(_))) {
        // One row for each alternative.
        let mut all: Vec<Vec<&HPat>> = vec![];
        for r in rows {
            match r[0] {
                HPat::Or(ps) => all.extend(ps.iter().map(|p| std::iter::once(p).chain(r[1..].iter().copied()).collect())),
                _ => all.push(r.clone()),
            }
        }
        return missing(types, head, &all, tys, fuel);
    }
    let ty = head(first);
    let is_wild = |p: &HPat| matches!(p, HPat::Wild | HPat::Bind(_));
    let default = |fuel: &mut u32| {
        let rest: Vec<Vec<&HPat>> = rows.iter().filter(|r| is_wild(r[0])).map(|r| r[1..].to_vec()).collect();
        missing(types, head, &rest, &tys[1..], fuel)
    };
    if rows.iter().all(|r| is_wild(r[0])) {
        return default(fuel).map(|mut w| {
            w.insert(0, "_".into());
            w
        });
    }
    // (name, tag, payload types)
    let ctors: Option<Vec<(String, u32, Vec<Ty>)>> = match &ty {
        Ty::Named(ids::BOOL, _) => Some(vec![("false".into(), 0, vec![]), ("true".into(), 1, vec![])]),
        Ty::Named(id, args) => {
            let d = &types[*id as usize];
            let map: Vec<(u32, Ty)> = d.params.iter().copied().zip(args.iter().cloned()).collect();
            d.variants.as_ref().map(|vs| {
                let name = |v: &str| match *id {
                    ids::OPTION | ids::RESULT => v.to_lowercase(),
                    _ => format!("{}.{}", d.name, v),
                };
                let f = |(i, (n, t)): (usize, &(String, Vec<Ty>))| (name(n), i as u32, t.iter().map(|t| t.subst(&map)).collect());
                vs.iter().enumerate().map(f).collect()
            })
        }
        _ => None,
    };
    let Some(ctors) = ctors else {
        // Int, Str...: literals never cover the whole type.
        return default(fuel).map(|mut w| {
            w.insert(0, "_".into());
            w
        });
    };
    for (name, tag, payload) in ctors {
        let n = payload.len();
        let sub: Vec<Vec<&HPat>> = rows
            .iter()
            .filter_map(|r| {
                let mut row: Vec<&HPat> = match r[0] {
                    HPat::Variant(_, t, ps) if *t == tag => ps.iter().collect(),
                    HPat::Lit(Lit::Bool(b)) if u32::from(*b) == tag => vec![],
                    HPat::Wild | HPat::Bind(_) => vec![&WILD; n],
                    _ => return None,
                };
                row.resize(n, &WILD);
                row.extend(&r[1..]);
                Some(row)
            })
            .collect();
        let mut sub_tys = payload;
        sub_tys.extend_from_slice(&tys[1..]);
        if let Some(mut w) = missing(types, head, &sub, &sub_tys, fuel) {
            let rest = w.split_off(n);
            let shown = if n == 0 { name } else { format!("{name}({})", w.join(", ")) };
            return Some(std::iter::once(shown).chain(rest).collect());
        }
    }
    None
}
