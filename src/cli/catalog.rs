//! The command catalog: the single source of truth for the fake CLI. It drives parsing, the `help` command and
//! the command reference returned by `read_instructions`.

#[derive(Debug)]
pub struct Opt {
    pub name: &'static str,
    pub help: &'static str,
    /// Boolean flag without a value.
    pub flag: bool,
}

const fn o(name: &'static str, help: &'static str) -> Opt {
    Opt { name, help, flag: false }
}
const fn flag(name: &'static str, help: &'static str) -> Opt {
    Opt { name, help, flag: true }
}

#[derive(Debug)]
pub struct Cmd {
    pub path: &'static [&'static str],
    pub summary: &'static str,
    /// Positional argument names.
    pub args: &'static [&'static str],
    pub opts: &'static [Opt],
    /// Accepts `--service <id|name>` (resolved automatically when omitted).
    pub scoped: bool,
    /// List command: accepts the common list options.
    pub list: bool,
    /// Fields accepted by `--sort` on list commands.
    pub sorts: &'static [&'static str],
}

const LIST_OPTS: &[Opt] = &[
    o("q", "search text; ignores case and diacritics"),
    o("sort", "field to sort by"),
    o("order", "asc or desc"),
    o("page", "page number, starting at 1 (default 1)"),
    o("page-size", "items per page (default 20, max 100)"),
];

const SERVICE_OPT: Opt = o("service", "service id or name (optional, see SYNTAX)");

const SERVICE_FIELDS: &[Opt] = &[
    o("name", "display name of the service"),
    o("legal-name", "legal company name, for example 'Ionescu Auto S.R.L.'"),
    o("cui", "tax id (CUI), for example RO12345678"),
    o("reg-no", "trade register number, for example J40/1234/2020"),
    o("address", "address"),
    o("phone", "phone"),
    o("email", "contact email"),
    o("terms", "terms and conditions printed in the PDF footer"),
    o("vat", "on or off (default on)"),
    o("vat-rate", "VAT percent (default 21)"),
    o("currency", "currency code (default RON)"),
    o("language", "document language: ro (default) or en"),
    o("prefix", "quote number prefix (default DEV)"),
];

