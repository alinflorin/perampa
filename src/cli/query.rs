//! Generic list queries: filtering, accent/case-insensitive search, sorting and pagination, returning JSON.

use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use super::error::{CliError, R};
use super::parse::Parsed;
use crate::util::escape_like;

#[derive(Clone, Debug)]
pub enum Bind {
    Uuid(Uuid),
    Text(String),
}

/// A WHERE fragment; each `{}` is replaced by the next bound value.
pub struct Cond {
    pub sql: &'static str,
    pub binds: Vec<Bind>,
}

pub fn cond(sql: &'static str, binds: Vec<Bind>) -> Cond {
    Cond { sql, binds }
}

pub struct ListSpec {
    pub select: &'static str,
    pub from: &'static str,
    /// Columns searched by `--q` (case and diacritics ignored).
    pub search: &'static [&'static str],
    /// (public name, SQL expression)
    pub sorts: &'static [(&'static str, &'static str)],
    pub default_sort: &'static str,
    pub default_desc: bool,
}

fn push_conds(qb: &mut QueryBuilder<Postgres>, conds: &[Cond]) {
    for c in conds {
        qb.push(" AND ");
        let mut binds = c.binds.iter();
        let mut parts = c.sql.split("{}");
        if let Some(first) = parts.next() {
            qb.push(first);
        }
        for part in parts {
            match binds.next() {
                Some(Bind::Uuid(u)) => qb.push_bind(*u),
                Some(Bind::Text(t)) => qb.push_bind(t.clone()),
                None => &mut *qb,
            };
            qb.push(part);
        }
    }
}

fn push_search(qb: &mut QueryBuilder<Postgres>, spec: &ListSpec, q: Option<&str>) {
    let Some(q) = q.map(str::trim).filter(|q| !q.is_empty()) else { return };
    let pattern = format!("%{}%", escape_like(q));
    qb.push(" AND (");
    for (i, col) in spec.search.iter().enumerate() {
        if i > 0 {
            qb.push(" OR ");
        }
        qb.push("unaccent(lower(coalesce(").push(*col).push("::text, ''))) LIKE unaccent(lower(").push_bind(pattern.clone()).push(")) ESCAPE '\\'");
    }
    qb.push(")");
}

/// Parsed paging: (page, page_size)
pub fn paging(p: &Parsed) -> R<(i64, i64)> {
    let num = |k: &str, default: i64| -> R<i64> {
        match p.opts.get(k) {
            None => Ok(default),
            Some(v) => v.parse::<i64>().ok().filter(|n| *n >= 1).ok_or_else(|| CliError::new(format!("--{k} must be a positive number"))),
        }
    };
    Ok((num("page", 1)?, num("page-size", 20)?.min(100)))
}

pub async fn run(pool: &PgPool, spec: &ListSpec, p: &Parsed, conds: Vec<Cond>) -> R<Value> {
    let (page, page_size) = paging(p)?;
    let q = p.opts.get("q").map(String::as_str);

    let sort_name = p.opts.get("sort").map(String::as_str).unwrap_or(spec.default_sort);
    let sort_expr = spec
        .sorts
        .iter()
        .find(|(n, _)| *n == sort_name)
        .map(|(_, e)| *e)
        .ok_or_else(|| CliError::new(format!("cannot sort by '{sort_name}'; use one of: {}", spec.sorts.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "))))?;
    let desc = match p.opts.get("order").map(|s| s.to_lowercase()) {
        None => spec.default_desc && !p.opts.contains_key("sort"),
        Some(o) if o == "asc" => false,
        Some(o) if o == "desc" => true,
        Some(_) => return Err(CliError::new("--order must be asc or desc")),
    };

    let mut count = QueryBuilder::<Postgres>::new(format!("SELECT count(*) FROM {} WHERE true", spec.from));
    push_conds(&mut count, &conds);
    push_search(&mut count, spec, q);
    let total: i64 = count.build_query_scalar().fetch_one(pool).await?;

    let mut qb = QueryBuilder::<Postgres>::new(format!("SELECT coalesce(jsonb_agg(to_jsonb(t)), '[]'::jsonb) FROM (SELECT {} FROM {} WHERE true", spec.select, spec.from));
    push_conds(&mut qb, &conds);
    push_search(&mut qb, spec, q);
    qb.push(" ORDER BY ").push(sort_expr).push(if desc { " DESC" } else { " ASC" });
    qb.push(" LIMIT ").push_bind(page_size).push(" OFFSET ").push_bind((page - 1) * page_size).push(") t");
    let items: Value = qb.build_query_scalar().fetch_one(pool).await?;

    Ok(json!({"items": items, "total": total, "page": page, "page_size": page_size}))
}
