/// Update action the CLI should perform after the TUI exits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    /// Update via `npm install -g @openai/codex@latest`.
    NpmGlobalLatest,
    /// Update via `bun install -g @openai/codex@latest`.
    BunGlobalLatest,
    /// Update via `brew upgrade codex`.
    BrewUpgrade,
}

impl UpdateAction {
    /// Returns the list of command-line arguments for invoking the update.
    pub fn command_args(self) -> (&'static str, &'static [&'static str]) {
        match self {
            UpdateAction::NpmGlobalLatest => ("npm", &["install", "-g", "@openai/codex"]),
            UpdateAction::BunGlobalLatest => ("bun", &["install", "-g", "@openai/codex"]),
            UpdateAction::BrewUpgrade => ("brew", &["upgrade", "--cask", "codex"]),
        }
    }

    /// Returns string representation of the command-line arguments for invoking the update.
    pub fn command_str(self) -> String {
        let (command, args) = self.command_args();
        shlex::try_join(std::iter::once(command).chain(args.iter().copied()))
            .unwrap_or_else(|_| format!("{command} {}", args.join(" ")))
    }

    /// Returns the command and arguments to query the currently installed version.
    pub fn version_query_args(self) -> (&'static str, &'static [&'static str]) {
        match self {
            UpdateAction::NpmGlobalLatest => {
                ("npm", &["list", "-g", "@openai/codex", "--depth=0"])
            }
            UpdateAction::BunGlobalLatest => ("bun", &["pm", "ls", "-g"]),
            UpdateAction::BrewUpgrade => ("brew", &["list", "--cask", "--versions", "codex"]),
        }
    }

    /// Parse the installed version string from the output of the version query command.
    pub fn parse_installed_version(self, output: &str) -> Option<String> {
        match self {
            UpdateAction::NpmGlobalLatest => {
                // Output looks like: `-- @openai/codex@1.2.3`
                for line in output.lines() {
                    if let Some(idx) = line.find("@openai/codex@") {
                        let after = &line[idx + "@openai/codex@".len()..];
                        let version = after.split_whitespace().next().unwrap_or(after);
                        return Some(version.trim().to_string());
                    }
                }
                None
            }
            UpdateAction::BunGlobalLatest => {
                // Output contains lines like: `@openai/codex@1.2.3`
                for line in output.lines() {
                    if let Some(idx) = line.find("@openai/codex@") {
                        let after = &line[idx + "@openai/codex@".len()..];
                        let version = after.split_whitespace().next().unwrap_or(after);
                        return Some(version.trim().to_string());
                    }
                }
                None
            }
            UpdateAction::BrewUpgrade => {
                // Output looks like: `codex 1.2.3`
                for line in output.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 && parts[0] == "codex" {
                        return Some(parts[1].trim().to_string());
                    }
                }
                None
            }
        }
    }
}

#[cfg(not(debug_assertions))]
pub(crate) fn get_update_action() -> Option<UpdateAction> {
    let exe = std::env::current_exe().unwrap_or_default();
    let managed_by_npm = std::env::var_os("CODEX_MANAGED_BY_NPM").is_some();
    let managed_by_bun = std::env::var_os("CODEX_MANAGED_BY_BUN").is_some();

    detect_update_action(
        cfg!(target_os = "macos"),
        &exe,
        managed_by_npm,
        managed_by_bun,
    )
}

#[cfg(any(not(debug_assertions), test))]
fn detect_update_action(
    is_macos: bool,
    current_exe: &std::path::Path,
    managed_by_npm: bool,
    managed_by_bun: bool,
) -> Option<UpdateAction> {
    if managed_by_npm {
        Some(UpdateAction::NpmGlobalLatest)
    } else if managed_by_bun {
        Some(UpdateAction::BunGlobalLatest)
    } else if is_macos
        && (current_exe.starts_with("/opt/homebrew") || current_exe.starts_with("/usr/local"))
    {
        Some(UpdateAction::BrewUpgrade)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_npm_version_output() {
        let output = "/usr/local/lib\n\
                      `-- @openai/codex@1.2.3\n";
        assert_eq!(
            UpdateAction::NpmGlobalLatest.parse_installed_version(output),
            Some("1.2.3".to_string())
        );
    }

    #[test]
    fn parse_npm_version_output_empty() {
        let output = "/usr/local/lib\n`-- (empty)\n";
        assert_eq!(
            UpdateAction::NpmGlobalLatest.parse_installed_version(output),
            None
        );
    }

    #[test]
    fn parse_bun_version_output() {
        let output = "@openai/codex@0.9.5\n";
        assert_eq!(
            UpdateAction::BunGlobalLatest.parse_installed_version(output),
            Some("0.9.5".to_string())
        );
    }

    #[test]
    fn parse_brew_version_output() {
        let output = "codex 0.96.0\n";
        assert_eq!(
            UpdateAction::BrewUpgrade.parse_installed_version(output),
            Some("0.96.0".to_string())
        );
    }

    #[test]
    fn parse_brew_version_no_match() {
        let output = "some-other-cask 1.0.0\n";
        assert_eq!(
            UpdateAction::BrewUpgrade.parse_installed_version(output),
            None
        );
    }

    #[test]
    fn detects_update_action_without_env_mutation() {
        assert_eq!(
            detect_update_action(
                /*is_macos*/ false,
                std::path::Path::new("/any/path"),
                /*managed_by_npm*/ false,
                /*managed_by_bun*/ false
            ),
            None
        );
        assert_eq!(
            detect_update_action(
                /*is_macos*/ false,
                std::path::Path::new("/any/path"),
                /*managed_by_npm*/ true,
                /*managed_by_bun*/ false
            ),
            Some(UpdateAction::NpmGlobalLatest)
        );
        assert_eq!(
            detect_update_action(
                /*is_macos*/ false,
                std::path::Path::new("/any/path"),
                /*managed_by_npm*/ false,
                /*managed_by_bun*/ true
            ),
            Some(UpdateAction::BunGlobalLatest)
        );
        assert_eq!(
            detect_update_action(
                /*is_macos*/ true,
                std::path::Path::new("/opt/homebrew/bin/codex"),
                /*managed_by_npm*/ false,
                /*managed_by_bun*/ false
            ),
            Some(UpdateAction::BrewUpgrade)
        );
        assert_eq!(
            detect_update_action(
                /*is_macos*/ true,
                std::path::Path::new("/usr/local/bin/codex"),
                /*managed_by_npm*/ false,
                /*managed_by_bun*/ false
            ),
            Some(UpdateAction::BrewUpgrade)
        );
    }
}
