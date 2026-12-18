//! Exact money arithmetic. Prices are stored and computed WITHOUT VAT; VAT and gross are derived on the total.

use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiscountKind {
    Percent,
    Fixed,
}

impl DiscountKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DiscountKind::Percent => "percent",
            DiscountKind::Fixed => "fixed",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "percent" => Some(Self::Percent),
            "fixed" => Some(Self::Fixed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Discount {
    pub kind: DiscountKind,
    pub value: Decimal,
}

impl Discount {
    /// Parses `10%` (percent) or `5.50` (fixed amount). Returns an error message suitable for the agent.
    pub fn parse(s: &str) -> Result<Discount, String> {
        let s = s.trim();
        let (kind, num) = match s.strip_suffix('%') {
            Some(n) => (DiscountKind::Percent, n.trim()),
            None => (DiscountKind::Fixed, s),
        };
        let value: Decimal = num.replace(',', ".").parse().map_err(|_| format!("invalid discount '{s}': use '10%' or a fixed amount like '5.50'"))?;
        if value < Decimal::ZERO {
            return Err("a discount cannot be negative".into());
        }
        if kind == DiscountKind::Percent && value > Decimal::from(100) {
            return Err("a percent discount cannot exceed 100%".into());
        }
        Ok(Discount { kind, value })
    }

    /// The amount taken off `base`, never more than `base`.
    pub fn amount(&self, base: Decimal) -> Decimal {
        let raw = match self.kind {
            DiscountKind::Percent => base * self.value / Decimal::from(100),
            DiscountKind::Fixed => self.value,
        };
        round2(raw.min(base).max(Decimal::ZERO))
    }
}

pub fn round2(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Net total of one line (without VAT) after its own discount.
pub fn line_total(quantity: Decimal, unit_price: Decimal, discount: Option<&Discount>) -> Decimal {
    let base = round2(quantity * unit_price);
    match discount {
        Some(d) => base - d.amount(base),
        None => base,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Totals {
    /// Sum of the line totals (without VAT).
    pub subtotal: Decimal,
    /// Discount applied on the whole quote.
    pub discount: Decimal,
    /// Total without VAT.
    pub net: Decimal,
    pub vat_rate: Option<Decimal>,
    pub vat: Decimal,
    /// Total with VAT.
    pub gross: Decimal,
}

pub fn totals(line_totals: &[Decimal], discount: Option<&Discount>, vat_rate: Option<Decimal>) -> Totals {
    let subtotal: Decimal = line_totals.iter().copied().sum();
    let discount_amount = discount.map(|d| d.amount(subtotal)).unwrap_or(Decimal::ZERO);
    let net = subtotal - discount_amount;
    let vat = match vat_rate {
        Some(r) => round2(net * r / Decimal::from(100)),
        None => Decimal::ZERO,
    };
    Totals { subtotal, discount: discount_amount, net, vat_rate, vat, gross: net + vat }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    #[test]
    fn parses_discounts() {
        assert_eq!(Discount::parse("10%").unwrap(), Discount { kind: DiscountKind::Percent, value: d("10") });
        assert_eq!(Discount::parse("5,50").unwrap(), Discount { kind: DiscountKind::Fixed, value: d("5.50") });
        assert!(Discount::parse("abc").is_err());
        assert!(Discount::parse("-1").is_err());
        assert!(Discount::parse("101%").is_err());
    }

    #[test]
    fn discount_is_clamped_to_base() {
        let fixed = Discount { kind: DiscountKind::Fixed, value: d("500") };
        assert_eq!(fixed.amount(d("100")), d("100"));
        let pct = Discount { kind: DiscountKind::Percent, value: d("12.5") };
        assert_eq!(pct.amount(d("80")), d("10.00"));
    }

    #[test]
    fn line_total_uses_exact_decimals() {
        // 1.5 l * 33.33 = 49.995 -> 50.00 (midpoint away from zero)
        assert_eq!(line_total(d("1.5"), d("33.33"), None), d("50.00"));
        let disc = Discount::parse("10%").unwrap();
        assert_eq!(line_total(d("2"), d("100"), Some(&disc)), d("180.00"));
        let fixed = Discount::parse("15").unwrap();
        assert_eq!(line_total(d("1"), d("100"), Some(&fixed)), d("85.00"));
    }

    #[test]
    fn totals_with_vat_and_quote_discount() {
        let lines = [d("180.00"), d("85.00")]; // 265.00
        let disc = Discount::parse("10%").unwrap(); // 26.50
        let t = totals(&lines, Some(&disc), Some(d("21")));
        assert_eq!(t.subtotal, d("265.00"));
        assert_eq!(t.discount, d("26.50"));
        assert_eq!(t.net, d("238.50"));
        assert_eq!(t.vat, d("50.09")); // 238.50 * 0.21 = 50.085
        assert_eq!(t.gross, d("288.59"));
    }

    #[test]
    fn totals_without_vat() {
        let t = totals(&[d("100.00")], None, None);
        assert_eq!(t.vat, Decimal::ZERO);
        assert_eq!(t.gross, d("100.00"));
        assert_eq!(t.discount, Decimal::ZERO);
    }
}
