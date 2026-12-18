//! Quote document model and PDF rendering with Typst (library, no browser).
//!
//! The template is static; all data (including preformatted labels and numbers) is passed as `data.json`
//! and the stamp/logo as PNG files in a virtual file system.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{anyhow, Result};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use typst::diag::{FileError, FileResult, Warned};
use typst::foundations::{Bytes, Datetime};
use typst_layout::PagedDocument;
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::FontStore;

use crate::money::{Discount, Totals};
use crate::util::b64_decode;

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct ServiceInfo {
    pub name: String,
    pub legal_name: Option<String>,
    pub cui: Option<String>,
    pub reg_no: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub terms: Option<String>,
    pub language: String,
    pub currency: String,
    pub vat_enabled: bool,
    pub vat_rate: Decimal,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct CustomerInfo {
    pub id: uuid::Uuid,
    pub kind: String,
    pub name: String,
    pub cui: Option<String>,
    pub reg_no: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct CarInfo {
    pub id: uuid::Uuid,
    pub vin: String,
    pub plate: String,
    pub make: String,
    pub model: String,
    pub year: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuoteInfo {
    pub id: uuid::Uuid,
    pub name: String,
    pub number: i64,
    /// Issue date: the UTC calendar date of creation (YYYY-MM-DD).
    pub date: String,
    pub odometer_km: i32,
    pub notes: Option<String>,
    pub discount: Option<Discount>,
    pub created_by: String,
    pub updated_by: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LineDoc {
    pub position: i32,
    pub kind: String,
    pub description: String,
    pub unit: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub discount: Option<Discount>,
    /// Net line total (without VAT) after the line discount.
    pub total: Decimal,
}

/// Everything needed to describe or render one quote. Also the content of a customer share snapshot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuoteDoc {
    pub service: ServiceInfo,
    pub customer: CustomerInfo,
    pub car: CarInfo,
    pub quote: QuoteInfo,
    pub lines: Vec<LineDoc>,
    pub totals: Totals,
    /// Base64 PNG.
    pub stamp_png: Option<String>,
    /// Base64 PNG.
    pub logo_png: Option<String>,
}

impl QuoteDoc {
    /// JSON for the agent: no image data.
    pub fn to_agent_json(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            o.remove("stamp_png");
            o.remove("logo_png");
            o.insert("has_stamp".into(), json!(self.stamp_png.is_some()));
            o.insert("has_logo".into(), json!(self.logo_png.is_some()));
            o.insert("note".into(), json!("All prices are WITHOUT VAT. totals.net is without VAT, totals.vat is the VAT, totals.gross is with VAT."));
        }
        v
    }

    /// `<quote name>_<customer name>_<plate>_<date>.pdf`, with characters that are unsafe in file names replaced.
    pub fn file_name(&self) -> String {
        let clean = |s: &str| -> String {
            s.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect::<String>().trim().to_string()
        };
        format!("{}_{}_{}_{}.pdf", clean(&self.quote.name), clean(&self.customer.name), clean(&self.car.plate), self.quote.date)
    }
}

// ---------------------------------------------------------------------------------------------
// Number formatting

fn group_digits(int_part: &str, sep: char) -> String {
    let digits: Vec<char> = int_part.chars().collect();
    let mut out = String::new();
    for (i, c) in digits.iter().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(*c);
    }
    out
}

/// Money with two decimals: `1.234,50` (ro) or `1,234.50` (en).
pub fn fmt_money(d: Decimal, lang: &str) -> String {
    let s = format!("{:.2}", crate::money::round2(d).abs());
    let (int_part, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let (group, dec) = if lang == "en" { (',', '.') } else { ('.', ',') };
    let sign = if d.is_sign_negative() && !d.is_zero() { "-" } else { "" };
    format!("{sign}{}{dec}{frac}", group_digits(int_part, group))
}

/// Quantity without trailing zeros: `1,5` (ro) or `1.5` (en).
pub fn fmt_qty(d: Decimal, lang: &str) -> String {
    let s = d.normalize().to_string();
    if lang == "en" {
        s
    } else {
        s.replace('.', ",")
    }
}

fn fmt_discount(d: &Option<Discount>, lang: &str) -> String {
    match d {
        None => String::new(),
        Some(d) => match d.kind {
            crate::money::DiscountKind::Percent => format!("{}%", fmt_qty(d.value, lang)),
            crate::money::DiscountKind::Fixed => fmt_money(d.value, lang),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Template data

fn labels(lang: &str) -> Value {
    if lang == "en" {
        json!({
            "quote": "Quote", "date": "Date", "odometer": "Odometer", "customer": "Customer", "vehicle": "Vehicle",
            "cols": ["No.", "Description", "Qty", "Unit price", "Discount", "Total"],
            "subtotal": "Subtotal", "discount": "Discount", "net": "Total without VAT", "vat": "VAT", "gross": "Total to pay",
            "total": "Total", "notes": "Notes", "plate": "Plate", "vin": "VIN", "year": "Year", "cui": "Tax ID", "reg": "Reg. no.",
            "phone": "Phone", "email": "Email", "tax_note": "Unit prices are shown without VAT."
        })
    } else {
        json!({
            "quote": "Deviz", "date": "Data", "odometer": "Kilometraj", "customer": "Client", "vehicle": "Autovehicul",
            "cols": ["Nr.", "Denumire", "Cant.", "Preț unitar", "Reducere", "Total"],
            "subtotal": "Subtotal", "discount": "Reducere", "net": "Total fără TVA", "vat": "TVA", "gross": "Total de plată",
            "total": "Total", "notes": "Observații", "plate": "Nr. înmatriculare", "vin": "Serie șasiu (VIN)", "year": "An fabricație",
            "cui": "CUI", "reg": "Nr. reg. com.", "phone": "Tel.", "email": "E-mail", "tax_note": "Prețurile unitare sunt afișate fără TVA."
        })
    }
}

fn opt_line(label: &str, v: &Option<String>) -> Option<String> {
    v.as_ref().filter(|s| !s.trim().is_empty()).map(|s| if label.is_empty() { s.clone() } else { format!("{label}: {s}") })
}

pub fn template_data(doc: &QuoteDoc) -> Value {
    let lang = if doc.service.language == "en" { "en" } else { "ro" };
    let l = labels(lang);
    let lab = |k: &str| l[k].as_str().unwrap_or("").to_string();
    let cur = &doc.service.currency;
    let money = |d: Decimal| format!("{} {}", fmt_money(d, lang), cur);

    let service_lines: Vec<String> = [
        opt_line("", &doc.service.legal_name),
        opt_line(&lab("cui"), &doc.service.cui),
        opt_line(&lab("reg"), &doc.service.reg_no),
        opt_line("", &doc.service.address),
        opt_line(&lab("phone"), &doc.service.phone),
        opt_line(&lab("email"), &doc.service.email),
    ]
    .into_iter()
    .flatten()
    .collect();
    let customer_lines: Vec<String> = [
        opt_line(&lab("cui"), &doc.customer.cui),
        opt_line(&lab("reg"), &doc.customer.reg_no),
        opt_line("", &doc.customer.address),
        opt_line(&lab("phone"), &doc.customer.phone),
        opt_line(&lab("email"), &doc.customer.email),
    ]
    .into_iter()
    .flatten()
    .collect();
    let car_lines = vec![
        format!("{} {} ({})", doc.car.make, doc.car.model, doc.car.year),
        format!("{}: {}", lab("plate"), doc.car.plate),
        format!("{}: {}", lab("vin"), doc.car.vin),
        format!("{}: {} km", lab("odometer"), doc.quote.odometer_km),
    ];

    let lines: Vec<Value> = doc
        .lines
        .iter()
        .map(|x| {
            json!({
                "n": x.position,
                "description": x.description,
                "qty": format!("{} {}", fmt_qty(x.quantity, lang), x.unit),
                "unit_price": fmt_money(x.unit_price, lang),
                "discount": fmt_discount(&x.discount, lang),
                "total": fmt_money(x.total, lang),
            })
        })
        .collect();

    let t = &doc.totals;
    let mut rows: Vec<Value> = Vec::new();
    let has_discount = t.discount > Decimal::ZERO;
    if has_discount {
        rows.push(json!({"label": lab("subtotal"), "value": money(t.subtotal), "strong": false}));
        let label = match &doc.quote.discount {
            Some(d) if d.kind == crate::money::DiscountKind::Percent => format!("{} ({}%)", lab("discount"), fmt_qty(d.value, lang)),
            _ => lab("discount"),
        };
        rows.push(json!({"label": label, "value": format!("-{}", money(t.discount)), "strong": false}));
    }
    if doc.service.vat_enabled {
        rows.push(json!({"label": lab("net"), "value": money(t.net), "strong": false}));
        let rate = t.vat_rate.map(|r| fmt_qty(r, lang)).unwrap_or_default();
        rows.push(json!({"label": format!("{} {}%", lab("vat"), rate), "value": money(t.vat), "strong": false}));
        rows.push(json!({"label": lab("gross"), "value": money(t.gross), "strong": true}));
    } else {
        rows.push(json!({"label": lab("total"), "value": money(t.net), "strong": true}));
    }

    json!({
        "lang": lang,
        "labels": l,
        "service": {"name": doc.service.name},
        "service_lines": service_lines,
        "customer": {"name": doc.customer.name},
        "customer_lines": customer_lines,
        "car_lines": car_lines,
        "quote": {"name": doc.quote.name, "date": doc.quote.date},
        "notes": doc.quote.notes.clone().unwrap_or_default(),
        "terms": doc.service.terms.clone().unwrap_or_default(),
        "lines": lines,
        "totals_rows": rows,
        "has_stamp": doc.stamp_png.is_some(),
        "has_logo": doc.logo_png.is_some(),
    })
}

const TEMPLATE: &str = r##"
#let d = json("data.json")
#let l = d.labels
#set document(title: d.quote.name)
#set text(font: "Libertinus Serif", size: 10pt, lang: d.lang)
#set par(leading: 0.55em)
#set page(
  paper: "a4",
  margin: (x: 16mm, top: 14mm, bottom: 54mm),
  footer-descent: 4mm,
  footer: [
    #line(length: 100%, stroke: 0.4pt + luma(170))
    #v(1mm)
    #grid(
      columns: (1fr, auto),
      column-gutter: 8mm,
      align: (left + top, right + top),
      if d.terms != "" { text(size: 7.5pt, fill: luma(80), d.terms) } else { [] },
      if d.has_stamp { image("stamp.png", width: 40mm) } else { [] },
    )
  ],
)

#grid(
  columns: (auto, 1fr, auto),
  column-gutter: 6mm,
  align: (left + top, left + top, right + top),
  if d.has_logo { image("logo.png", width: 24mm) } else { [] },
  [
    #text(size: 13pt, weight: "bold", d.service.name)     #text(size: 8.5pt, fill: luma(70), d.service_lines.join(linebreak()))
  ],
  [
    #text(size: 18pt, weight: "bold", d.quote.name)     #text(fill: luma(70))[#l.date: #d.quote.date]
  ],
)

#v(6mm)
#grid(
  columns: (1fr, 1fr),
  column-gutter: 6mm,
  block(width: 100%, inset: 3mm, stroke: 0.5pt + luma(190), radius: 1.5mm)[
    #text(size: 8pt, weight: "bold", fill: luma(90), upper(l.customer))     #text(weight: "bold", d.customer.name)     #d.customer_lines.join(linebreak())
  ],
  block(width: 100%, inset: 3mm, stroke: 0.5pt + luma(190), radius: 1.5mm)[
    #text(size: 8pt, weight: "bold", fill: luma(90), upper(l.vehicle))     #d.car_lines.join(linebreak())
  ],
)

#v(6mm)
#table(
  columns: (auto, 1fr, auto, auto, auto, auto),
  align: (center, left, right, right, right, right),
  stroke: none,
  inset: (x: 3pt, y: 4.5pt),
  table.hline(stroke: 0.8pt),
  table.header(..l.cols.map(c => strong(c))),
  table.hline(stroke: 0.5pt),
  ..d.lines.map(x => (str(x.n), x.description, x.qty, x.unit_price, x.discount, x.total)).flatten(),
  table.hline(stroke: 0.5pt),
)
#text(size: 8pt, fill: luma(100), l.tax_note)

