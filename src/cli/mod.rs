//! The fake CLI behind the `execute` tool.

pub mod catalog;
pub mod error;
pub mod handlers;
pub mod parse;
pub mod query;
pub mod quotes;

use crate::app::AppState;

pub struct Ctx<'a> {
    pub st: &'a AppState,
    pub email: String,
}

const NOTES: &str = "perampa: manage a car repair shop (customers, cars, repair quotes called 'devize') through one tool, `execute`, which takes a command of a small fake CLI.

HOW TO WORK
- Call `execute` with one command per call, for example: services list
- Use the commands below. Answer the user in the user's language; everything this server returns is English.
- All prices are stored and returned WITHOUT VAT. Quote results show totals.net (without VAT), totals.vat and totals.gross (with VAT) separately; always label them clearly to the user. VAT is 21% by default and can be switched off per service.
- If the user has no service yet (`services list` is empty, or commands say so), propose creating one first (`services create`). Ask once, in a single message, for the name (required) and say the legal data (legal name, CUI, J number, address, phone, email, terms and conditions, VAT settings) can be given now or later; accept whatever subset the user gives. If the user has several services and none is the default, commands fail and list them: ask the user which one to use, then repeat the command with --service <id|name>.
- GENERAL RULE for every create or update command: ACT FIRST, DO NOT INTERROGATE. Run the command with what the user already told you. Never ask the user to confirm that optional fields stay empty, never ask about optional fields up front, and never invent values for fields the user did not give. If a required field is missing the command fails with a clear error: only then ask the user for exactly what is missing and retry. Create results include `not_set` (the optional fields left empty): you may mention them once, in one short sentence, after the work is done (for example that notes or a discount can still be added), never as a question that blocks the work. Confirmation before acting is for deletions only.
- Customers: individuals or companies. Cars belong to one customer; plate and VIN are each unique per customer. A quote needs a customer, one of their cars, the odometer in whole kilometers and at least one line.
- Search with --q (ignores case and diacritics). Every list command supports --q, --sort, --order, --page, --page-size and returns JSON: render tables for the user yourself.
- PDFs: `quotes pdf <id>` returns a temporary download link (15 minutes); `quotes share <id>` returns a customer link to a frozen copy. Links are short codes: give them to the user exactly as returned, character for character, and never rewrite or shorten them. `quotes share` is valid 30 days by default; if the user asks for another validity pass --days and/or --hours (for example --days 7, or --hours 48).
- Stamp and logo: `stamp upload-link` / `logo upload-link` return a link the user opens (phone camera or file) to upload the image. They only work for an existing service: first run `services create` with what the user gave, and only then, as a second step, get the upload links (`stamp upload-link`, `logo upload-link`, with `--service <id>` if needed) for the stamp and logo the user wants. Never promise the user a single-step setup including images.
- After an upload link: tell the user to open it (phone camera or a file from the computer), upload the photo and then tell you when done; confirm with `services get` (has_stamp, has_logo). A new upload replaces the old image; a link works for 15 minutes. Photograph the stamp on white paper: the near-white background becomes transparent and the image is shrunk very small. The stamp is printed in the PDF footer, the logo top-left in the PDF header. `stamp delete` / `logo delete` remove them.
- Roles: the creator of a service is its owner. Members (added by email with `members add`, no invitation mail, they get access when they sign in with that email) can do everything except deleting the service and managing members, which only the owner can. Tell the user plainly when a command is refused because of the role.
- Services: a user can own or belong to many services and can have any number of them; the first created is the default (`services set-default` changes it). Settings: legal name, CUI, J number, address, phone, email, terms and conditions (printed in the PDF footer), VAT on/off and rate (default 21%), currency (default RON), document language ro or en (it only drives the PDF labels, you still answer in the user's language), quote number prefix (default DEV) and first number (`--start`, only when creating; default 1, so the first quote is DEV 001).
- Customers are individuals or companies. CUI is unique per service. The CNP is optional, stored encrypted, never validated and cannot be searched. A customer can have many cars; a car needs VIN, plate, make, model and year, and the plate and the VIN are each unique per customer. Create the customer and the car before the quote.
- Quotes: no statuses, editable any time (`quotes update`; --lines replaces ALL lines, so resend every line you keep). Numbered automatically per service (DEV 001, DEV 002, ...); numbers are never reused, even after a delete. The odometer is required, in whole kilometers, and is stored only on the quote. Lines are parts or labour with unit, quantity (decimals allowed, for example 1.5 litres), unit price and an optional per-line discount; there is also an optional discount on the total (percent or fixed amount) and optional notes (observatii: findings, recommendations) printed on the PDF. There is no command to duplicate a quote and no invoices (use another tool for invoices).
- Catalog: optional and per service; it remembers parts and labour already used (name, unit, default price). Quote lines copy values from it and never reference it, so catalog changes do not alter old quotes. Free-text lines always work. Search only finds items used or added before.
- PDF links: `quotes pdf` is for the owner (15 minutes). `quotes share` is for the customer (30 days by default, configurable) and points to a frozen copy: later edits do not change it and it keeps working until it expires even if the quote or the service is deleted. Links cannot be revoked. The PDF date and the file name use the UTC date; the file name is quote, customer, plate, date.
- Lists: every list command supports --q, --sort, --order, --page, --page-size. `quotes list` shows no amounts (use `quotes get`). Run `help` (the command list) or `help <command>` yourself, without asking the user, whenever you are unsure about a command, its options or the line format: do it before guessing. If a command fails, read the error: it says what is missing or wrong, then fix it and retry.
- Deleting is soft and there is no restore command, so from your point of view it is permanent: always confirm with the user before deleting anything. `services delete` also needs --confirm and is owner only.
- Dates and times are UTC (ISO 8601); convert them for the user.
";

/// Hand-written notes followed by the full fake-CLI help text.
pub fn instructions() -> String {
    format!("{NOTES}\n{}", catalog::full_help())
}

/// Runs one command line and returns the text for the agent (JSON on success, a message on failure).
pub async fn execute(ctx: &Ctx<'_>, line: &str) -> Result<String, String> {
    let trimmed = line.trim();
    let tokens = parse::tokenize(trimmed)?;
    if tokens.first().map(String::as_str) == Some("help") {
        return catalog::help_for(&tokens[1..]);
    }
    let parsed = parse::parse(trimmed)?;
    match handlers::dispatch(ctx, &parsed).await {
        Ok(v) => Ok(v.to_string()),
        Err(e) => Err(e.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instructions_contain_notes_and_full_help() {
        let i = instructions();
        assert!(i.contains("WITHOUT VAT"));
        assert!(i.contains("no service yet"));
        assert!(i.contains("quotes create"));
        assert!(i.contains("QUOTE LINES"));
    }
}
