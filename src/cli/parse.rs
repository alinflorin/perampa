//! Tokenizer and argument parser for the fake CLI.

use std::collections::HashMap;

use super::catalog::{find_command, Cmd};

#[derive(Debug)]
pub struct Parsed {
    pub cmd: &'static Cmd,
    pub positional: Vec<String>,
    pub opts: HashMap<String, String>,
}

/// Splits a command line like a small shell: whitespace separated, `"double"` quotes with backslash escapes,
/// `'single'` quotes taken literally.
pub fn tokenize(line: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_token = true;
                loop {
                    match chars.next() {
                        None => return Err("unterminated double quote".into()),
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(n @ ('"' | '\\')) => cur.push(n),
                            Some('n') => cur.push('\n'),
                            Some(n) => {
                                cur.push('\\');
                                cur.push(n);
                            }
                            None => return Err("unterminated double quote".into()),
                        },
                        Some(ch) => cur.push(ch),
                    }
                }
            }
            '\'' => {
                in_token = true;
                loop {
                    match chars.next() {
                        None => return Err("unterminated single quote".into()),
                        Some('\'') => break,
                        Some(ch) => cur.push(ch),
                    }
                }
            }
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            c => {
                in_token = true;
                cur.push(c);
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    Ok(tokens)
}

pub fn parse(line: &str) -> Result<Parsed, String> {
    let tokens = tokenize(line)?;
    if tokens.is_empty() {
        return Err("empty command. Run `help` to list the commands.".into());
    }
    let cmd = find_command(&tokens).ok_or_else(|| {
        format!("unknown command '{}'. Run `help` to list the commands.", tokens.iter().take(2).cloned().collect::<Vec<_>>().join(" "))
    })?;
    let rest = &tokens[cmd.path.len()..];
    let mut positional = Vec::new();
    let mut opts = HashMap::new();
    let mut i = 0;
    while i < rest.len() {
        let t = &rest[i];
        if let Some(name) = t.strip_prefix("--") {
            let (name, inline) = match name.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (name, None),
            };
            let Some(spec) = cmd.accepted_opt(name) else {
                return Err(format!("unknown option --{name} for '{}'. Run `help {}`.", cmd.path.join(" "), cmd.path.join(" ")));
            };
            let value = if let Some(v) = inline {
                v
            } else if spec.flag {
                "true".to_string()
            } else {
                i += 1;
                rest.get(i).cloned().ok_or_else(|| format!("option --{name} needs a value"))?
            };
            opts.insert(name.to_string(), value);
        } else {
            positional.push(t.clone());
        }
        i += 1;
    }
    if positional.len() > cmd.args.len() {
        return Err(format!("too many arguments for '{}'. Usage: {}", cmd.path.join(" "), cmd.usage()));
    }
    Ok(Parsed { cmd, positional, opts })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_quotes_and_escapes() {
        assert_eq!(tokenize(r#"customers create --name "Ion Popescu" --phone 0722"#).unwrap(), vec!["customers", "create", "--name", "Ion Popescu", "--phone", "0722"]);
        assert_eq!(tokenize(r#"--lines '[{"a":"b c"}]'"#).unwrap(), vec!["--lines", r#"[{"a":"b c"}]"#]);
        assert_eq!(tokenize(r#"--x "say \"hi\"""#).unwrap(), vec!["--x", r#"say "hi""#]);
        assert_eq!(tokenize(r#"a "" b"#).unwrap(), vec!["a", "", "b"]);
        assert!(tokenize("--x \"open").is_err());
        assert!(tokenize("--x 'open").is_err());
    }

    #[test]
    fn parses_command_options_and_positionals() {
        let p = parse("customers get 3f2b6c1e-0000-0000-0000-000000000000").unwrap();
        assert_eq!(p.cmd.path, &["customers", "get"]);
        assert_eq!(p.positional.len(), 1);
        let p = parse("customers list --q ștefan --page-size=5 --service Auto").unwrap();
        assert_eq!(p.opts["q"], "ștefan");
        assert_eq!(p.opts["page-size"], "5");
        assert_eq!(p.opts["service"], "Auto");
    }

    #[test]
    fn rejects_bad_input_with_helpful_messages() {
        assert!(parse("").is_err());
        assert!(parse("nope nope").unwrap_err().contains("unknown command"));
        assert!(parse("customers list --bogus 1").unwrap_err().contains("unknown option"));
        assert!(parse("customers list --q").unwrap_err().contains("needs a value"));
        assert!(parse("customers get a b").unwrap_err().contains("too many arguments"));
    }

    #[test]
    fn list_commands_accept_common_list_options_and_flags_need_no_value() {
        let p = parse("quotes list --sort number --order desc --page 2").unwrap();
        assert_eq!(p.opts["order"], "desc");
        let p = parse("services delete --confirm --service X").unwrap();
        assert_eq!(p.opts["confirm"], "true");
    }
}
