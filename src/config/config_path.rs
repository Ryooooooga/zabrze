use std::env;
use std::ffi::OsString;

static ZABRZE_CONFIG_HOME_ENV_KEY: &str = "ZABRZE_CONFIG_HOME";
static XDG_CONFIG_HOME_ENV_KEY: &str = "XDG_CONFIG_HOME";
static HOME_ENV_KEY: &str = "HOME";

static DEFAULT_CONFIG_DIR: &str = "zabrze";

fn get_default_dir<'a, Env: Fn(&'a str) -> Option<OsString>>(env: Env) -> Option<String> {
    // Return $ZABRZE_CONFIG_HOME if defined
    if let Some(zabrze_config_home) = env(ZABRZE_CONFIG_HOME_ENV_KEY) {
        return zabrze_config_home.to_str().map(String::from);
    }

    // Get ${XDG_CONFIG_HOME:-$HOME/.config}
    if let Some(xdg_config_home) = env(XDG_CONFIG_HOME_ENV_KEY) {
        return xdg_config_home
            .to_str()
            .map(|xdg_config_home| format!("{xdg_config_home}/{DEFAULT_CONFIG_DIR}"));
    }

    let home = env(HOME_ENV_KEY)?;
    home.to_str()
        .map(|home| format!("{home}/.config/{DEFAULT_CONFIG_DIR}"))
}

pub fn get_default_config_dir() -> Option<String> {
    get_default_dir(env::var_os)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_config_path() {
        struct Scenario {
            pub testname: &'static str,
            pub envs: HashMap<&'static str, &'static str>,
            pub expected: &'static str,
        }

        let scenarios = [
            Scenario {
                testname: "follow ZABRZE_CONFIG_HOME",
                envs: vec![
                    ("ZABRZE_CONFIG_HOME", "/home/user/.zabrze"),
                    ("XDG_CONFIG_HOME", "/home/user/.xdgConfig"),
                    ("HOME", "/home/user"),
                ]
                .into_iter()
                .collect(),
                expected: "/home/user/.zabrze",
            },
            Scenario {
                testname: "follow XDG_CONFIG_HOME",
                envs: vec![
                    ("XDG_CONFIG_HOME", "/home/user/.xdgConfig"),
                    ("HOME", "/home/user"),
                ]
                .into_iter()
                .collect(),
                expected: "/home/user/.xdgConfig/zabrze",
            },
            Scenario {
                testname: "use default path",
                envs: vec![("HOME", "/home/user")].into_iter().collect(),
                expected: "/home/user/.config/zabrze",
            },
        ];

        for s in &scenarios {
            assert_eq!(
                get_default_dir(|key| s.envs.get(key).map(OsString::from)),
                Some(s.expected.to_string()),
                "{}",
                s.testname
            );
        }
    }
}
