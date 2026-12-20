//! Command implementations.

use chrono::{Duration, SecondsFormat};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

use super::catalog::Cmd;
use super::error::{CliError, R};
use super::parse::Parsed;
use super::query::{self, cond, Bind, ListSpec};
use super::quotes::{load_doc, parse_lines, LineIn};
use super::Ctx;
use crate::links;
use crate::money::Discount;
use crate::util::norm_email;

const OWNER_OR_MEMBER: &str = "(s.owner_email = {} OR EXISTS (SELECT 1 FROM service_members m WHERE m.service_id = s.id AND m.deleted_at IS NULL AND m.email = {}))";

pub struct Svc {
    pub id: Uuid,
    pub name: String,
    pub owner: bool,
}

// ---------------------------------------------------------------------------------------------
// Option helpers

fn opt<'a>(p: &'a Parsed, k: &str) -> Option<&'a str> {
    p.opts.get(k).map(String::as_str)
}

fn num_opt(p: &Parsed, k: &str) -> R<Option<f64>> {
    match opt(p, k).map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(v) => v.parse::<f64>().map(Some).map_err(|_| CliError::new(format!("--{k} must be a number, got '{v}'"))),
    }
}

/// Adds `not_set` (the optional fields the user left out) to a create result, so the agent can
/// mention them once after the fact instead of asking about them up front.
fn with_not_set(mut v: Value, p: &Parsed, fields: &[&str]) -> Value {
    let missing: Vec<&str> = fields.iter().copied().filter(|k| opt(p, k).and_then(clean_opt).is_none()).collect();
    if let Value::Object(m) = &mut v {
        m.insert("not_set".into(), json!(missing));
        m.insert("not_set_note".into(), json!("Optional fields left empty. Do not ask about them now; at most mention once, briefly, that they can be added later."));
    }
    v
}

fn need<'a>(p: &'a Parsed, k: &str) -> R<&'a str> {
    opt(p, k).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| CliError::new(format!("missing required option --{k}. Usage: {}", p.cmd.usage())))
}

fn parse_uuid(s: &str, what: &str) -> R<Uuid> {
    Uuid::parse_str(s.trim()).map_err(|_| CliError::new(format!("{what} must be an id (UUID) as printed by the list commands, got '{s}'")))
}

fn id_arg(p: &Parsed) -> R<Uuid> {
    parse_uuid(p.positional.first().ok_or_else(|| CliError::new(format!("missing <id>. Usage: {}", p.cmd.usage())))?, "<id>")
}

fn opt_uuid(p: &Parsed, k: &str) -> R<Option<Uuid>> {
    opt(p, k).map(|s| parse_uuid(s, &format!("--{k}"))).transpose()
}

pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_lowercase().as_str() {
        "on" | "true" | "yes" | "da" | "1" => Some(true),
        "off" | "false" | "no" | "nu" | "0" => Some(false),
        _ => None,
    }
}

fn parse_decimal(s: &str, what: &str) -> R<Decimal> {
    s.trim().replace(',', ".").parse::<Decimal>().map_err(|_| CliError::new(format!("{what} must be a number")))
}

