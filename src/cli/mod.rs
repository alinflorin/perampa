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
- If the user has no service yet (`services list` is empty, or commands say so), propose creating one first (`services create`) and ask for the name, and also legal name, CUI, J number, address, phone, VAT settings, terms and conditions, the stamp and the logo (see below), asking about every one of them. If the user has several services and none is the default, commands fail and list them: ask the user which one to use, then repeat the command with --service <id|name>.
- GENERAL RULE for every create or update command (services, customers, cars, quotes, catalog items, ...): before running it, ask the user about ALL its fields and options, including the optional ones (for example the stamp and logo of a service, or the notes, discounts and per-line discounts of a quote). Say which ones are optional and let the user skip them, but never skip the question yourself and never fill an optional field with a guess.
- Customers: individuals or companies. Cars belong to one customer; plate and VIN are each unique per customer. A quote needs a customer, one of their cars, the odometer in whole kilometers and at least one line.
- Search with --q (ignores case and diacritics). Every list command supports --q, --sort, --order, --page, --page-size and returns JSON: render tables for the user yourself.
- PDFs: `quotes pdf <id>` returns a temporary download link (15 minutes); `quotes share <id>` returns a customer link (30 days) to a frozen copy. Give links to the user as they are.
- Stamp and logo: `stamp upload-link` / `logo upload-link` return a link the user opens (phone camera or file) to upload the image.
- Deleting is permanent from your point of view (no restore command); confirm with the user before deleting.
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
