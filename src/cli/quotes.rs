//! Quote loading, line parsing and snapshot helpers shared by the quote commands and the web endpoints.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::error::{CliError, R};
use crate::app::AppState;
use crate::money::{line_total, totals, Discount, DiscountKind};
use crate::pdf::{CarInfo, CustomerInfo, LineDoc, QuoteDoc, QuoteInfo, ServiceInfo};
use crate::util::b64;

#[derive(Debug, PartialEq)]
pub struct LineIn {
    pub kind: String,
    pub description: String,
    pub unit: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub discount: Option<Discount>,
}

fn dec(v: &Value, what: &str) -> R<Decimal> {
    let parsed = match v {
        Value::String(s) => s.trim().replace(',', ".").parse::<Decimal>().ok(),
        Value::Number(n) => n.to_string().parse::<Decimal>().ok(),
        _ => None,
    };
    parsed.ok_or_else(|| CliError::new(format!("{what} must be a number")))
}

/// Parses the JSON `--lines` argument.
pub fn parse_lines(s: &str) -> R<Vec<LineIn>> {
    let v: Value = serde_json::from_str(s).map_err(|e| CliError::new(format!("--lines is not valid JSON: {e}. Run `help quotes create` for the format.")))?;
    let arr = v.as_array().ok_or_else(|| CliError::new("--lines must be a JSON array"))?;
    if arr.is_empty() {
        return Err(CliError::new("a quote needs at least one line"));
    }
    let mut out = Vec::new();
    for (i, item) in arr.iter().enumerate() {
        let n = i + 1;
        let obj = item.as_object().ok_or_else(|| CliError::new(format!("line {n} must be an object")))?;
        let text = |k: &str| obj.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let kind = match text("type").unwrap_or("part") {
            k @ ("part" | "labour") => k.to_string(),
            "labor" => "labour".to_string(),
            other => return Err(CliError::new(format!("line {n}: type must be 'part' or 'labour', got '{other}'"))),
        };
        let description = text("description").ok_or_else(|| CliError::new(format!("line {n}: description is required")))?.to_string();
        let unit = text("unit").unwrap_or("pcs").to_string();
        let quantity = dec(obj.get("quantity").ok_or_else(|| CliError::new(format!("line {n}: quantity is required")))?, &format!("line {n}: quantity"))?;
        if quantity <= Decimal::ZERO {
            return Err(CliError::new(format!("line {n}: quantity must be greater than 0")));
        }
        let price_v = obj.get("unit_price").or_else(|| obj.get("price")).ok_or_else(|| CliError::new(format!("line {n}: unit_price is required")))?;
        let unit_price = dec(price_v, &format!("line {n}: unit_price"))?;
        if unit_price < Decimal::ZERO {
            return Err(CliError::new(format!("line {n}: unit_price cannot be negative")));
        }
        let discount = match obj.get("discount") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.trim().is_empty() => None,
            Some(Value::String(s)) => Some(Discount::parse(s).map_err(|e| CliError::new(format!("line {n}: {e}")))?),
            Some(Value::Number(num)) => Some(Discount::parse(&num.to_string()).map_err(|e| CliError::new(format!("line {n}: {e}")))?),
            Some(_) => return Err(CliError::new(format!("line {n}: discount must be a string like '10%' or a number"))),
        };
        out.push(LineIn { kind, description, unit, quantity, unit_price, discount });
    }
    Ok(out)
}

#[derive(sqlx::FromRow)]
struct QRow {
    id: Uuid,
    service_id: Uuid,
    customer_id: Uuid,
    car_id: Uuid,
    number: i64,
    name: String,
    odometer_km: i32,
    notes: Option<String>,
    discount_kind: Option<String>,
    discount_value: Option<Decimal>,
    created_by: String,
    updated_by: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct LRow {
    position: i32,
    kind: String,
    description: String,
    unit: String,
    quantity: Decimal,
    unit_price: Decimal,
    discount_kind: Option<String>,
    discount_value: Option<Decimal>,
}

pub fn discount_from_db(kind: Option<String>, value: Option<Decimal>) -> Option<Discount> {
    match (kind.as_deref().and_then(DiscountKind::from_db), value) {
        (Some(kind), Some(value)) => Some(Discount { kind, value }),
        _ => None,
    }
}

async fn load_image(st: &AppState, table: &str, service_id: Uuid) -> R<Option<String>> {
    let sql = format!("SELECT image_enc FROM {table} WHERE service_id = $1 AND deleted_at IS NULL");
    let row: Option<Vec<u8>> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).bind(service_id).fetch_optional(&st.pool).await?;
    match row {
        None => Ok(None),
        Some(enc) => Ok(Some(b64(&st.crypto.decrypt(&enc)?))),
    }
}