fn clean_opt(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

/// Plates: uppercase, single spaces. VINs: uppercase, no spaces.
pub fn norm_plate(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase()
}
pub fn norm_vin(s: &str) -> String {
    s.split_whitespace().collect::<String>().to_uppercase()
}

// ---------------------------------------------------------------------------------------------
// Generic updates

#[derive(Clone, Copy)]
enum Kind {
    /// Required text, cannot be cleared.
    Text,
    /// Optional text; an empty value clears it.
    Opt,
    Bool,
    Rate,
    Lang,
    Plate,
    Vin,
    Year,
    PartOrLabour,
    Price,
    Upper,
}

enum V {
    T(String),
    N(Option<String>),
    B(bool),
    D(Decimal),
    I(i32),
}

fn convert(kind: Kind, name: &str, raw: &str) -> R<V> {
    Ok(match kind {
        Kind::Text => V::T(clean_opt(raw).ok_or_else(|| CliError::new(format!("--{name} cannot be empty")))?),
        Kind::Opt => V::N(clean_opt(raw)),
        Kind::Bool => V::B(parse_bool(raw).ok_or_else(|| CliError::new(format!("--{name} must be on or off")))?),
        Kind::Rate => {
            let d = parse_decimal(raw, &format!("--{name}"))?;
            if d < Decimal::ZERO || d > Decimal::from(100) {
                return Err(CliError::new(format!("--{name} must be between 0 and 100")));
            }
            V::D(d)
        }
        Kind::Lang => match raw.trim().to_lowercase().as_str() {
            l @ ("ro" | "en") => V::T(l.to_string()),
            _ => return Err(CliError::new(format!("--{name} must be ro or en"))),
        },
        Kind::Plate => V::T(clean_opt(&norm_plate(raw)).ok_or_else(|| CliError::new(format!("--{name} cannot be empty")))?),
        Kind::Vin => V::T(clean_opt(&norm_vin(raw)).ok_or_else(|| CliError::new(format!("--{name} cannot be empty")))?),
        Kind::Year => {
            let y: i32 = raw.trim().parse().map_err(|_| CliError::new(format!("--{name} must be a year like 2015")))?;
            if !(1900..=2100).contains(&y) {
                return Err(CliError::new(format!("--{name} must be between 1900 and 2100")));
            }
            V::I(y)
        }
        Kind::PartOrLabour => match raw.trim().to_lowercase().as_str() {
            k @ ("part" | "labour") => V::T(k.to_string()),
            "labor" => V::T("labour".into()),
            _ => return Err(CliError::new(format!("--{name} must be part or labour"))),
        },
        Kind::Price => {
            let d = parse_decimal(raw, &format!("--{name}"))?;
            if d < Decimal::ZERO {
                return Err(CliError::new(format!("--{name} cannot be negative")));
            }
            V::D(d)
        }
        Kind::Upper => V::T(clean_opt(raw).ok_or_else(|| CliError::new(format!("--{name} cannot be empty")))?.to_uppercase()),
    })
}

type Sets = Vec<(&'static str, V)>;

fn collect_sets(p: &Parsed, spec: &[(&'static str, &'static str, Kind)]) -> R<Sets> {
    let mut out = Vec::new();
    for (opt_name, col, kind) in spec {
        if let Some(raw) = p.opts.get(*opt_name) {
            out.push((*col, convert(*kind, opt_name, raw)?));
        }
    }
    Ok(out)
}

fn push_v(qb: &mut QueryBuilder<Postgres>, v: V) {
    match v {
        V::T(s) => qb.push_bind(s),
        V::N(s) => qb.push_bind(s),
        V::B(b) => qb.push_bind(b),
        V::D(d) => qb.push_bind(d),
        V::I(i) => qb.push_bind(i),
    };
}

async fn apply_update(pool: &PgPool, table: &'static str, id: Uuid, sets: Sets, updated_by: Option<&str>) -> R<()> {
    if sets.is_empty() {
        return Err(CliError::new("nothing to change: pass at least one option"));
    }
    let mut qb = QueryBuilder::<Postgres>::new(format!("UPDATE {table} SET "));
    for (i, (col, v)) in sets.into_iter().enumerate() {
        if i > 0 {
            qb.push(", ");
        }
        qb.push(col).push(" = ");
        push_v(&mut qb, v);
    }
    qb.push(", updated_at = now()");
    if let Some(by) = updated_by {
        qb.push(", updated_by = ").push_bind(by.to_string());
    }
    qb.push(" WHERE id = ").push_bind(id).push(" AND deleted_at IS NULL");
    qb.build().execute(pool).await?;
    Ok(())
}

async fn one_json(pool: &PgPool, sql: &'static str, binds: &[Uuid]) -> R<Option<Value>> {
    let mut q = sqlx::query_scalar::<_, Value>(sql);
    for b in binds {
        q = q.bind(*b);
    }
    Ok(q.fetch_optional(pool).await?)
}

// ---------------------------------------------------------------------------------------------
// Services and access

async fn accessible(ctx: &Ctx<'_>) -> R<Vec<Svc>> {
    let rows: Vec<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT s.id, s.name, s.owner_email = $1 FROM services s WHERE s.deleted_at IS NULL AND (s.owner_email = $1 OR EXISTS (SELECT 1 FROM service_members m WHERE m.service_id = s.id AND m.deleted_at IS NULL AND m.email = $1)) ORDER BY s.created_at",
    )
    .bind(&ctx.email)
    .fetch_all(&ctx.st.pool)
    .await?;
    Ok(rows.into_iter().map(|(id, name, owner)| Svc { id, name, owner }).collect())
}

const NO_SERVICE: &str = "You have no service yet. Ask the user for the service name (and optionally legal name, CUI, J number, address, phone), then run: services create --name \"...\"";

/// Picks the service a command works on: --service, the only one, the default, or ask the user.
pub async fn resolve_service(ctx: &Ctx<'_>, p: &Parsed) -> R<Svc> {
    let all = accessible(ctx).await?;
    if all.is_empty() {
        return Err(CliError::new(NO_SERVICE));
    }
    if let Some(s) = opt(p, "service") {
        let s = s.trim();
        let found = match Uuid::parse_str(s) {
            Ok(id) => all.into_iter().find(|x| x.id == id),
            Err(_) => all.into_iter().find(|x| x.name.to_lowercase() == s.to_lowercase()),
        };
        return found.ok_or_else(|| CliError::new(format!("service '{s}' not found among your services. Run: services list")));
    }
    if all.len() == 1 {
        return Ok(all.into_iter().next().expect("one element"));
    }
    let default: Option<Uuid> = sqlx::query_scalar("SELECT default_service_id FROM user_settings WHERE email = $1").bind(&ctx.email).fetch_optional(&ctx.st.pool).await?.flatten();
    if let Some(d) = default {
        if let Some(pos) = all.iter().position(|x| x.id == d) {
            return Ok(all.into_iter().nth(pos).expect("position exists"));
        }
    }
    let names = all.iter().map(|x| format!("{} ({})", x.name, x.id)).collect::<Vec<_>>().join(", ");
    Err(CliError::new(format!("You belong to several services and none is the default. Ask the user which one to use, then repeat the command with --service <id|name>, or run: services set-default --service <id>. Services: {names}")))
}

fn owner_only(s: &Svc) -> R<()> {
    if s.owner {
        Ok(())
    } else {
        Err(CliError::new(format!("Only the owner of service '{}' can do this.", s.name)))
    }
}

async fn ids(ctx: &Ctx<'_>) -> R<Vec<Uuid>> {
    Ok(accessible(ctx).await?.into_iter().map(|s| s.id).collect())
}

const SERVICE_JSON: &str = "SELECT to_jsonb(t) FROM (SELECT s.id, s.name, s.legal_name, s.cui, s.reg_no, s.address, s.phone, s.email, s.terms, s.vat_enabled, s.vat_rate, s.currency, s.language, s.quote_prefix, s.quote_counter + 1 AS next_quote_number, s.owner_email, \
 EXISTS (SELECT 1 FROM service_stamps x WHERE x.service_id = s.id AND x.deleted_at IS NULL) AS has_stamp, \
 EXISTS (SELECT 1 FROM service_logos x WHERE x.service_id = s.id AND x.deleted_at IS NULL) AS has_logo, \
 s.created_at, s.updated_at FROM services s WHERE s.id = $1) t";

async fn service_json(ctx: &Ctx<'_>, id: Uuid) -> R<Value> {
    let mut v = one_json(&ctx.st.pool, SERVICE_JSON, &[id]).await?.ok_or_else(|| CliError::new("service not found"))?;
    let default: Option<Uuid> = sqlx::query_scalar("SELECT default_service_id FROM user_settings WHERE email = $1").bind(&ctx.email).fetch_optional(&ctx.st.pool).await?.flatten();
    let owner = v["owner_email"] == json!(ctx.email);
    v["role"] = json!(if owner { "owner" } else { "member" });
    v["is_default"] = json!(default == Some(id));
    Ok(v)
}

const SERVICE_SPEC: &[(&str, &str, Kind)] = &[
    ("name", "name", Kind::Text),
    ("legal-name", "legal_name", Kind::Opt),
    ("cui", "cui", Kind::Opt),
    ("reg-no", "reg_no", Kind::Opt),
    ("address", "address", Kind::Opt),
    ("phone", "phone", Kind::Opt),
    ("email", "email", Kind::Opt),
    ("terms", "terms", Kind::Opt),
    ("vat", "vat_enabled", Kind::Bool),
    ("vat-rate", "vat_rate", Kind::Rate),
    ("currency", "currency", Kind::Upper),
    ("language", "language", Kind::Lang),
    ("prefix", "quote_prefix", Kind::Upper),
];

async fn services_list(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let spec = ListSpec {
        select: "s.id, s.name, s.legal_name, s.cui, s.owner_email, s.created_at",
        from: "services s",
        search: &["s.name", "s.legal_name", "s.cui"],
        sorts: &[("name", "s.name"), ("created_at", "s.created_at")],
        default_sort: "created_at",
        default_desc: false,
    };
    let conds = vec![cond("s.deleted_at IS NULL", vec![]), cond(OWNER_OR_MEMBER, vec![Bind::Text(ctx.email.clone()), Bind::Text(ctx.email.clone())])];
    let mut out = query::run(&ctx.st.pool, &spec, p, conds).await?;
    let default: Option<Uuid> = sqlx::query_scalar("SELECT default_service_id FROM user_settings WHERE email = $1").bind(&ctx.email).fetch_optional(&ctx.st.pool).await?.flatten();
    if let Some(items) = out["items"].as_array_mut() {
        for it in items {
            let owner = it["owner_email"] == json!(ctx.email);
            it["role"] = json!(if owner { "owner" } else { "member" });
            it["is_default"] = json!(it["id"].as_str().and_then(|s| Uuid::parse_str(s).ok()) == default);
        }
    }
    if out["total"] == json!(0) && opt(p, "q").is_none() {
        out["hint"] = json!(NO_SERVICE);
    }
    Ok(out)
}

async fn services_create(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let name = need(p, "name")?.to_string();
    let get = |k: &str| opt(p, k).and_then(clean_opt);
    let vat_enabled = opt(p, "vat").map(|v| parse_bool(v).ok_or_else(|| CliError::new("--vat must be on or off"))).transpose()?.unwrap_or(true);
    let vat_rate = match opt(p, "vat-rate") {
        Some(v) => match convert(Kind::Rate, "vat-rate", v)? {
            V::D(d) => d,
            _ => unreachable!(),
        },
        None => Decimal::from(21),
    };
    let language = match opt(p, "language") {
        Some(v) => match convert(Kind::Lang, "language", v)? {
            V::T(t) => t,
            _ => unreachable!(),
        },
        None => "ro".into(),
    };
    let start: i64 = match opt(p, "start") {
        Some(v) => v.trim().parse::<i64>().ok().filter(|n| *n >= 1).ok_or_else(|| CliError::new("--start must be a number of 1 or more"))?,
        None => 1,
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO services (name, legal_name, cui, reg_no, address, phone, email, terms, vat_enabled, vat_rate, currency, language, quote_prefix, quote_counter, owner_email) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) RETURNING id",
    )
    .bind(&name)
    .bind(get("legal-name"))
    .bind(get("cui"))
    .bind(get("reg-no"))
    .bind(get("address"))
    .bind(get("phone"))
    .bind(get("email"))
    .bind(get("terms"))
    .bind(vat_enabled)
    .bind(vat_rate)
    .bind(get("currency").unwrap_or_else(|| "RON".into()).to_uppercase())
    .bind(&language)
    .bind(get("prefix").unwrap_or_else(|| "DEV".into()).to_uppercase())
    .bind(start - 1)
    .bind(&ctx.email)
    .fetch_one(&ctx.st.pool)
    .await?;
    // The first service becomes the default.
    sqlx::query("INSERT INTO user_settings (email, default_service_id) VALUES ($1, $2) ON CONFLICT (email) DO UPDATE SET default_service_id = COALESCE(user_settings.default_service_id, EXCLUDED.default_service_id), updated_at = now()")
        .bind(&ctx.email)
        .bind(id)
        .execute(&ctx.st.pool)
        .await?;
    let v = service_json(ctx, id).await?;
    Ok(with_not_set(v, p, &["legal-name", "cui", "reg-no", "address", "phone", "email", "terms"]))
}