#v(4mm)
#align(right, block(width: 85mm, grid(
  columns: (1fr, auto),
  row-gutter: 2.5mm,
  align: (left, right),
  ..d.totals_rows.map(r => (
    if r.strong { strong(r.label) } else { r.label },
    if r.strong { strong(r.value) } else { r.value },
  )).flatten(),
)))

#if d.notes != "" [
  #v(6mm)
  #text(weight: "bold", l.notes)   #d.notes
]
"##;

// ---------------------------------------------------------------------------------------------
// Typst world

struct Shared {
    library: LazyHash<Library>,
    fonts: FontStore,
}

/// Loads fonts once; renders quotes to PDF.
pub struct PdfRenderer {
    shared: Arc<Shared>,
}

struct QuoteWorld {
    shared: Arc<Shared>,
    main_id: FileId,
    main: Source,
    files: HashMap<FileId, Bytes>,
}

fn file_id(name: &str) -> FileId {
    RootedPath::new(VirtualRoot::Project, VirtualPath::new(name).expect("static path")).intern()
}

impl World for QuoteWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.shared.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        self.shared.fonts.book()
    }
    fn main(&self) -> FileId {
        self.main_id
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main_id {
            Ok(self.main.clone())
        } else {
            Err(FileError::NotFound(std::path::PathBuf::new()))
        }
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.get(&id).cloned().ok_or_else(|| FileError::NotFound(std::path::PathBuf::new()))
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.shared.fonts.font(index)
    }
    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

