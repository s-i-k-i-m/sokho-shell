use std::env;

pub fn parse(input: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();

    let mut quote: Option<char> = None;
    let mut started = false;

    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '\'' => {
                if quote == Some('\'') {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some('\'');
                    started = true;
                } else {
                    current.push(ch);
                }
            }

            '"' => {
                if quote == Some('"') {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some('"');
                    started = true;
                } else {
                    current.push(ch);
                }
            }

            // Only `\$` is treated as an escape. Backslashes are left alone so
            // Windows paths such as `C:\Users\me` keep working.
            '\\' if quote != Some('\'') && chars.peek() == Some(&'$') => {
                chars.next();
                current.push('$');
                started = true;
            }

            '$' if quote != Some('\'') => {
                started = true;

                if chars.peek() == Some(&'{') {
                    chars.next();

                    let mut name = String::new();
                    let mut closed = false;

                    for next in chars.by_ref() {
                        if next == '}' {
                            closed = true;
                            break;
                        }
                        name.push(next);
                    }

                    if closed && is_variable_name(&name) {
                        current.push_str(&lookup(&name));
                    } else {
                        current.push_str("${");
                        current.push_str(&name);
                        if closed {
                            current.push('}');
                        }
                    }
                } else {
                    let mut name = String::new();

                    while let Some(&next) = chars.peek() {
                        if next.is_ascii_alphanumeric() || next == '_' {
                            name.push(next);
                            chars.next();
                        } else {
                            break;
                        }
                    }

                    let valid = !name.is_empty()
                        && !name.starts_with(|c: char| c.is_ascii_digit());

                    if valid {
                        current.push_str(&lookup(&name));
                    } else {
                        current.push('$');
                        current.push_str(&name);
                    }
                }
            }

            '%' if quote != Some('\'') => {
                started = true;

                let probe = chars.clone();
                let mut name = String::new();
                let mut closed = false;

                for next in probe {
                    if next == '%' {
                        closed = true;
                        break;
                    }
                    if !(next.is_ascii_alphanumeric() || next == '_') {
                        break;
                    }
                    name.push(next);
                }

                if closed && is_variable_name(&name) {
                    for _ in 0..name.len() {
                        chars.next();
                    }
                    chars.next(); // closing '%'
                    current.push_str(&lookup(&name));
                } else {
                    current.push('%');
                }
            }

            c if c.is_whitespace() && quote.is_none() => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }

            _ => {
                current.push(ch);
                started = true;
            }
        }
    }

    if quote.is_some() {
        return Err("Unclosed quotation mark".to_string());
    }

    if started {
        args.push(current);
    }

    Ok(args)
}

fn is_variable_name(name: &str) -> bool {
    let mut chars = name.chars();

    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
        _ => false,
    }
}

fn lookup(name: &str) -> String {
    env::var(name).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn args(input: &str) -> Vec<String> {
        parse(input).expect("input should parse")
    }

    #[test]
    fn splits_on_whitespace() {
        assert_eq!(args("echo hello world"), ["echo", "hello", "world"]);
    }

    #[test]
    fn keeps_quoted_whitespace() {
        assert_eq!(args(r#"cd "Program Files""#), ["cd", "Program Files"]);
    }

    #[test]
    fn keeps_empty_quotes() {
        assert_eq!(args(r#"echo """#), ["echo", ""]);
    }

    #[test]
    fn leaves_windows_paths_alone() {
        assert_eq!(args(r"cd C:\Users\me"), ["cd", r"C:\Users\me"]);
    }

    #[test]
    fn expands_braced_variable() {
        let value = args(r"echo ${PATH}");
        assert_eq!(value[0], "echo");
        assert!(!value[1].is_empty());
    }

    #[test]
    fn undefined_variable_is_empty() {
        assert_eq!(
            args("echo $SOKHO_TEST_VARIABLE_THAT_DOES_NOT_EXIST"),
            ["echo", ""]
        );
    }

    #[test]
    fn single_quotes_disable_expansion() {
        assert_eq!(
            args("echo '$SOKHO_TEST_VARIABLE_THAT_DOES_NOT_EXIST'"),
            ["echo", "$SOKHO_TEST_VARIABLE_THAT_DOES_NOT_EXIST"]
        );
    }

    #[test]
    fn escaped_dollar_stays_literal() {
        assert_eq!(args(r"echo \$PATH"), ["echo", "$PATH"]);
    }

    #[test]
    fn lone_percent_stays_literal() {
        assert_eq!(args("echo 100%"), ["echo", "100%"]);
    }

    #[test]
    fn unclosed_quote_is_an_error() {
        assert!(parse(r#"echo "oops"#).is_err());
    }
}
