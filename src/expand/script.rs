use super::{ExpandResult, Expansion};
use shell_escape::escape;
use std::borrow::Cow;
use std::fmt::Write;

/// Renders a zsh script that applies `result` to `LBUFFER` and `RBUFFER`.
///
/// Expansions with an `if` condition become `if`/`elif` branches, and the first
/// expansion without a condition becomes the final (`else`) branch.
pub fn render(result: &ExpandResult, lbuffer: &str, rbuffer: &str) -> String {
    let mut script = String::new();

    // `abbr` is deprecated, remain for backward compatibility
    write!(
        script,
        r#"local command={command} trigger={trigger} abbr={trigger};"#,
        command = escape(Cow::from(result.command)),
        trigger = escape(Cow::from(result.last_arg)),
    )
    .unwrap();

    let rbuffer = escape(Cow::from(rbuffer));

    let mut has_if = false;
    for expansion in &result.expansions {
        match expansion.condition.map(|c| escape(Cow::from(c))) {
            Some(condition) if !has_if => write!(script, r#"if eval {condition};then "#).unwrap(),
            Some(condition) => write!(script, r#"elif eval {condition};then "#).unwrap(),
            None if has_if => script.push_str(r"else "),
            None => {}
        }

        render_expansion(&mut script, expansion, lbuffer, &rbuffer);

        if expansion.condition.is_none() {
            break;
        }
        has_if = true;
    }

    if has_if {
        script.push_str(r"fi");
    }

    script
}

fn render_expansion(script: &mut String, expansion: &Expansion, lbuffer: &str, rbuffer: &str) {
    let prefix = escape(Cow::from(&lbuffer[..expansion.replacing_index]));
    let left_snippet = escape(Cow::from(expansion.left_snippet));
    let right_snippet = escape(Cow::from(expansion.right_snippet));
    let eval_flag = if expansion.evaluate { "(e)" } else { "" };
    let has_placeholder = if expansion.has_placeholder { "1" } else { "" };

    for var in &expansion.variables {
        let name = escape(Cow::from(&var.name));
        let value = escape(Cow::from(var.value));
        write!(script, r#"local {name}={value};"#).unwrap();
    }

    write!(
        script,
        r"local left_snippet={left_snippet} right_snippet={right_snippet};"
    )
    .unwrap();

    if expansion.abort_on_error {
        // Evaluate first, and update the buffers only if the evaluation succeeds.
        write!(
            script,
            r#"if left_snippet="${{{eval_flag}left_snippet}}" && "#
        )
        .unwrap();
        write!(
            script,
            r#"right_snippet="${{{eval_flag}right_snippet}}";then "#
        )
        .unwrap();
        write!(script, r#"LBUFFER={prefix}"${{left_snippet}}";"#).unwrap();
        write!(script, r#"RBUFFER="${{right_snippet}}"{rbuffer};"#).unwrap();
        write!(script, r"__zabrze_has_placeholder={has_placeholder};").unwrap();
        script.push_str(r#"fi"#);
    } else {
        write!(script, r#"LBUFFER={prefix}"${{{eval_flag}left_snippet}}";"#).unwrap();
        write!(
            script,
            r#"RBUFFER="${{{eval_flag}right_snippet}}"{rbuffer};"#
        )
        .unwrap();
        write!(script, r"__zabrze_has_placeholder={has_placeholder};").unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expand::ExpansionVariable;

    fn expansion(left_snippet: &'static str) -> Expansion<'static> {
        Expansion {
            replacing_index: 0,
            left_snippet,
            right_snippet: "",
            condition: None,
            variables: vec![],
            evaluate: false,
            has_placeholder: false,
            abort_on_error: false,
        }
    }

    fn result(expansions: Vec<Expansion<'static>>) -> ExpandResult<'static> {
        ExpandResult {
            command: "rm",
            last_arg: "rm",
            expansions,
        }
    }

    const HEADER: &str = "local command=rm trigger=rm abbr=rm;";

    fn body(left_snippet: &str) -> String {
        format!(
            r#"local left_snippet={left_snippet} right_snippet='';LBUFFER=''"${{left_snippet}}";RBUFFER="${{right_snippet}}"'';__zabrze_has_placeholder=;"#
        )
    }

    #[test]
    fn test_render_simple() {
        let actual = render(&result(vec![expansion("trash")]), "rm", "");
        assert_eq!(actual, format!("{HEADER}{}", body("trash")));
    }

    #[test]
    fn test_render_condition_only() {
        let actual = render(
            &result(vec![Expansion {
                condition: Some("(( $+commands[trash] ))"),
                ..expansion("trash")
            }]),
            "rm",
            "",
        );
        assert_eq!(
            actual,
            format!(
                "{HEADER}if eval '(( $+commands[trash] ))';then {}fi",
                body("trash")
            )
        );
    }

    #[test]
    fn test_render_if_elif_else() {
        let actual = render(
            &result(vec![
                Expansion {
                    condition: Some("a"),
                    ..expansion("A")
                },
                Expansion {
                    condition: Some("b"),
                    ..expansion("B")
                },
                expansion("C"),
                // never rendered: follows an expansion without condition
                expansion("D"),
            ]),
            "rm",
            "",
        );
        assert_eq!(
            actual,
            format!(
                "{HEADER}if eval a;then {}elif eval b;then {}else {}fi",
                body("A"),
                body("B"),
                body("C"),
            )
        );
    }

    #[test]
    fn test_render_buffers() {
        let actual = render(
            &ExpandResult {
                command: "git cm",
                last_arg: "cm",
                expansions: vec![Expansion {
                    replacing_index: 12,
                    left_snippet: "commit -m '",
                    right_snippet: "'",
                    has_placeholder: true,
                    ..expansion("")
                }],
            },
            "echo a; git cm",
            " --amend",
        );
        assert_eq!(
            actual,
            concat!(
                r#"local command='git cm' trigger=cm abbr=cm;"#,
                r#"local left_snippet='commit -m '\''' right_snippet=''\''';"#,
                r#"LBUFFER='echo a; git '"${left_snippet}";"#,
                r#"RBUFFER="${right_snippet}"' --amend';"#,
                r#"__zabrze_has_placeholder=1;"#,
            )
        );
    }

    #[test]
    fn test_render_evaluate_with_variables() {
        let actual = render(
            &result(vec![Expansion {
                left_snippet: "awk '{print $$n}'",
                variables: vec![ExpansionVariable {
                    name: "n".to_string(),
                    value: "2",
                }],
                evaluate: true,
                ..expansion("")
            }]),
            "rm",
            "",
        );
        assert_eq!(
            actual,
            concat!(
                r#"local command=rm trigger=rm abbr=rm;"#,
                r#"local n=2;"#,
                r#"local left_snippet='awk '\''{print $$n}'\''' right_snippet='';"#,
                r#"LBUFFER=''"${(e)left_snippet}";"#,
                r#"RBUFFER="${(e)right_snippet}"'';"#,
                r#"__zabrze_has_placeholder=;"#,
            )
        );
    }

    #[test]
    fn test_render_abort_on_error() {
        let actual = render(
            &result(vec![Expansion {
                evaluate: true,
                abort_on_error: true,
                ..expansion("$(false)")
            }]),
            "rm",
            "",
        );
        assert_eq!(
            actual,
            concat!(
                r#"local command=rm trigger=rm abbr=rm;"#,
                r#"local left_snippet='$(false)' right_snippet='';"#,
                r#"if left_snippet="${(e)left_snippet}" && "#,
                r#"right_snippet="${(e)right_snippet}";then "#,
                r#"LBUFFER=''"${left_snippet}";"#,
                r#"RBUFFER="${right_snippet}"'';"#,
                r#"__zabrze_has_placeholder=;"#,
                r#"fi"#,
            )
        );
    }
}