impl PdfRenderer {
    pub fn new() -> Self {
        let mut fonts = FontStore::new();
        fonts.extend(typst_kit::fonts::embedded());
        let library = LazyHash::new(Library::builder().build());
        Self { shared: Arc::new(Shared { library, fonts }) }
    }

    pub fn render(&self, doc: &QuoteDoc) -> Result<Vec<u8>> {
        let data = serde_json::to_vec(&template_data(doc))?;
        let mut files: HashMap<FileId, Bytes> = HashMap::new();
        files.insert(file_id("data.json"), Bytes::new(data));
        if let Some(s) = &doc.stamp_png {
            files.insert(file_id("stamp.png"), Bytes::new(b64_decode(s)?));
        }
        if let Some(s) = &doc.logo_png {
            files.insert(file_id("logo.png"), Bytes::new(b64_decode(s)?));
        }
        let main_id = file_id("main.typ");
        let world = QuoteWorld { shared: self.shared.clone(), main_id, main: Source::new(main_id, TEMPLATE.to_string()), files };
        let Warned { output, .. } = typst::compile::<PagedDocument>(&world);
        let paged = output.map_err(|e| anyhow!("PDF template error: {:?}", e.iter().map(|d| d.message.to_string()).collect::<Vec<_>>()))?;
        typst_pdf::pdf(&paged, &typst_pdf::PdfOptions::default()).map_err(|e| anyhow!("PDF export error: {:?}", e.iter().map(|d| d.message.to_string()).collect::<Vec<_>>()))
    }
}