async fn services_update(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let sets = collect_sets(p, SERVICE_SPEC)?;
    apply_update(&ctx.st.pool, "services", s.id, sets, None).await?;
    service_json(ctx, s.id).await
}

async fn services_delete(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    owner_only(&s)?;
    if opt(p, "confirm").is_none() {
        return Err(CliError::new(format!("This deletes service '{}'. Ask the user to confirm, then repeat with --confirm.", s.name)));
    }
    sqlx::query("UPDATE services SET deleted_at = now() WHERE id = $1").bind(s.id).execute(&ctx.st.pool).await?;
    Ok(json!({"deleted": s.id, "name": s.name}))
}

async fn services_set_default(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    if opt(p, "service").is_none() {
        return Err(CliError::new("pass --service <id|name>"));
    }
    let s = resolve_service(ctx, p).await?;
    sqlx::query("INSERT INTO user_settings (email, default_service_id) VALUES ($1, $2) ON CONFLICT (email) DO UPDATE SET default_service_id = EXCLUDED.default_service_id, updated_at = now()")
        .bind(&ctx.email)
        .bind(s.id)
        .execute(&ctx.st.pool)
        .await?;
    Ok(json!({"default_service": s.id, "name": s.name}))
}

// ---------------------------------------------------------------------------------------------
// Members

async fn members_list(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    owner_only(&s)?;
    let spec = ListSpec {
        select: "x.email, x.role, x.created_at",
        from: "(SELECT s.id AS service_id, s.owner_email AS email, 'owner'::text AS role, s.created_at FROM services s WHERE s.deleted_at IS NULL UNION ALL SELECT m.service_id, m.email, 'member'::text, m.created_at FROM service_members m WHERE m.deleted_at IS NULL) x",
        search: &["x.email"],
        sorts: &[("email", "x.email"), ("created_at", "x.created_at")],
        default_sort: "created_at",
        default_desc: false,
    };
    query::run(&ctx.st.pool, &spec, p, vec![cond("x.service_id = {}", vec![Bind::Uuid(s.id)])]).await
}

