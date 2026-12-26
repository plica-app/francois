//! How `claude` is started for a context: a turn's own path, without a message (FR-2, FR-5).

use super::context::ContextSpec;
use super::McpEvent;
use crate::process_util::CommandBuilder;

pub enum Launch<'a> {
    Version,
    /// A control process, with this `--settings` (FR-5).
    Control(&'a str),
    /// `claude mcp …`: it edits Claude Code's own files and ends. No secret goes in these arguments.
    Mcp(&'a [&'a str]),
}

impl Launch<'_> {
    pub fn args(&self) -> Vec<String> {
        let args: &[&str] = match self {
            Launch::Version => &["--version"],
            Launch::Control(settings) => &[
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--settings",
                settings,
            ],
            Launch::Mcp(args) => {
                let args = std::iter::once(&"mcp").chain(*args);
                return args.map(|a| a.to_string()).collect();
            }
        };
        args.iter().map(|a| a.to_string()).collect()
    }
}

pub type Launcher = Box<dyn Fn(&ContextSpec, &Launch) -> CommandBuilder + Send + Sync>;
/// Where the events go.
pub type Sink = Box<dyn Fn(McpEvent) + Send + Sync>;

/// The production launch: a turn's own path (login-shell PATH, account environment).
pub fn claude_command(spec: &ContextSpec, launch: &Launch) -> CommandBuilder {
    let env = crate::session::account_env(spec.config_dir.as_deref(), &spec.runtime, &[]);
    if spec.runtime == "wsl" {
        let (program, argv) = wsl_invocation(spec, launch);
        return crate::process_util::spawn(program).args(argv).envs(env);
    }
    // An npm install is a `.cmd` shim on Windows, which a bare name does not find. Resolved each
    // time: the user may have just installed it.
    let program = if cfg!(windows) {
        crate::process_util::resolve_program("claude")
    } else {
        None
    }
    .unwrap_or_else(|| "claude".into());
    let command = crate::process_util::spawn(program)
        .args(launch.args())
        .envs(env);
    match launch {
        Launch::Version => command,
        Launch::Control(_) | Launch::Mcp(_) => command.current_dir(&spec.folder),
    }
}

/// `wsl.exe -- claude …` hands the line to a shell, which would read the server names of a
/// repository's `.mcp.json` as code. `--exec` with the shared script keeps every argument whole.
fn wsl_invocation(spec: &ContextSpec, launch: &Launch) -> (String, Vec<String>) {
    let (program, mut argv) = crate::session::claude_invocation(
        &spec.runtime,
        &spec.folder,
        Vec::new(),
        spec.distro.as_deref(),
    );
    argv.truncate(argv.len().saturating_sub(2)); // `-- claude`
    argv.extend(["--exec", "bash", "-lc", crate::wsl::WSL_EXEC, "_", "claude"].map(String::from));
    argv.extend(launch.args());
    (program, argv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distro_gets_every_argument_whole() {
        let spec = ContextSpec::new(
            "\\\\wsl.localhost\\Ubuntu\\home\\u\\api",
            "a",
            None,
            "wsl",
            None,
            true,
        );
        assert_eq!(spec.distro.as_deref(), Some("Ubuntu"));
        let settings = crate::mcp::files::launch_settings(&["$(touch x)".into()]);
        let (program, argv) = wsl_invocation(&spec, &Launch::Control(&settings));
        assert_eq!(program, "wsl.exe");
        assert!(!argv.contains(&"--".to_string()));
        let exec = argv.iter().position(|a| a == "--exec").unwrap();
        assert_eq!(argv[exec..exec + 3], ["--exec", "bash", "-lc"]);
        assert_eq!(argv[exec + 4..exec + 6], ["_", "claude"]);
        assert_eq!(argv.last(), Some(&settings));
    }

    #[test]
    fn no_argument_asks_the_model_anything() {
        let args = Launch::Control("{}").args();
        assert_eq!(
            args,
            [
                "-p",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--settings",
                "{}"
            ]
        );
    }
}