impl Default for PdfRenderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::money::{line_total, totals};

    pub fn sample_doc(lang: &str) -> QuoteDoc {
        let q: Decimal = "1.5".parse().unwrap();
        let p: Decimal = "33.33".parse().unwrap();
        let total = line_total(q, p, None);
        QuoteDoc {
            service: ServiceInfo {
                name: "Auto Șerban".into(),
                legal_name: Some("Șerban Auto S.R.L.".into()),
                cui: Some("RO12345678".into()),
                reg_no: Some("J40/1234/2020".into()),
                address: Some("Str. Țesătorilor 5, București".into()),
                phone: Some("0722 000 000".into()),
                email: None,
                terms: Some("Garanția lucrărilor este de 30 de zile.".into()),
                language: lang.into(),
                currency: "RON".into(),
                vat_enabled: true,
                vat_rate: "21".parse().unwrap(),
            },
            customer: CustomerInfo { id: uuid::Uuid::nil(), kind: "individual".into(), name: "Ștefan Popescu".into(), cui: None, reg_no: None, address: None, phone: Some("0733 111 111".into()), email: None },
            car: CarInfo { id: uuid::Uuid::nil(), vin: "WVWZZZ1JZXW000001".into(), plate: "B 123 ABC".into(), make: "Volkswagen".into(), model: "Golf".into(), year: 2012 },
            quote: QuoteInfo {
                id: uuid::Uuid::nil(),
                name: "DEV 001".into(),
                number: 1,
                date: "2026-12-18".into(),
                odometer_km: 123_456,
                notes: Some("Se recomandă schimbul plăcuțelor de frână în curând.".into()),
                discount: None,
                created_by: "a@b.ro".into(),
                updated_by: "a@b.ro".into(),
                created_at: "2026-12-18T10:00:00Z".into(),
                updated_at: "2026-12-18T10:00:00Z".into(),
            },
            lines: vec![LineDoc { position: 1, kind: "part".into(), description: "Ulei motor 5W-30".into(), unit: "l".into(), quantity: q, unit_price: p, discount: None, total }],
            totals: totals(&[total], None, Some("21".parse().unwrap())),
            stamp_png: None,
            logo_png: None,
        }
    }

    #[test]
    fn formats_money_and_quantities() {
        let d: Decimal = "1234567.5".parse().unwrap();
        assert_eq!(fmt_money(d, "ro"), "1.234.567,50");
        assert_eq!(fmt_money(d, "en"), "1,234,567.50");
        assert_eq!(fmt_money("-5".parse().unwrap(), "ro"), "-5,00");
        assert_eq!(fmt_qty("1.500".parse().unwrap(), "ro"), "1,5");
        assert_eq!(fmt_qty("2.0".parse().unwrap(), "en"), "2");
    }

    #[test]
    fn file_name_follows_the_convention() {
        assert_eq!(sample_doc("ro").file_name(), "DEV 001_Ștefan Popescu_B 123 ABC_2026-12-18.pdf");
    }

    #[test]
    fn file_name_replaces_unsafe_characters() {
        let mut d = sample_doc("ro");
        d.customer.name = "A/B:C".into();
        assert!(d.file_name().contains("A-B-C"));
    }

    #[test]
    fn template_data_labels_follow_language_and_show_vat_rows() {
        let ro = template_data(&sample_doc("ro"));
        assert_eq!(ro["labels"]["quote"], "Deviz");
        assert_eq!(ro["totals_rows"].as_array().unwrap().len(), 3);
        let en = template_data(&sample_doc("en"));
        assert_eq!(en["labels"]["quote"], "Quote");
        let mut novat = sample_doc("ro");
        novat.service.vat_enabled = false;
        assert_eq!(template_data(&novat)["totals_rows"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn agent_json_has_no_image_bytes_and_states_prices_are_net() {
        let mut d = sample_doc("ro");
        d.stamp_png = Some("AAAA".into());
        let v = d.to_agent_json();
        assert!(v.get("stamp_png").is_none());
        assert_eq!(v["has_stamp"], true);
        assert!(v["note"].as_str().unwrap().contains("WITHOUT VAT"));
    }

    #[test]
    fn renders_a_real_pdf_in_both_languages() {
        let r = PdfRenderer::new();
        for lang in ["ro", "en"] {
            let bytes = r.render(&sample_doc(lang)).unwrap();
            assert!(bytes.starts_with(b"%PDF"), "not a PDF for {lang}");
            assert!(bytes.len() > 1000);
        }
    }

    #[test]
    fn renders_with_stamp_logo_and_discount() {
        let png = crate::images::process(&{
            let mut out = Vec::new();
            image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(60, 60, image::Rgba([10, 10, 200, 255])))
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .unwrap();
            out
        })
        .unwrap();
        let mut d = sample_doc("ro");
        d.stamp_png = Some(crate::util::b64(&png));
        d.logo_png = Some(crate::util::b64(&png));
        d.quote.discount = Some(Discount::parse("10%").unwrap());
        d.totals = totals(&[d.lines[0].total], d.quote.discount.as_ref(), Some("21".parse().unwrap()));
        let bytes = PdfRenderer::new().render(&d).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
    }
}
