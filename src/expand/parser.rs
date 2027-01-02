use regex_lite::Regex;

/// The part of lbuffer that is relevant to the expansion.
///
/// `command` and `trigger` are suffixes of `lbuffer`.
#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    lbuffer: &'a str,
    /// The last command in lbuffer, e.g. `git c` in `echo a; git c`.
    pub command: &'a str,
    /// The word to be expanded, i.e. the last argument of `command` (e.g. `c` in `git c`).
    pub trigger: &'a str,
}

impl<'a> Line<'a> {
    pub fn parse(lbuffer: &'a str) -> Self {
        let command = lbuffer[find_last_command_index(lbuffer)..].trim_start();

        let (_, trigger) = command
            .rsplit_once(char::is_whitespace)
            .unwrap_or(("", command));

        Self {
            lbuffer,
            command,
            trigger,
        }
    }

    /// Returns the line with command prefixes (e.g. `sudo `) removed from `command`.
    ///
    /// The first of `prefixes` that matches `command` (and ends before `trigger`)
    /// is removed along with everything before the match, repeatedly until none
    /// of them matches. Anchor a pattern with `^` to match only at the beginning.
    pub fn strip_prefixes(&self, prefixes: &[&Regex]) -> Self {
        let mut command = self.command;

        loop {
            let max_len = command.len() - self.trigger.len();

            let Some(m) = prefixes
                .iter()
                .filter_map(|prefix| prefix.find(&command[..max_len]))
                .find(|m| !m.is_empty())
            else {
                return Self { command, ..*self };
            };

            command = command[m.end()..].trim_start();
        }
    }

    /// Returns the byte index in lbuffer where `command` starts.
    pub fn command_index(&self) -> usize {
        self.lbuffer.len() - self.command.len()
    }

    /// Returns the byte index in lbuffer where `trigger` starts.
    pub fn trigger_index(&self) -> usize {
        self.lbuffer.len() - self.trigger.len()
    }
}

fn find_last_command_index(line: &str) -> usize {
    line.rfind([';', '&', '|', '(', '`', '\n'])
        .map(|i| i + 1)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_last_command_index() {
        assert_eq!(find_last_command_index("git commit"), 0);
        assert_eq!(find_last_command_index("echo hello; git commit"), 11);
        assert_eq!(find_last_command_index("echo hello && git commit"), 13);
        assert_eq!(find_last_command_index("seq 10 | tail -3 | cat"), 18);
    }

    #[test]
    fn test_line_parse() {
        struct Scenario {
            lbuffer: &'static str,
            command: &'static str,
            trigger: &'static str,
        }

        let scenarios = [
            Scenario {
                lbuffer: "",
                command: "",
                trigger: "",
            },
            Scenario {
                lbuffer: "  ",
                command: "",
                trigger: "",
            },
            Scenario {
                lbuffer: "g",
                command: "g",
                trigger: "g",
            },
            Scenario {
                lbuffer: "  g",
                command: "g",
                trigger: "g",
            },
            Scenario {
                lbuffer: "git c",
                command: "git c",
                trigger: "c",
            },
            Scenario {
                lbuffer: "git c ",
                command: "git c ",
                trigger: "",
            },
            Scenario {
                lbuffer: "echo a;git c",
                command: "git c",
                trigger: "c",
            },
            Scenario {
                lbuffer: "echo a && git  c",
                command: "git  c",
                trigger: "c",
            },
            Scenario {
                lbuffer: "seq 10 | .1",
                command: ".1",
                trigger: ".1",
            },
            Scenario {
                lbuffer: "echo $(g",
                command: "g",
                trigger: "g",
            },
            Scenario {
                lbuffer: "echo a\ng",
                command: "g",
                trigger: "g",
            },
        ];

        for s in scenarios {
            let line = Line::parse(s.lbuffer);
            assert_eq!(line.command, s.command, "command of {:?}", s.lbuffer);
            assert_eq!(line.trigger, s.trigger, "trigger of {:?}", s.lbuffer);
        }
    }

    #[test]
    fn test_line_index() {
        let line = Line::parse("echo a; git c");
        assert_eq!(line.command_index(), 8);
        assert_eq!(line.trigger_index(), 12);

        let line = Line::parse("echo a; git c ");
        assert_eq!(line.command_index(), 8);
        assert_eq!(line.trigger_index(), 14);
    }

    #[test]
    fn test_line_strip_prefixes() {
        let prefixes =
            [r"^sudo\s", r"^env(\s+\w+=\S*)*\s", r"^nohup", "foo"].map(|p| Regex::new(p).unwrap());
        let prefixes = prefixes.iter().collect::<Vec<_>>();

        let strip = |lbuffer| {
            let line = Line::parse(lbuffer).strip_prefixes(&prefixes);
            (line.command, line.trigger, line.command_index())
        };

        assert_eq!(strip("g"), ("g", "g", 0));
        assert_eq!(strip("sudo g"), ("g", "g", 5));
        assert_eq!(strip("sudo  git c"), ("git c", "c", 6));
        assert_eq!(strip("echo; sudo g"), ("g", "g", 11));
        assert_eq!(strip("env A=1 B=2 g"), ("g", "g", 12));
        // repeatedly
        assert_eq!(strip("sudo env A=1 B=2 nohup g"), ("g", "g", 23));
        assert_eq!(strip("nohup sudo g"), ("g", "g", 11));
        // anchored patterns match only at the beginning
        assert_eq!(strip("echo sudo g"), ("echo sudo g", "g", 0));
        // unanchored patterns match anywhere
        assert_eq!(strip("foo g"), ("g", "g", 4));
        assert_eq!(strip("echo foo g"), ("g", "g", 9));
        assert_eq!(strip("echo foobar g"), ("bar g", "g", 8));
        // as the regex matches
        assert_eq!(strip("sudoedit g"), ("sudoedit g", "g", 0));
        assert_eq!(strip("nohupx g"), ("x g", "g", 5));
        // never strips the trigger
        assert_eq!(strip("nohup"), ("nohup", "nohup", 0));
        assert_eq!(strip("sudo nohup"), ("nohup", "nohup", 5));
        assert_eq!(strip("sudo "), ("", "", 5));
    }
}