fn valid_email(e: &str) -> bool {
    let mut parts = e.split('@');
    matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if !a.is_empty() && b.contains('.') && !e.contains(char::is_whitespace))
}

async fn members_add(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    owner_only(&s)?;
    let email = norm_email(need(p, "email")?);
    if !valid_email(&email) {
        return Err(CliError::new("--email is not a valid email address"));
    }
    if email == ctx.email {
        return Err(CliError::new("You are the owner of this service already."));
    }
    sqlx::query("INSERT INTO service_members (service_id, email) VALUES ($1, $2)").bind(s.id).bind(&email).execute(&ctx.st.pool).await?;
    Ok(json!({"service": s.id, "member": email, "note": "No invitation was sent. The person gets access when they sign in to perampa with this email."}))
}

async fn members_remove(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    owner_only(&s)?;
    let email = norm_email(need(p, "email")?);
    let r = sqlx::query("UPDATE service_members SET deleted_at = now() WHERE service_id = $1 AND email = $2 AND deleted_at IS NULL").bind(s.id).bind(&email).execute(&ctx.st.pool).await?;
    if r.rows_affected() == 0 {
        return Err(CliError::new("that email is not a member of this service"));
    }
    Ok(json!({"service": s.id, "removed": email}))
}

// ---------------------------------------------------------------------------------------------
// Customers

async fn customer_service(ctx: &Ctx<'_>, id: Uuid) -> R<Uuid> {
    let allowed = ids(ctx).await?;
    sqlx::query_scalar("SELECT service_id FROM customers WHERE id = $1 AND deleted_at IS NULL AND service_id = ANY($2)")
        .bind(id)
        .bind(&allowed)
        .fetch_optional(&ctx.st.pool)
        .await?
        .ok_or_else(|| CliError::new("customer not found"))
}

async fn customers_list(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let spec = ListSpec {
        select: "c.id, c.kind, c.name, c.cui, c.reg_no, c.address, c.phone, c.email, (c.cnp_enc IS NOT NULL) AS has_cnp, c.created_at, c.updated_at",
        from: "customers c",
        search: &["c.name", "c.cui", "c.reg_no", "c.phone", "c.email", "c.address"],
        sorts: &[("name", "c.name"), ("created_at", "c.created_at"), ("updated_at", "c.updated_at")],
        default_sort: "name",
        default_desc: false,
    };
    let mut conds = vec![cond("c.deleted_at IS NULL", vec![]), cond("c.service_id = {}", vec![Bind::Uuid(s.id)])];
    if let Some(k) = opt(p, "kind") {
        conds.push(cond("c.kind = {}", vec![Bind::Text(k.trim().to_lowercase())]));
    }
    if let Some(c) = opt(p, "cui") {
        conds.push(cond("upper(c.cui) = {}", vec![Bind::Text(c.trim().to_uppercase())]));
    }
    query::run(&ctx.st.pool, &spec, p, conds).await
}

async fn customers_get(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    customer_service(ctx, id).await?;
    let mut v = one_json(&ctx.st.pool, "SELECT to_jsonb(t) FROM (SELECT c.id, c.service_id, c.kind, c.name, c.cui, c.reg_no, c.address, c.phone, c.email, c.created_by, c.updated_by, c.created_at, c.updated_at FROM customers c WHERE c.id = $1) t", &[id])
        .await?
        .ok_or_else(|| CliError::new("customer not found"))?;
    let enc: Option<Vec<u8>> = sqlx::query_scalar("SELECT cnp_enc FROM customers WHERE id = $1").bind(id).fetch_one(&ctx.st.pool).await?;
    v["cnp"] = match enc {
        Some(e) => json!(String::from_utf8_lossy(&ctx.st.crypto.decrypt(&e)?)),
        None => Value::Null,
    };
    v["cars"] = one_json(&ctx.st.pool, "SELECT coalesce(jsonb_agg(to_jsonb(t)), '[]'::jsonb) FROM (SELECT id, vin, plate, make, model, year FROM cars WHERE customer_id = $1 AND deleted_at IS NULL ORDER BY plate) t", &[id]).await?.unwrap_or(json!([]));
    Ok(v)
}

fn customer_kind(p: &Parsed) -> R<String> {
    match opt(p, "kind").map(|s| s.trim().to_lowercase()).as_deref() {
        None | Some("individual") | Some("person") | Some("pf") => Ok("individual".into()),
        Some("company") | Some("pj") => Ok("company".into()),
        Some(_) => Err(CliError::new("--kind must be individual or company")),
    }
}

async fn customers_create(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let name = need(p, "name")?.to_string();
    let kind = customer_kind(p)?;
    let get = |k: &str| opt(p, k).and_then(clean_opt);
    if kind == "individual" && (get("cui").is_some() || get("reg-no").is_some()) {
        return Err(CliError::new("--cui and --reg-no are for companies; use --kind company"));
    }
    if kind == "company" && get("cnp").is_some() {
        return Err(CliError::new("--cnp is for individuals"));
    }
    let cnp_enc = match get("cnp") {
        Some(c) => Some(ctx.st.crypto.encrypt(c.as_bytes())?),
        None => None,
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO customers (service_id, kind, name, cnp_enc, cui, reg_no, address, phone, email, created_by, updated_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$10) RETURNING id",
    )
    .bind(s.id)
    .bind(&kind)
    .bind(&name)
    .bind(cnp_enc)
    .bind(get("cui"))
    .bind(get("reg-no"))
    .bind(get("address"))
    .bind(get("phone"))
    .bind(get("email"))
    .bind(&ctx.email)
    .fetch_one(&ctx.st.pool)
    .await?;
    let v = customers_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await?;
    let optional: &[&str] = if kind == "company" { &["cui", "reg-no", "address", "phone", "email"] } else { &["cnp", "address", "phone", "email"] };
    Ok(with_not_set(v, p, optional))
}

