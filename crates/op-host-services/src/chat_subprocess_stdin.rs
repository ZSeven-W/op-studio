//! Picks stdin or argv for CLIs that read the prompt from stdin only in newer
//! versions: DeepSeek Harness (0.1.6) and Kimi Code (2.11.0).

use std::path::Path;
use std::time::Duration;

use op_ai::agent_settings_state::AgentProvider;
use op_ai::chat_provider::CliName;

use crate::chat_subprocess::PromptMode;
use crate::cli_probe_error::CliProbeError;
use crate::cli_probe_support::{bounded_cli_output, BoundedProbe};
use crate::provider_probe::install_command;

/// Wall clock for the `--help` check that runs before each turn.
const HELP_TIMEOUT: Duration = Duration::from_secs(10);

/// `CreateProcess` limit for a whole command line, in UTF-16 units.
const MAX_WINDOWS_COMMAND_LINE: usize = 32_767;

/// `cmd.exe` limit for the command line of a batch file.
const MAX_BATCH_COMMAND_LINE: usize = 8_191;

/// Room for what is added around the arguments: the prompt flag, the
/// `cmd.exe` or PowerShell launcher, the terminating NUL, and the runtime and
/// script paths that an npm shim expands.
const LAUNCHER_RESERVE: usize = 1_024;

/// Pick how this turn's prompt reaches the CLI, or fail when it cannot.
/// `fallback` is the CLI's argv mode; other CLIs always keep it.
///
/// Asked on every turn rather than cached, so updating the CLI takes effect
/// without a restart. It reads the help, not `--version`, because the `dsh`
/// headless profile is a separate package that can be newer than `dsh`.
pub(crate) fn prompt_mode(
    cli: Option<CliName>,
    fallback: PromptMode,
    binary: &str,
    args: &mut Vec<String>,
    prompt: &str,
) -> Result<PromptMode, CliProbeError> {
    let (cli, provider, marker, stdin_args): (_, _, _, &[&str]) = match cli {
        Some(cli @ CliName::Dsh) => (cli, AgentProvider::DeepSeekHarness, "stdin", &[]),
        // Older versions take `--stdin` as the prompt text itself.
        Some(cli @ CliName::Kimi) => (cli, AgentProvider::Kimi, "--stdin", &["-p", "--stdin"]),
        _ => return Ok(fallback),
    };
    if help_mentions(cli, binary, args, marker) {
        args.extend(stdin_args.iter().map(|arg| arg.to_string()));
        return Ok(PromptMode::Stdin);
    }
    if !fits_in_argv(binary, args, prompt) {
        return Err(CliProbeError::StdinUnsupported {
            provider: cli.label(),
            install_command: install_command(provider),
        });
    }
    Ok(fallback)
}

fn help_mentions(cli: CliName, binary: &str, args: &[String], marker: &str) -> bool {
    let mut help_args: Vec<&str> = args.iter().map(String::as_str).collect();
    help_args.push("--help");
    match bounded_cli_output(cli, Path::new(binary), &help_args, HELP_TIMEOUT) {
        BoundedProbe::Completed(output) => {
            output.status.success() && String::from_utf8_lossy(&output.stdout).contains(marker)
        }
        BoundedProbe::TimedOut { .. } | BoundedProbe::Failed => false,
    }
}

/// Whether the whole command line stays within the Windows limits. npm
/// installs CLIs as `.cmd` shims there, and Rust refuses to pass a batch file
/// an argument that contains a line break.
fn fits_in_argv(binary: &str, args: &[String], prompt: &str) -> bool {
    let is_batch_file = Path::new(binary)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"));
    let limit = if is_batch_file {
        MAX_BATCH_COMMAND_LINE
    } else if cfg!(windows) {
        MAX_WINDOWS_COMMAND_LINE
    } else {
        return true;
    };
    let args_len: usize = args.iter().map(|arg| max_quoted_len(arg)).sum();
    let line_len = LAUNCHER_RESERVE + max_quoted_len(binary) + args_len + max_quoted_len(prompt);
    let has_line_break = prompt.contains(['\r', '\n']);
    line_len <= limit && !(is_batch_file && has_line_break)
}

/// Upper bound, in UTF-16 units, for one argument once Rust quotes it: a
/// space and two quotes around it, `"` and `\` doubled, and `%` written as
/// `%%cd:~,%` for batch files.
fn max_quoted_len(arg: &str) -> usize {
    let escaped = arg.chars().map(|c| match c {
        '"' | '\\' => 2,
        '%' => 8,
        _ => c.len_utf16(),
    });
    escaped.sum::<usize>() + 3
}

#[cfg(test)]
#[path = "chat_subprocess_stdin_tests.rs"]
mod tests;
