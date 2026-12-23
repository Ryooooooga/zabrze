mod parser;
mod script;

use crate::config::Config;
use crate::config::snippet::{Action, Match, Snippet};
use crate::opt::ExpandArgs;
use parser::Line;

#[derive(Debug, Eq, PartialEq)]
pub struct ExpandResult<'a> {
    pub command: &'a str,
    pub trigger: &'a str,
    pub expansions: Vec<Expansion<'a>>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct ExpansionVariable<'a> {
    pub name: String,
    pub value: &'a str,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Expansion<'a> {
    /// Byte index in lbuffer from which the text is replaced by the snippet.
    pub replacing_index: usize,
    pub left_snippet: &'a str,
    pub right_snippet: &'a str,
    pub condition: Option<&'a str>,
    pub variables: Vec<ExpansionVariable<'a>>,
    pub evaluate: bool,
    pub has_placeholder: bool,
    pub abort_on_error: bool,
}

pub fn run(args: &ExpandArgs) {
    let config = Config::load_or_exit();

    let result = expand(&config, &args.lbuffer);
    if result.expansions.is_empty() {
        return;
    }

    println!("{}", script::render(&result, &args.lbuffer, &args.rbuffer));
}

fn expand<'a>(config: &'a Config, lbuffer: &'a str) -> ExpandResult<'a> {
    let line = Line::parse(lbuffer);

    if line.trigger.is_empty() {
        return ExpandResult {
            command: line.command,
            trigger: line.trigger,
            expansions: Vec::new(),
        };
    }

    let expansions = find_matches(config.snippets(), line.command, line.trigger)
        .iter()
        .map(|m| to_expansion(&line, m))
        .collect();

    ExpandResult {
        command: line.command,
        trigger: line.trigger,
        expansions,
    }
}

fn to_expansion<'a>(line: &Line<'a>, m: &Match<'a>) -> Expansion<'a> {
    Expansion {
        replacing_index: match m.action() {
            Action::ReplaceLast => line.trigger_index(),
            Action::ReplaceAll => line.command_index(),
        },
        left_snippet: m.left_snippet(),
        right_snippet: m.right_snippet(),
        condition: m.condition(),
        variables: m
            .captures
            .iter()
            .map(|c| ExpansionVariable {
                name: c.name.to_string(),
                value: c.value,
            })
            .collect(),
        evaluate: m.evaluate(),
        has_placeholder: m.has_placeholder(),
        abort_on_error: m.abort_on_error(),
    }
}

/// Collects matching snippets in order, up to and including the first one
/// without an `if` condition (which always applies, so later ones never do).
fn find_matches<'a>(
    snippets: impl IntoIterator<Item = &'a Snippet>,
    command: &'a str,
    trigger: &'a str,
) -> Vec<Match<'a>> {
    let mut matches = Vec::new();
    for snippet in snippets {
        if let Some(m) = snippet.do_match(command, trigger) {
            let has_condition = m.condition().is_some();
            matches.push(m);

            if !has_condition {
                break;
            }
        }
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> Config {
        Config::load_from_str(
            r#"
            [[snippets]]
            name = "git"
            trigger = "g"
            snippet = "git"

            [[snippets]]
            name = "git commit"
            trigger = "c"
            snippet = "commit"
            global = true
            context = '^git '

            [[snippets]]
            name = ">/dev/null"
            trigger = "null"
            snippet = ">/dev/null"
            global = true

            [[snippets]]
            name = "$HOME"
            trigger = "home"
            snippet = "$HOME"
            evaluate = true

            [[snippets]]
            name = "git commit -m ''"
            trigger = "cm"
            snippet = "commit -m '{}'"
            global = true
            context = '^git '

            [[snippets]]
            name = "sudo apt install -y"
            trigger = "install"
            snippet = "sudo apt install -y"
            action = "replace-all"
            global = true
            context = "^apt "
            if = "(( ${+commands[apt]} ))"

            [[snippets]]
            name = "trash"
            trigger = "rm"
            snippet = "trash"
            if = "(( ${+commands[trash]} ))"

            [[snippets]]
            name = "rm -r"
            trigger = "rm"
            snippet = "rm -r"

            [[snippets]]
            name = "never matched"
            trigger = "rm"
            snippet = "never"

            [[snippets]]
            name = "cd .."
            trigger-pattern = '\.\.$'
            snippet = "cd $trigger"
            evaluate = true

            [[snippets]]
            name = ".N"
            trigger-pattern = '^\.(?<n>\d+)$'
            snippet = "awk '{print \\$$n}'"
            evaluate = true
            "#,
        )
        .unwrap()
    }

    #[test]
    fn test_expand() {
        let config = test_config();

        struct Scenario<'a> {
            pub testname: &'a str,
            pub lbuffer: &'a str,
            pub expected: ExpandResult<'a>,
        }

        let scenarios = &[
            Scenario {
                testname: "empty",
                lbuffer: "",
                expected: ExpandResult {
                    command: "",
                    trigger: "",
                    expansions: Vec::new(),
                },
            },
            Scenario {
                testname: "simple snippet",
                lbuffer: "g",
                expected: ExpandResult {
                    command: "g",
                    trigger: "g",
                    expansions: vec![Expansion {
                        replacing_index: 0,
                        left_snippet: "git",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: false,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "simple snippet with leading command",
                lbuffer: "echo hello; g",
                expected: ExpandResult {
                    command: "g",
                    trigger: "g",
                    expansions: vec![Expansion {
                        replacing_index: 12,
                        left_snippet: "git",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: false,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "global snippet",
                lbuffer: "echo hello null",
                expected: ExpandResult {
                    command: "echo hello null",
                    trigger: "null",
                    expansions: vec![Expansion {
                        replacing_index: 11,
                        left_snippet: ">/dev/null",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: false,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "global snippet with context",
                lbuffer: "echo hello; git c",
                expected: ExpandResult {
                    command: "git c",
                    trigger: "c",
                    expansions: vec![Expansion {
                        replacing_index: 16,
                        left_snippet: "commit",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: false,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "global snippet with miss matched context",
                lbuffer: "echo git c",
                expected: ExpandResult {
                    command: "echo git c",
                    trigger: "c",
                    expansions: Vec::new(),
                },
            },
            Scenario {
                testname: "no matched snippet",
                lbuffer: "echo",
                expected: ExpandResult {
                    command: "echo",
                    trigger: "echo",
                    expansions: Vec::new(),
                },
            },
            Scenario {
                testname: "simple snippet with evaluate=true",
                lbuffer: "home",
                expected: ExpandResult {
                    command: "home",
                    trigger: "home",
                    expansions: vec![Expansion {
                        replacing_index: 0,
                        left_snippet: "$HOME",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: true,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "simple snippet with placeholder",
                lbuffer: "git cm",
                expected: ExpandResult {
                    command: "git cm",
                    trigger: "cm",
                    expansions: vec![Expansion {
                        replacing_index: 4,
                        left_snippet: "commit -m '",
                        right_snippet: "'",
                        condition: None,
                        variables: vec![],
                        evaluate: false,
                        has_placeholder: true,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "replace-all action",
                lbuffer: "apt install",
                expected: ExpandResult {
                    command: "apt install",
                    trigger: "install",
                    expansions: vec![Expansion {
                        replacing_index: 0,
                        left_snippet: "sudo apt install -y",
                        right_snippet: "",
                        condition: Some("(( ${+commands[apt]} ))"),
                        variables: vec![],
                        evaluate: false,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "prepend action",
                lbuffer: "..",
                expected: ExpandResult {
                    command: "..",
                    trigger: "..",
                    expansions: vec![Expansion {
                        replacing_index: 0,
                        left_snippet: "cd $trigger",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: true,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "prepend action 2",
                lbuffer: "pwd; ../..",
                expected: ExpandResult {
                    command: "../..",
                    trigger: "../..",
                    expansions: vec![Expansion {
                        replacing_index: 5,
                        left_snippet: "cd $trigger",
                        right_snippet: "",
                        condition: None,
                        variables: vec![],
                        evaluate: true,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
            Scenario {
                testname: "conditional",
                lbuffer: "rm",
                expected: ExpandResult {
                    command: "rm",
                    trigger: "rm",
                    expansions: vec![
                        Expansion {
                            replacing_index: 0,
                            left_snippet: "trash",
                            right_snippet: "",
                            condition: Some("(( ${+commands[trash]} ))"),
                            variables: vec![],
                            evaluate: false,
                            has_placeholder: false,
                            abort_on_error: false,
                        },
                        Expansion {
                            replacing_index: 0,
                            left_snippet: "rm -r",
                            right_snippet: "",
                            condition: None,
                            variables: vec![],
                            evaluate: false,
                            has_placeholder: false,
                            abort_on_error: false,
                        },
                    ],
                },
            },
            Scenario {
                testname: "with captures",
                lbuffer: ".2",
                expected: ExpandResult {
                    command: ".2",
                    trigger: ".2",
                    expansions: vec![Expansion {
                        replacing_index: 0,
                        left_snippet: r"awk '{print \$$n}'",
                        right_snippet: "",
                        condition: None,
                        variables: vec![ExpansionVariable {
                            name: "n".to_string(),
                            value: "2",
                        }],
                        evaluate: true,
                        has_placeholder: false,
                        abort_on_error: false,
                    }],
                },
            },
        ];

        for s in scenarios {
            let actual = expand(&config, s.lbuffer);

            assert_eq!(actual, s.expected, "{}", s.testname);
        }
    }

    #[test]
    fn test_find_matches() {
        let config = Config::load_from_str(
            r#"
            [[snippets]]
            name = "unmatched"
            trigger = "x"
            snippet = "unmatched"

            [[snippets]]
            name = "conditional 1"
            trigger = "rm"
            snippet = "trash"
            if = "a"

            [[snippets]]
            name = "conditional 2"
            trigger = "rm"
            snippet = "gomi"
            if = "b"

            [[snippets]]
            name = "fallback"
            trigger = "rm"
            snippet = "rm -i"

            [[snippets]]
            name = "after fallback"
            trigger = "rm"
            snippet = "never"
            "#,
        )
        .unwrap();

        let snippets = |command| {
            let line = Line::parse(command);
            find_matches(config.snippets(), line.command, line.trigger)
                .iter()
                .map(|m| m.left_snippet())
                .collect::<Vec<_>>()
        };

        assert_eq!(snippets("rm"), vec!["trash", "gomi", "rm -i"]);
        assert_eq!(snippets("x"), vec!["unmatched"]);
        assert_eq!(snippets("echo rm"), Vec::<&str>::new());
    }
}