async fn customers_update(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    customer_service(ctx, id).await?;
    let mut sets = collect_sets(p, &[("name", "name", Kind::Text), ("cui", "cui", Kind::Opt), ("reg-no", "reg_no", Kind::Opt), ("address", "address", Kind::Opt), ("phone", "phone", Kind::Opt), ("email", "email", Kind::Opt)])?;
    if let Some(c) = opt(p, "cnp") {
        let enc = match clean_opt(c) {
            Some(c) => Some(ctx.st.crypto.encrypt(c.as_bytes())?),
            None => None,
        };
        // Stored as bytea; bound separately below.
        sqlx::query("UPDATE customers SET cnp_enc = $2, updated_at = now(), updated_by = $3 WHERE id = $1").bind(id).bind(enc).bind(&ctx.email).execute(&ctx.st.pool).await?;
        if sets.is_empty() {
            return customers_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await;
        }
    }
    apply_update(&ctx.st.pool, "customers", id, std::mem::take(&mut sets), Some(&ctx.email)).await?;
    customers_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await
}

async fn customers_delete(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    customer_service(ctx, id).await?;
    sqlx::query("UPDATE customers SET deleted_at = now(), updated_by = $2 WHERE id = $1").bind(id).bind(&ctx.email).execute(&ctx.st.pool).await?;
    sqlx::query("UPDATE cars SET deleted_at = now(), updated_by = $2 WHERE customer_id = $1 AND deleted_at IS NULL").bind(id).bind(&ctx.email).execute(&ctx.st.pool).await?;
    Ok(json!({"deleted": id, "note": "The customer's cars were deleted too. Existing quotes are kept."}))
}

// ---------------------------------------------------------------------------------------------
// Cars

async fn car_customer(ctx: &Ctx<'_>, id: Uuid) -> R<Uuid> {
    let allowed = ids(ctx).await?;
    sqlx::query_scalar("SELECT k.customer_id FROM cars k JOIN customers c ON c.id = k.customer_id WHERE k.id = $1 AND k.deleted_at IS NULL AND c.service_id = ANY($2)")
        .bind(id)
        .bind(&allowed)
        .fetch_optional(&ctx.st.pool)
        .await?
        .ok_or_else(|| CliError::new("car not found"))
}

async fn cars_list(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let spec = ListSpec {
        select: "k.id, k.customer_id, c.name AS customer_name, k.vin, k.plate, k.make, k.model, k.year, k.created_at, k.updated_at",
        from: "cars k JOIN customers c ON c.id = k.customer_id",
        search: &["k.vin", "k.plate", "k.make", "k.model", "c.name"],
        sorts: &[("plate", "k.plate"), ("make", "k.make"), ("created_at", "k.created_at")],
        default_sort: "plate",
        default_desc: false,
    };
    let mut conds = vec![cond("k.deleted_at IS NULL AND c.deleted_at IS NULL", vec![]), cond("c.service_id = {}", vec![Bind::Uuid(s.id)])];
    if let Some(c) = opt_uuid(p, "customer")? {
        conds.push(cond("k.customer_id = {}", vec![Bind::Uuid(c)]));
    }
    query::run(&ctx.st.pool, &spec, p, conds).await
}

async fn cars_get(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    car_customer(ctx, id).await?;
    one_json(&ctx.st.pool, "SELECT to_jsonb(t) FROM (SELECT k.id, k.customer_id, c.name AS customer_name, k.vin, k.plate, k.make, k.model, k.year, k.created_by, k.updated_by, k.created_at, k.updated_at FROM cars k JOIN customers c ON c.id = k.customer_id WHERE k.id = $1) t", &[id])
        .await?
        .ok_or_else(|| CliError::new("car not found"))
}

async fn cars_create(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let customer = parse_uuid(need(p, "customer")?, "--customer")?;
    customer_service(ctx, customer).await?;
    let vin = match convert(Kind::Vin, "vin", need(p, "vin")?)? {
        V::T(t) => t,
        _ => unreachable!(),
    };
    let plate = match convert(Kind::Plate, "plate", need(p, "plate")?)? {
        V::T(t) => t,
        _ => unreachable!(),
    };
    let year = match convert(Kind::Year, "year", need(p, "year")?)? {
        V::I(i) => i,
        _ => unreachable!(),
    };
    let id: Uuid = sqlx::query_scalar("INSERT INTO cars (customer_id, vin, plate, make, model, year, created_by, updated_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$7) RETURNING id")
        .bind(customer)
        .bind(vin)
        .bind(plate)
        .bind(need(p, "make")?)
        .bind(need(p, "model")?)
        .bind(year)
        .bind(&ctx.email)
        .fetch_one(&ctx.st.pool)
        .await?;
    cars_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await
}

async fn cars_update(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    car_customer(ctx, id).await?;
    let sets = collect_sets(p, &[("vin", "vin", Kind::Vin), ("plate", "plate", Kind::Plate), ("make", "make", Kind::Text), ("model", "model", Kind::Text), ("year", "year", Kind::Year)])?;
    apply_update(&ctx.st.pool, "cars", id, sets, Some(&ctx.email)).await?;
    cars_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await
}

async fn cars_delete(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    car_customer(ctx, id).await?;
    sqlx::query("UPDATE cars SET deleted_at = now(), updated_by = $2 WHERE id = $1").bind(id).bind(&ctx.email).execute(&ctx.st.pool).await?;
    Ok(json!({"deleted": id, "note": "Existing quotes are kept."}))
}

// ---------------------------------------------------------------------------------------------
// Catalog

async fn catalog_service(ctx: &Ctx<'_>, id: Uuid) -> R<Uuid> {
    let allowed = ids(ctx).await?;
    sqlx::query_scalar("SELECT service_id FROM catalog_items WHERE id = $1 AND deleted_at IS NULL AND service_id = ANY($2)")
        .bind(id)
        .bind(&allowed)
        .fetch_optional(&ctx.st.pool)
        .await?
        .ok_or_else(|| CliError::new("catalog item not found"))
}