/// Loads a quote with everything needed to describe or render it. Returns the owning service id too.
pub async fn load_doc(st: &AppState, quote_id: Uuid) -> R<Option<(QuoteDoc, Uuid)>> {
    let pool: &PgPool = &st.pool;
    let Some(q) = sqlx::query_as::<_, QRow>(
        "SELECT id, service_id, customer_id, car_id, number, name, odometer_km, notes, discount_kind, discount_value, created_by, updated_by, created_at, updated_at FROM quotes WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(quote_id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let service: ServiceInfo = sqlx::query_as("SELECT name, legal_name, cui, reg_no, address, phone, email, terms, language, currency, vat_enabled, vat_rate FROM services WHERE id = $1")
        .bind(q.service_id)
        .fetch_one(pool)
        .await?;
    // Customers and cars may have been soft-deleted after the quote was written; the quote still shows them.
    let customer: CustomerInfo = sqlx::query_as("SELECT id, kind, name, cui, reg_no, address, phone, email FROM customers WHERE id = $1").bind(q.customer_id).fetch_one(pool).await?;
    let car: CarInfo = sqlx::query_as("SELECT id, vin, plate, make, model, year FROM cars WHERE id = $1").bind(q.car_id).fetch_one(pool).await?;
    let rows: Vec<LRow> = sqlx::query_as(
        "SELECT position, kind, description, unit, quantity, unit_price, discount_kind, discount_value FROM quote_lines WHERE quote_id = $1 AND deleted_at IS NULL ORDER BY position",
    )
    .bind(q.id)
    .fetch_all(pool)
    .await?;
    let lines: Vec<LineDoc> = rows
        .into_iter()
        .map(|r| {
            let discount = discount_from_db(r.discount_kind, r.discount_value);
            let total = line_total(r.quantity, r.unit_price, discount.as_ref());
            LineDoc { position: r.position, kind: r.kind, description: r.description, unit: r.unit, quantity: r.quantity, unit_price: r.unit_price, discount, total }
        })
        .collect();
    let discount = discount_from_db(q.discount_kind, q.discount_value);
    let line_totals: Vec<Decimal> = lines.iter().map(|l| l.total).collect();
    let vat = service.vat_enabled.then_some(service.vat_rate);
    let t = totals(&line_totals, discount.as_ref(), vat);
    let stamp_png = load_image(st, "service_stamps", q.service_id).await?;
    let logo_png = load_image(st, "service_logos", q.service_id).await?;
    let iso = |d: DateTime<Utc>| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let doc = QuoteDoc {
        service,
        customer,
        car,
        quote: QuoteInfo {
            id: q.id,
            name: q.name,
            number: q.number,
            date: q.created_at.format("%Y-%m-%d").to_string(),
            odometer_km: q.odometer_km,
            notes: q.notes,
            discount,
            created_by: q.created_by,
            updated_by: q.updated_by,
            created_at: iso(q.created_at),
            updated_at: iso(q.updated_at),
        },
        lines,
        totals: t,
        stamp_png,
        logo_png,
    };
    Ok(Some((doc, q.service_id)))
}

/// Loads and decrypts a frozen share snapshot.
pub async fn load_snapshot(st: &AppState, id: Uuid) -> R<Option<QuoteDoc>> {
    let enc: Option<Vec<u8>> = sqlx::query_scalar("SELECT payload_enc FROM share_snapshots WHERE id = $1 AND deleted_at IS NULL").bind(id).fetch_optional(&st.pool).await?;
    match enc {
        None => Ok(None),
        Some(e) => {
            let json = st.crypto.decrypt(&e)?;
            Ok(Some(serde_json::from_slice(&json).map_err(|e| CliError::new(format!("corrupted snapshot: {e}")))?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_lines_with_decimals_and_discounts() {
        let lines = parse_lines(r#"[
            {"type":"part","description":"Oil filter","unit":"buc","quantity":1,"unit_price":35.5},
            {"type":"labour","description":"Oil change","unit":"h","quantity":"0,5","price":"150","discount":"10%"},
            {"description":"Misc","quantity":1.25,"unit_price":10,"discount":5}
        ]"#)
        .unwrap();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].unit_price, "35.5".parse().unwrap());
        assert_eq!(lines[1].quantity, "0.5".parse().unwrap());
        assert_eq!(lines[1].discount.as_ref().unwrap().kind, DiscountKind::Percent);
        assert_eq!(lines[2].kind, "part");
        assert_eq!(lines[2].unit, "pcs");
        assert_eq!(lines[2].discount.as_ref().unwrap().kind, DiscountKind::Fixed);
    }

    #[test]
    fn rejects_invalid_lines() {
        for bad in [
            "not json",
            "{}",
            "[]",
            r#"[1]"#,
            r#"[{"quantity":1,"unit_price":1}]"#,
            r#"[{"description":"x","unit_price":1}]"#,
            r#"[{"description":"x","quantity":0,"unit_price":1}]"#,
            r#"[{"description":"x","quantity":1}]"#,
            r#"[{"description":"x","quantity":1,"unit_price":-1}]"#,
            r#"[{"description":"x","quantity":1,"unit_price":1,"type":"service"}]"#,
            r#"[{"description":"x","quantity":1,"unit_price":1,"discount":"abc"}]"#,
            r#"[{"description":"x","quantity":"many","unit_price":1}]"#,
        ] {
            assert!(parse_lines(bad).is_err(), "should reject: {bad}");
        }
    }

    #[test]
    fn discount_from_db_needs_both_parts() {
        assert!(discount_from_db(Some("percent".into()), Some("10".parse().unwrap())).is_some());
        assert!(discount_from_db(None, Some("10".parse().unwrap())).is_none());
        assert!(discount_from_db(Some("weird".into()), Some("10".parse().unwrap())).is_none());
    }
}