pub static COMMANDS: &[Cmd] = &[
    Cmd { path: &["services", "list"], summary: "List the services you own or belong to (role, default).", args: &[], opts: &[], scoped: false, list: true, sorts: &["name", "created_at"] },
    Cmd { path: &["services", "get"], summary: "Show one service with its settings.", args: &[], opts: &[], scoped: true, list: false, sorts: &[] },
    Cmd {
        path: &["services", "create"],
        summary: "Create a service; you become its owner. The first service you create is your default.",
        args: &[],
        opts: &[
            o("name", "(required) display name"),
            o("legal-name", "legal company name"),
            o("cui", "tax id (CUI)"),
            o("reg-no", "trade register number (J number)"),
            o("address", "address"),
            o("phone", "phone"),
            o("email", "contact email"),
            o("terms", "terms and conditions printed in the PDF footer"),
            o("vat", "on or off (default on)"),
            o("vat-rate", "VAT percent (default 21)"),
            o("currency", "currency code (default RON)"),
            o("language", "document language: ro (default) or en"),
            o("prefix", "quote number prefix (default DEV)"),
            o("start", "first quote number (default 1, so the first quote is 'DEV 001')"),
        ],
        scoped: false,
        list: false,
        sorts: &[],
    },
    Cmd { path: &["services", "update"], summary: "Change service settings. Pass an empty value (\"\") to clear an optional field.", args: &[], opts: SERVICE_FIELDS, scoped: true, list: false, sorts: &[] },
    Cmd { path: &["services", "delete"], summary: "Delete a service (owner only; soft delete, cannot be undone by commands).", args: &[], opts: &[flag("confirm", "(required) confirm the deletion")], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["services", "set-default"], summary: "Make a service your default one.", args: &[], opts: &[], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["members", "list"], summary: "List the members of a service (owner only).", args: &[], opts: &[], scoped: true, list: true, sorts: &["email", "created_at"] },
    Cmd { path: &["members", "add"], summary: "Add a member by email (owner only). No invitation mail; the person simply gains access when they sign in with that email.", args: &[], opts: &[o("email", "(required) member email")], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["members", "remove"], summary: "Remove a member by email (owner only).", args: &[], opts: &[o("email", "(required) member email")], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["customers", "list"], summary: "List customers.", args: &[], opts: &[o("kind", "individual or company"), o("cui", "exact CUI")], scoped: true, list: true, sorts: &["name", "created_at", "updated_at"] },
    Cmd { path: &["customers", "get"], summary: "Show a customer with their cars (the CNP is shown decrypted when present).", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd {
        path: &["customers", "create"],
        summary: "Create a customer: an individual (default) or a company.",
        args: &[],
        opts: &[
            o("kind", "individual (default) or company"),
            o("name", "(required) person name or company name"),
            o("cnp", "personal numeric code of an individual (optional, stored encrypted, not validated)"),
            o("cui", "tax id of a company (unique per service)"),
            o("reg-no", "trade register number of a company"),
            o("address", "address"),
            o("phone", "phone"),
            o("email", "email"),
        ],
        scoped: true,
        list: false,
        sorts: &[],
    },
    Cmd {
        path: &["customers", "update"],
        summary: "Change a customer. Pass an empty value (\"\") to clear an optional field.",
        args: &["id"],
        opts: &[o("name", "name"), o("cnp", "CNP"), o("cui", "CUI"), o("reg-no", "trade register number"), o("address", "address"), o("phone", "phone"), o("email", "email")],
        scoped: false,
        list: false,
        sorts: &[],
    },
    Cmd { path: &["customers", "delete"], summary: "Delete a customer (soft delete).", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["cars", "list"], summary: "List cars, optionally of one customer.", args: &[], opts: &[o("customer", "customer id")], scoped: true, list: true, sorts: &["plate", "make", "created_at"] },
    Cmd { path: &["cars", "get"], summary: "Show a car.", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd {
        path: &["cars", "create"],
        summary: "Add a car to a customer. The plate and the VIN are each unique per customer.",
        args: &[],
        opts: &[o("customer", "(required) customer id"), o("vin", "(required) VIN"), o("plate", "(required) registration plate"), o("make", "(required) make"), o("model", "(required) model"), o("year", "(required) year of manufacture")],
        scoped: false,
        list: false,
        sorts: &[],
    },
    Cmd { path: &["cars", "update"], summary: "Change a car.", args: &["id"], opts: &[o("vin", "VIN"), o("plate", "plate"), o("make", "make"), o("model", "model"), o("year", "year")], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["cars", "delete"], summary: "Delete a car (soft delete).", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["quotes", "list"], summary: "List quotes (newest first by default). Amounts are not listed; use 'quotes get'.", args: &[], opts: &[o("customer", "customer id"), o("car", "car id")], scoped: true, list: true, sorts: &["number", "created_at", "updated_at", "customer"] },
    Cmd { path: &["quotes", "get"], summary: "Show a quote with lines and totals. ALL PRICES ARE WITHOUT VAT; totals.net is without VAT, totals.vat the VAT, totals.gross with VAT.", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd {
        path: &["quotes", "create"],
        summary: "Create a quote; it is numbered automatically. Line items are remembered in the catalog.",
        args: &[],
        opts: &[
            o("customer", "(required) customer id"),
            o("car", "(required) car id (must belong to the customer)"),
            o("odometer", "(required) odometer in whole kilometers"),
            o("lines", "(required) JSON array of lines, see below"),
            o("discount", "discount on the total: '10%' or a fixed amount like '50'"),
            o("notes", "free text findings or recommendations, printed on the PDF"),
        ],
        scoped: true,
        list: false,
        sorts: &[],
    },
    Cmd {
        path: &["quotes", "update"],
        summary: "Change a quote. --lines replaces all lines. --discount none removes the total discount.",
        args: &["id"],
        opts: &[o("odometer", "odometer in whole kilometers"), o("lines", "JSON array of lines (replaces all lines)"), o("discount", "'10%', a fixed amount, or none"), o("notes", "notes (empty clears)")],
        scoped: false,
        list: false,
        sorts: &[],
    },
    Cmd { path: &["quotes", "delete"], summary: "Delete a quote (soft delete). Its number is never reused.", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["quotes", "pdf"], summary: "Get a download link for the quote PDF (valid 15 minutes). Give the link to the user.", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["quotes", "share"], summary: "Create a customer share link to a frozen copy of the quote; later edits do not change it. Valid 30 days unless the user asks for another duration (--days and/or --hours, from 1 hour to 365 days).", args: &["id"], opts: &[o("days", "validity in days (default 30 when neither --days nor --hours is given)"), o("hours", "validity in hours; adds up with --days")], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["catalog", "list"], summary: "List catalog items, that is parts and labour used before.", args: &[], opts: &[o("kind", "part or labour")], scoped: true, list: true, sorts: &["name", "default_price", "updated_at"] },
    Cmd { path: &["catalog", "add"], summary: "Add or update a catalog item by name.", args: &[], opts: &[o("name", "(required) item name"), o("kind", "part (default) or labour"), o("unit", "(required) unit of measure"), o("price", "(required) default unit price WITHOUT VAT")], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["catalog", "update"], summary: "Change a catalog item.", args: &["id"], opts: &[o("name", "name"), o("kind", "part or labour"), o("unit", "unit"), o("price", "default unit price WITHOUT VAT")], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["catalog", "delete"], summary: "Delete a catalog item (soft delete). Existing quotes are not affected.", args: &["id"], opts: &[], scoped: false, list: false, sorts: &[] },
    Cmd { path: &["stamp", "upload-link"], summary: "Get a link (valid 15 minutes) where the user uploads a photo or file of the company stamp from a phone or computer.", args: &[], opts: &[], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["stamp", "delete"], summary: "Remove the stamp.", args: &[], opts: &[], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["logo", "upload-link"], summary: "Get a link (valid 15 minutes) where the user uploads the logo (shown top-left on the quote PDF).", args: &[], opts: &[], scoped: true, list: false, sorts: &[] },
    Cmd { path: &["logo", "delete"], summary: "Remove the logo.", args: &[], opts: &[], scoped: true, list: false, sorts: &[] },
];

impl Cmd {
    pub fn name(&self) -> String {
        self.path.join(" ")
    }

    pub fn usage(&self) -> String {
        let mut s = self.name();
        for a in self.args {
            s.push_str(&format!(" <{a}>"));
        }
        s
    }

    pub fn accepted_opt(&self, name: &str) -> Option<&Opt> {
        if let Some(x) = self.opts.iter().find(|x| x.name == name) {
            return Some(x);
        }
        if self.scoped && name == SERVICE_OPT.name {
            return Some(&SERVICE_OPT);
        }
        if self.list {
            return LIST_OPTS.iter().find(|x| x.name == name);
        }
        None
    }

    fn help(&self) -> String {
        let mut s = format!("{}\n    {}\n", self.usage(), self.summary);
        let mut line = |o: &Opt| {
            let arg = if o.flag { "" } else { " <value>" };
            s.push_str(&format!("    --{}{}  {}\n", o.name, arg, o.help));
        };
        for o in self.opts {
            line(o);
        }
        if self.scoped {
            line(&SERVICE_OPT);
        }
        if self.list {
            for o in LIST_OPTS {
                line(o);
            }
            s.push_str(&format!("    sortable fields: {}\n", self.sorts.join(", ")));
        }
        s
    }
}

/// Longest command whose path is a prefix of the tokens.
pub fn find_command(tokens: &[String]) -> Option<&'static Cmd> {
    COMMANDS.iter().filter(|c| tokens.len() >= c.path.len() && c.path.iter().zip(tokens).all(|(a, b)| a == b)).max_by_key(|c| c.path.len())
}

const SYNTAX: &str = "SYNTAX\n\
One command per `execute` call: <group> <action> [<id>] [--option value]...\n\
Quote values that contain spaces: --name \"Ion Popescu\". Single quotes keep text literal, handy for JSON: --lines '[{...}]'.\n\
Ids are UUIDs, printed by the list/create commands. Output is JSON.\n--service <id|name> is accepted by every command that works inside a service; leave it out when the user has a default service or only one service.\n";

const QUOTE_LINES_HELP: &str = "QUOTE LINES (--lines)\n\
A JSON array; each line has:\n\
  type         \"part\" (default) or \"labour\"\n\
  description  text (required)\n\
  unit         unit of measure, for example \"buc\", \"h\", \"l\", \"g\" (default \"pcs\")\n\
  quantity     number, decimals allowed, for example 1.5 (required, greater than 0)\n\
  unit_price   price per unit WITHOUT VAT (required)\n\
  discount     optional: \"10%\" or a fixed amount like \"5\" taken off the line\n\
Example: --lines '[{\"type\":\"part\",\"description\":\"Oil filter\",\"unit\":\"buc\",\"quantity\":1,\"unit_price\":35.5},{\"type\":\"labour\",\"description\":\"Oil change\",\"unit\":\"h\",\"quantity\":0.5,\"unit_price\":150,\"discount\":\"10%\"}]'\n";

/// Full help text: every command with its arguments and options.
pub fn full_help() -> String {
    let mut s = String::from(SYNTAX);
    s.push_str("\nCOMMANDS\n  help [<command words>]   show this reference, or the help of one command\n\n");
    let mut group = "";
    for c in COMMANDS {
        if c.path[0] != group {
            group = c.path[0];
            s.push_str(&format!("[{group}]\n"));
        }
        s.push_str(&c.help());
        s.push('\n');
    }
    s.push_str(QUOTE_LINES_HELP);
    s
}

/// Help for `help <words>`: the matching commands, or the full reference when nothing is given.
pub fn help_for(words: &[String]) -> Result<String, String> {
    if words.is_empty() {
        return Ok(full_help());
    }
    let matches: Vec<&Cmd> = COMMANDS.iter().filter(|c| c.path.iter().zip(words).all(|(a, b)| a == b)).collect();
    if matches.is_empty() {
        return Err(format!("no command matches '{}'. Run `help` to list the commands.", words.join(" ")));
    }
    let mut s = String::new();
    for c in matches {
        s.push_str(&c.help());
        s.push('\n');
    }
    if words[0] == "quotes" {
        s.push_str(QUOTE_LINES_HELP);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_paths_are_unique() {
        let mut names: Vec<String> = COMMANDS.iter().map(|c| c.name()).collect();
        names.sort();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len());
    }

    #[test]
    fn full_help_mentions_every_command_and_option() {
        let h = full_help();
        for c in COMMANDS {
            assert!(h.contains(&c.usage()), "missing {}", c.name());
            for o in c.opts {
                assert!(h.contains(&format!("--{}", o.name)), "missing --{} of {}", o.name, c.name());
            }
        }
        assert!(h.contains("WITHOUT VAT"));
        assert!(h.contains("QUOTE LINES"));
    }

    #[test]
    fn help_for_filters_commands() {
        let h = help_for(&["quotes".into(), "create".into()]).unwrap();
        assert!(h.contains("quotes create") && !h.contains("customers create"));
        assert!(help_for(&["zzz".into()]).is_err());
        assert!(help_for(&[]).unwrap().contains("COMMANDS"));
    }

    #[test]
    fn list_commands_have_sortable_fields() {
        for c in COMMANDS.iter().filter(|c| c.list) {
            assert!(!c.sorts.is_empty(), "{} has no sortable fields", c.name());
        }
    }

    #[test]
    fn finds_the_longest_matching_command() {
        let t: Vec<String> = ["stamp", "upload-link"].iter().map(|s| s.to_string()).collect();
        assert_eq!(find_command(&t).unwrap().name(), "stamp upload-link");
        assert!(find_command(&["x".to_string()]).is_none());
    }
}