async fn catalog_list(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let spec = ListSpec {
        select: "i.id, i.kind, i.name, i.unit, i.default_price, i.updated_at",
        from: "catalog_items i",
        search: &["i.name"],
        sorts: &[("name", "i.name"), ("default_price", "i.default_price"), ("updated_at", "i.updated_at")],
        default_sort: "name",
        default_desc: false,
    };
    let mut conds = vec![cond("i.deleted_at IS NULL", vec![]), cond("i.service_id = {}", vec![Bind::Uuid(s.id)])];
    if let Some(k) = opt(p, "kind") {
        conds.push(cond("i.kind = {}", vec![Bind::Text(k.trim().to_lowercase())]));
    }
    let mut out = query::run(&ctx.st.pool, &spec, p, conds).await?;
    out["note"] = json!("default_price is WITHOUT VAT");
    Ok(out)
}

async fn catalog_add(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let kind = match opt(p, "kind") {
        Some(k) => match convert(Kind::PartOrLabour, "kind", k)? {
            V::T(t) => t,
            _ => unreachable!(),
        },
        None => "part".into(),
    };
    let price = match convert(Kind::Price, "price", need(p, "price")?)? {
        V::D(d) => d,
        _ => unreachable!(),
    };
    let row: Value = sqlx::query_scalar(
        "WITH up AS (INSERT INTO catalog_items (service_id, kind, name, unit, default_price) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (service_id, lower(name)) WHERE deleted_at IS NULL DO UPDATE SET kind = EXCLUDED.kind, unit = EXCLUDED.unit, default_price = EXCLUDED.default_price, updated_at = now() RETURNING id, kind, name, unit, default_price) SELECT to_jsonb(up) FROM up",
    )
    .bind(s.id)
    .bind(kind)
    .bind(need(p, "name")?)
    .bind(need(p, "unit")?)
    .bind(price)
    .fetch_one(&ctx.st.pool)
    .await?;
    Ok(row)
}

async fn catalog_update(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    catalog_service(ctx, id).await?;
    let sets = collect_sets(p, &[("name", "name", Kind::Text), ("kind", "kind", Kind::PartOrLabour), ("unit", "unit", Kind::Text), ("price", "default_price", Kind::Price)])?;
    apply_update(&ctx.st.pool, "catalog_items", id, sets, None).await?;
    one_json(&ctx.st.pool, "SELECT to_jsonb(t) FROM (SELECT id, kind, name, unit, default_price FROM catalog_items WHERE id = $1) t", &[id]).await?.ok_or_else(|| CliError::new("catalog item not found"))
}

async fn catalog_delete(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    catalog_service(ctx, id).await?;
    sqlx::query("UPDATE catalog_items SET deleted_at = now() WHERE id = $1").bind(id).execute(&ctx.st.pool).await?;
    Ok(json!({"deleted": id}))
}

// ---------------------------------------------------------------------------------------------
// Quotes

async fn quote_service(ctx: &Ctx<'_>, id: Uuid) -> R<Uuid> {
    let allowed = ids(ctx).await?;
    sqlx::query_scalar("SELECT service_id FROM quotes WHERE id = $1 AND deleted_at IS NULL AND service_id = ANY($2)")
        .bind(id)
        .bind(&allowed)
        .fetch_optional(&ctx.st.pool)
        .await?
        .ok_or_else(|| CliError::new("quote not found"))
}

async fn quotes_list(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let spec = ListSpec {
        select: "q.id, q.name, q.number, q.customer_id, c.name AS customer_name, q.car_id, k.plate, k.make, k.model, q.odometer_km, q.created_by, q.created_at, q.updated_at",
        from: "quotes q JOIN customers c ON c.id = q.customer_id JOIN cars k ON k.id = q.car_id",
        search: &["q.name", "c.name", "k.plate", "k.vin", "q.notes"],
        sorts: &[("number", "q.number"), ("created_at", "q.created_at"), ("updated_at", "q.updated_at"), ("customer", "c.name")],
        default_sort: "number",
        default_desc: true,
    };
    let mut conds = vec![cond("q.deleted_at IS NULL", vec![]), cond("q.service_id = {}", vec![Bind::Uuid(s.id)])];
    if let Some(c) = opt_uuid(p, "customer")? {
        conds.push(cond("q.customer_id = {}", vec![Bind::Uuid(c)]));
    }
    if let Some(c) = opt_uuid(p, "car")? {
        conds.push(cond("q.car_id = {}", vec![Bind::Uuid(c)]));
    }
    query::run(&ctx.st.pool, &spec, p, conds).await
}

async fn quotes_get(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    quote_service(ctx, id).await?;
    let (doc, _) = load_doc(ctx.st, id).await?.ok_or_else(|| CliError::new("quote not found"))?;
    Ok(doc.to_agent_json())
}

fn parse_odometer(s: &str) -> R<i32> {
    let n: i32 = s.trim().replace(['.', ' '], "").parse().map_err(|_| CliError::new("--odometer must be a whole number of kilometers"))?;
    if n < 0 {
        return Err(CliError::new("--odometer cannot be negative"));
    }
    Ok(n)
}

