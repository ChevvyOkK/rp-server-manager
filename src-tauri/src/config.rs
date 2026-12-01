use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    /// 1-based line number; 0 means the issue concerns the whole file.
    pub line: usize,
    pub severity: Severity,
    pub message: String,
}

fn issue(line: usize, severity: Severity, message: impl Into<String>) -> Issue {
    Issue { line, severity, message: message.into() }
}

/// Splits a config line into tokens, honouring double quotes.
/// Returns None when a quote is left open.
pub fn tokenize(line: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut has_token = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    tokens.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
    }
    if in_quotes {
        return None;
    }
    if has_token {
        tokens.push(cur);
    }
    Some(tokens)
}

fn parse_endpoint(value: &str) -> Result<u16, String> {
    let (host, port) = value
        .rsplit_once(':')
        .ok_or_else(|| format!("endpoint '{value}' must look like host:port"))?;
    if host.is_empty() {
        return Err(format!("endpoint '{value}' has an empty host"));
    }
    match port.parse::<u32>() {
        Ok(p) if (1..=65535).contains(&p) => Ok(p as u16),
        _ => Err(format!("port '{port}' must be a number from 1 to 65535")),
    }
}

/// Validates a FiveM `server.cfg` and returns every problem found.
pub fn validate(text: &str) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut endpoints = 0;
    let mut maxclients_seen = false;
    let mut has_license = false;

    for (idx, raw) in text.lines().enumerate() {
        let n = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let tokens = match tokenize(line) {
            Some(t) => t,
            None => {
                issues.push(issue(n, Severity::Error, "unbalanced double quote"));
                continue;
            }
        };
        let Some(cmd) = tokens.first() else { continue };
        let args = &tokens[1..];
        match cmd.as_str() {
            "endpoint_add_tcp" | "endpoint_add_udp" => match args.first() {
                None => issues.push(issue(n, Severity::Error, format!("{cmd} needs host:port"))),
                Some(v) => {
                    endpoints += 1;
                    if let Err(e) = parse_endpoint(v) {
                        issues.push(issue(n, Severity::Error, e));
                    }
                }
            },
            "sv_maxclients" => {
                if maxclients_seen {
                    issues.push(issue(n, Severity::Warning, "sv_maxclients is set more than once"));
                }
                maxclients_seen = true;
                match args.first().and_then(|v| v.parse::<u32>().ok()) {
                    Some(v) if (1..=2048).contains(&v) => {}
                    _ => issues.push(issue(n, Severity::Error, "sv_maxclients must be 1..2048")),
                }
            }
            "sv_licenseKey" => {
                has_license = true;
                match args.first().map(String::as_str) {
                    None | Some("") | Some("changeme") => issues.push(issue(
                        n,
                        Severity::Error,
                        "sv_licenseKey is empty or a placeholder",
                    )),
                    _ => {}
                }
            }
            "set" | "setr" | "sets" => {
                if args.len() < 2 {
                    issues.push(issue(n, Severity::Error, format!("{cmd} needs a name and a value")));
                }
            }
            "ensure" | "start" | "restart" | "stop" => {
                if args.is_empty() {
                    issues.push(issue(n, Severity::Error, format!("{cmd} needs a resource name")));
                }
            }
            _ => {}
        }
    }

    if endpoints == 0 {
        issues.push(issue(0, Severity::Warning, "no endpoint_add_tcp/udp: the server will not listen"));
    }
    if !has_license {
        issues.push(issue(0, Severity::Error, "sv_licenseKey is missing"));
    }
    issues
}

pub fn has_errors(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.severity == Severity::Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "endpoint_add_tcp \"0.0.0.0:30120\"\nendpoint_add_udp \"0.0.0.0:30120\"\nsv_maxclients 48\nsv_licenseKey abc123\nensure chat\n";

    #[test]
    fn valid_config_has_no_issues() {
        assert!(validate(GOOD).is_empty());
    }

    #[test]
    fn tokenize_handles_quotes() {
        assert_eq!(
            tokenize("set sv_hostname \"My RP\"").unwrap(),
            vec!["set", "sv_hostname", "My RP"]
        );
        assert_eq!(tokenize("a \"\"").unwrap(), vec!["a", ""]);
    }

    #[test]
    fn tokenize_rejects_open_quote() {
        assert!(tokenize("set x \"oops").is_none());
    }

    #[test]
    fn bad_port_is_reported_with_line() {
        let issues = validate("endpoint_add_tcp \"0.0.0.0:99999\"\nsv_licenseKey k\n");
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].line, 1);
        assert_eq!(issues[0].severity, Severity::Error);
    }

    #[test]
    fn endpoint_parsing() {
        assert!(parse_endpoint("localhost").is_err());
        assert!(parse_endpoint(":30120").is_err());
        assert_eq!(parse_endpoint("0.0.0.0:30120").unwrap(), 30120);
    }

    #[test]
    fn maxclients_bounds() {
        for bad in ["0", "2049", "abc"] {
            let cfg = GOOD.replace("sv_maxclients 48", &format!("sv_maxclients {bad}"));
            assert!(has_errors(&validate(&cfg)), "{bad} should be rejected");
        }
    }

    #[test]
    fn duplicate_maxclients_is_warning() {
        let cfg = format!("{GOOD}sv_maxclients 32\n");
        let issues = validate(&cfg);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    #[test]
    fn missing_license_and_endpoint() {
        let issues = validate("sv_maxclients 10\n");
        assert!(has_errors(&issues));
        assert_eq!(issues.iter().filter(|i| i.line == 0).count(), 2);
    }

    #[test]
    fn placeholder_license_is_error() {
        let cfg = "endpoint_add_tcp \"0.0.0.0:30120\"\nsv_licenseKey changeme\n";
        assert!(has_errors(&validate(cfg)));
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let cfg = format!("# comment\n// another\n\n{GOOD}");
        assert!(validate(&cfg).is_empty());
    }

    #[test]
    fn set_and_ensure_need_arguments() {
        let cfg = format!("{GOOD}set onlyname\nensure\n");
        assert_eq!(validate(&cfg).len(), 2);
    }
}