async fn insert_lines(tx: &mut sqlx::Transaction<'_, Postgres>, service_id: Uuid, quote_id: Uuid, lines: &[LineIn]) -> R<()> {
    for (i, l) in lines.iter().enumerate() {
        sqlx::query("INSERT INTO quote_lines (quote_id, position, kind, description, unit, quantity, unit_price, discount_kind, discount_value) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)")
            .bind(quote_id)
            .bind(i as i32 + 1)
            .bind(&l.kind)
            .bind(&l.description)
            .bind(&l.unit)
            .bind(l.quantity)
            .bind(l.unit_price)
            .bind(l.discount.as_ref().map(|d| d.kind.as_str()))
            .bind(l.discount.as_ref().map(|d| d.value))
            .execute(&mut **tx)
            .await?;
        // Remember the item for later quotes; quote lines copy values and never reference the catalog.
        sqlx::query("INSERT INTO catalog_items (service_id, kind, name, unit, default_price) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (service_id, lower(name)) WHERE deleted_at IS NULL DO UPDATE SET kind = EXCLUDED.kind, unit = EXCLUDED.unit, default_price = EXCLUDED.default_price, updated_at = now()")
            .bind(service_id)
            .bind(&l.kind)
            .bind(&l.description)
            .bind(&l.unit)
            .bind(l.unit_price)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

fn quote_discount(raw: &str) -> R<Option<Discount>> {
    let t = raw.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    Discount::parse(t).map(Some).map_err(CliError::new)
}

async fn quotes_create(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let customer = parse_uuid(need(p, "customer")?, "--customer")?;
    let car = parse_uuid(need(p, "car")?, "--car")?;
    let odometer = parse_odometer(need(p, "odometer")?)?;
    let lines = parse_lines(need(p, "lines")?)?;
    let discount = opt(p, "discount").map(quote_discount).transpose()?.flatten();
    let notes = opt(p, "notes").and_then(clean_opt);

    let ok: Option<Uuid> = sqlx::query_scalar("SELECT k.id FROM cars k JOIN customers c ON c.id = k.customer_id WHERE k.id = $1 AND k.customer_id = $2 AND c.service_id = $3 AND k.deleted_at IS NULL AND c.deleted_at IS NULL")
        .bind(car)
        .bind(customer)
        .bind(s.id)
        .fetch_optional(&ctx.st.pool)
        .await?;
    if ok.is_none() {
        return Err(CliError::new("customer or car not found in this service, or the car does not belong to that customer"));
    }

    let mut tx = ctx.st.pool.begin().await?;
    let (number, prefix): (i64, String) = sqlx::query_as("UPDATE services SET quote_counter = quote_counter + 1 WHERE id = $1 RETURNING quote_counter, quote_prefix").bind(s.id).fetch_one(&mut *tx).await?;
    let name = format!("{prefix} {number:03}");
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO quotes (service_id, customer_id, car_id, number, name, odometer_km, notes, discount_kind, discount_value, created_by, updated_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$10) RETURNING id",
    )
    .bind(s.id)
    .bind(customer)
    .bind(car)
    .bind(number)
    .bind(&name)
    .bind(odometer)
    .bind(notes)
    .bind(discount.as_ref().map(|d| d.kind.as_str()))
    .bind(discount.as_ref().map(|d| d.value))
    .bind(&ctx.email)
    .fetch_one(&mut *tx)
    .await?;
    insert_lines(&mut tx, s.id, id, &lines).await?;
    tx.commit().await?;
    let v = quotes_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await?;
    Ok(with_not_set(v, p, &["notes", "discount"]))
}

async fn quotes_update(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    let service_id = quote_service(ctx, id).await?;
    if !["odometer", "lines", "discount", "notes"].iter().any(|k| p.opts.contains_key(*k)) {
        return Err(CliError::new("nothing to change: pass at least one option"));
    }
    let mut tx = ctx.st.pool.begin().await?;
    if let Some(o) = opt(p, "odometer") {
        sqlx::query("UPDATE quotes SET odometer_km = $2 WHERE id = $1").bind(id).bind(parse_odometer(o)?).execute(&mut *tx).await?;
    }
    if let Some(n) = opt(p, "notes") {
        sqlx::query("UPDATE quotes SET notes = $2 WHERE id = $1").bind(id).bind(clean_opt(n)).execute(&mut *tx).await?;
    }
    if let Some(d) = opt(p, "discount") {
        let d = quote_discount(d)?;
        sqlx::query("UPDATE quotes SET discount_kind = $2, discount_value = $3 WHERE id = $1").bind(id).bind(d.as_ref().map(|d| d.kind.as_str())).bind(d.as_ref().map(|d| d.value)).execute(&mut *tx).await?;
    }
    if let Some(l) = opt(p, "lines") {
        let lines = parse_lines(l)?;
        sqlx::query("UPDATE quote_lines SET deleted_at = now() WHERE quote_id = $1 AND deleted_at IS NULL").bind(id).execute(&mut *tx).await?;
        insert_lines(&mut tx, service_id, id, &lines).await?;
    }
    sqlx::query("UPDATE quotes SET updated_at = now(), updated_by = $2 WHERE id = $1").bind(id).bind(&ctx.email).execute(&mut *tx).await?;
    tx.commit().await?;
    quotes_get(ctx, &Parsed { cmd: p.cmd, positional: vec![id.to_string()], opts: Default::default() }).await
}

async fn quotes_delete(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    quote_service(ctx, id).await?;
    sqlx::query("UPDATE quotes SET deleted_at = now(), updated_by = $2 WHERE id = $1").bind(id).bind(&ctx.email).execute(&ctx.st.pool).await?;
    Ok(json!({"deleted": id, "note": "The quote number is never reused. Share links already given to customers keep working until they expire."}))
}

async fn quotes_pdf(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    quote_service(ctx, id).await?;
    let (doc, _) = load_doc(ctx.st, id).await?.ok_or_else(|| CliError::new("quote not found"))?;
    let (code, _) = links::create(&ctx.st.pool, "pdf", id, Duration::minutes(15), &ctx.email).await?;
    Ok(json!({"download_url": format!("{}/d/{}", ctx.st.config.base_url, code), "valid_minutes": 15, "file_name": doc.file_name(), "note": "Give this link to the user exactly as it is; it expires in 15 minutes."}))
}

async fn quotes_share(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let id = id_arg(p)?;
    let ttl = links::ttl_from(num_opt(p, "days")?, num_opt(p, "hours")?, Duration::days(30)).map_err(CliError::new)?;
    quote_service(ctx, id).await?;
    let (doc, _) = load_doc(ctx.st, id).await?.ok_or_else(|| CliError::new("quote not found"))?;
    let payload = ctx.st.crypto.encrypt(&serde_json::to_vec(&doc).map_err(|e| CliError::new(e.to_string()))?)?;
    let snap: Uuid = sqlx::query_scalar("INSERT INTO share_snapshots (payload_enc, created_by) VALUES ($1, $2) RETURNING id").bind(payload).bind(&ctx.email).fetch_one(&ctx.st.pool).await?;
    let (code, expires) = links::create(&ctx.st.pool, "share", snap, ttl, &ctx.email).await?;
    let expires = expires.to_rfc3339_opts(SecondsFormat::Secs, true);
    Ok(json!({"share_url": format!("{}/s/{}", ctx.st.config.base_url, code), "valid_hours": ttl.num_hours(), "expires_at": expires, "note": "Give this link to the user exactly as it is. It shows a frozen copy of the quote as it is now; later edits are not reflected. It cannot be revoked and stays valid until it expires."}))
}

// ---------------------------------------------------------------------------------------------
// Stamp and logo

async fn upload_link(ctx: &Ctx<'_>, p: &Parsed, kind: &'static str) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    let (code, _) = links::create(&ctx.st.pool, kind, s.id, Duration::minutes(15), &ctx.email).await?;
    Ok(json!({"upload_url": format!("{}/upload/{}", ctx.st.config.base_url, code), "valid_minutes": 15, "service": s.name, "note": format!("Give this link to the user exactly as it is. They open it on a phone (camera) or computer (file) to upload the {kind}. It expires in 15 minutes.")}))
}

async fn image_delete(ctx: &Ctx<'_>, p: &Parsed, table: &'static str, what: &str) -> R<Value> {
    let s = resolve_service(ctx, p).await?;
    sqlx::query(sqlx::AssertSqlSafe(format!("UPDATE {table} SET deleted_at = now() WHERE service_id = $1 AND deleted_at IS NULL"))).bind(s.id).execute(&ctx.st.pool).await?;
    Ok(json!({"service": s.id, "removed": what}))
}

// ---------------------------------------------------------------------------------------------

pub async fn dispatch(ctx: &Ctx<'_>, p: &Parsed) -> R<Value> {
    let cmd: &Cmd = p.cmd;
    match cmd.name().as_str() {
        "services list" => services_list(ctx, p).await,
        "services get" => {
            let s = resolve_service(ctx, p).await?;
            service_json(ctx, s.id).await
        }
        "services create" => services_create(ctx, p).await,
        "services update" => services_update(ctx, p).await,
        "services delete" => services_delete(ctx, p).await,
        "services set-default" => services_set_default(ctx, p).await,
        "members list" => members_list(ctx, p).await,
        "members add" => members_add(ctx, p).await,
        "members remove" => members_remove(ctx, p).await,
        "customers list" => customers_list(ctx, p).await,
        "customers get" => customers_get(ctx, p).await,
        "customers create" => customers_create(ctx, p).await,
        "customers update" => customers_update(ctx, p).await,
        "customers delete" => customers_delete(ctx, p).await,
        "cars list" => cars_list(ctx, p).await,
        "cars get" => cars_get(ctx, p).await,
        "cars create" => cars_create(ctx, p).await,
        "cars update" => cars_update(ctx, p).await,
        "cars delete" => cars_delete(ctx, p).await,
        "quotes list" => quotes_list(ctx, p).await,
        "quotes get" => quotes_get(ctx, p).await,
        "quotes create" => quotes_create(ctx, p).await,
        "quotes update" => quotes_update(ctx, p).await,
        "quotes delete" => quotes_delete(ctx, p).await,
        "quotes pdf" => quotes_pdf(ctx, p).await,
        "quotes share" => quotes_share(ctx, p).await,
        "catalog list" => catalog_list(ctx, p).await,
        "catalog add" => catalog_add(ctx, p).await,
        "catalog update" => catalog_update(ctx, p).await,
        "catalog delete" => catalog_delete(ctx, p).await,
        "stamp upload-link" => upload_link(ctx, p, "stamp").await,
        "stamp delete" => image_delete(ctx, p, "service_stamps", "stamp").await,
        "logo upload-link" => upload_link(ctx, p, "logo").await,
        "logo delete" => image_delete(ctx, p, "service_logos", "logo").await,
        other => Err(CliError::new(format!("command '{other}' is not implemented"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_set_lists_only_missing_optional_fields() {
        let p = crate::cli::parse::parse("customers create --name Ion --phone 0722 --email \"\"").unwrap();
        let v = with_not_set(json!({"id": 1}), &p, &["phone", "email", "address"]);
        assert_eq!(v["not_set"], json!(["email", "address"]));
        assert_eq!(v["id"], 1);
    }

    #[test]
    fn parses_booleans() {
        assert_eq!(parse_bool("ON"), Some(true));
        assert_eq!(parse_bool("nu"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
    }

    #[test]
    fn normalises_plates_and_vins() {
        assert_eq!(norm_plate("  b  123 abc "), "B 123 ABC");
        assert_eq!(norm_vin("wvw zzz 1jz xw 000001"), "WVWZZZ1JZXW000001");
    }

    #[test]
    fn converts_values_by_kind() {
        assert!(matches!(convert(Kind::Rate, "vat-rate", "19").unwrap(), V::D(_)));
        assert!(convert(Kind::Rate, "vat-rate", "150").is_err());
        assert!(convert(Kind::Year, "year", "1800").is_err());
        assert!(convert(Kind::Year, "year", "abc").is_err());
        assert!(convert(Kind::Lang, "language", "fr").is_err());
        assert!(matches!(convert(Kind::Opt, "phone", "  ").unwrap(), V::N(None)));
        assert!(convert(Kind::Text, "name", " ").is_err());
        assert!(matches!(convert(Kind::PartOrLabour, "kind", "labor").unwrap(), V::T(t) if t == "labour"));
        assert!(convert(Kind::Price, "price", "-1").is_err());
    }

    #[test]
    fn odometer_must_be_a_whole_number() {
        assert_eq!(parse_odometer("123456").unwrap(), 123_456);
        assert_eq!(parse_odometer("123.456").unwrap(), 123_456);
        assert!(parse_odometer("12,5").is_err());
        assert!(parse_odometer("-1").is_err());
        assert!(parse_odometer("abc").is_err());
    }

    #[test]
    fn quote_discount_none_clears() {
        assert!(quote_discount("none").unwrap().is_none());
        assert!(quote_discount("").unwrap().is_none());
        assert!(quote_discount("10%").unwrap().is_some());
        assert!(quote_discount("x").is_err());
    }

    #[test]
    fn validates_emails() {
        assert!(valid_email("ion@exemplu.ro"));
        assert!(!valid_email("ion@exemplu"));
        assert!(!valid_email("ion"));
        assert!(!valid_email("a@b@c.ro"));
        assert!(!valid_email("ion @x.ro"));
    }
}
