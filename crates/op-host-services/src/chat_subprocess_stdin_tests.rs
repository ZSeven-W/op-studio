use super::*;

const PROMPT: &str = "first line\nsecond \"line\" & more";

/// Stand-in `kimi` whose help lists `help`. On Windows it is a real `.cmd`
/// file, like the shim npm installs.
struct KimiStub {
    dir: std::path::PathBuf,
    binary: String,
    args: Vec<String>,
}

impl KimiStub {
    fn new(name: &str, help: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("openpencil-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let (binary, args) = if cfg!(windows) {
            let shim = dir.join("kimi.cmd");
            std::fs::write(&shim, format!("@echo off\r\necho {help}\r\n")).expect("write shim");
            (shim.to_string_lossy().into_owned(), Vec::new())
        } else {
            let script = dir.join("kimi");
            std::fs::write(&script, format!("echo '{help}'\n")).expect("write script");
            (
                "/bin/sh".into(),
                vec![script.to_string_lossy().into_owned()],
            )
        };
        Self { dir, binary, args }
    }

    /// The prompt mode, plus the arguments it added.
    fn pick(&self, prompt: &str) -> (Result<PromptMode, CliProbeError>, Vec<String>) {
        let mut args = self.args.clone();
        let mode = prompt_mode(
            Some(CliName::Kimi),
            PromptMode::FlagArg("-p"),
            &self.binary,
            &mut args,
            prompt,
        );
        (mode, args.split_off(self.args.len()))
    }
}

impl Drop for KimiStub {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn upgrade_kimi() -> CliProbeError {
    CliProbeError::StdinUnsupported {
        provider: "Kimi Code",
        install_command: install_command(AgentProvider::Kimi),
    }
}

#[test]
fn kimi_prompt_goes_on_stdin_when_the_cli_reads_it() {
    let kimi = KimiStub::new(
        "kimi-stdin",
        "--stdin  Read the prompt from standard input.",
    );
    let (mode, added) = kimi.pick(PROMPT);
    assert_eq!(mode, Ok(PromptMode::Stdin));
    assert_eq!(added, ["-p", "--stdin"]);
}

#[test]
fn kimi_prompt_stays_in_argv_for_older_versions() {
    let kimi = KimiStub::new("kimi-argv", "-p, --prompt  Run one prompt.");
    let (mode, added) = kimi.pick("one line");
    assert_eq!(mode, Ok(PromptMode::FlagArg("-p")));
    assert!(added.is_empty(), "got {added:?}");
}

#[test]
fn kimi_long_or_multi_line_prompt_never_reaches_an_older_batch_shim() {
    let mut kimi = KimiStub::new("kimi-batch", "-p, --prompt  Run one prompt.");
    kimi.binary = kimi.dir.join("kimi.cmd").to_string_lossy().into_owned();
    for prompt in [PROMPT, &"x".repeat(9_000)] {
        assert_eq!(kimi.pick(prompt).0, Err(upgrade_kimi()));
    }
    assert_eq!(kimi.pick("one line").0, Ok(PromptMode::FlagArg("-p")));
}

#[test]
fn only_windows_limits_the_prompt_length_of_an_executable() {
    let mut kimi = KimiStub::new("kimi-exe", "-p, --prompt  Run one prompt.");
    kimi.binary = kimi.dir.join("kimi.exe").to_string_lossy().into_owned();
    let expected = if cfg!(windows) {
        Err(upgrade_kimi())
    } else {
        Ok(PromptMode::FlagArg("-p"))
    };
    // Fits on its own, but not with the executable and the flags.
    let prompt = "x".repeat(MAX_WINDOWS_COMMAND_LINE - 1);
    assert_eq!(kimi.pick(&prompt).0, expected);
    assert_eq!(kimi.pick(PROMPT).0, Ok(PromptMode::FlagArg("-p")));
}

#[test]
fn command_line_limit_counts_flags_and_escaping() {
    let long_flag = ["x".repeat(8_000)];
    assert!(!fits_in_argv("kimi.cmd", &long_flag, "one line"));
    for escaped in ["\"", "\\", "%"] {
        assert!(!fits_in_argv("kimi.cmd", &[], &escaped.repeat(4_000)));
    }
    assert!(fits_in_argv("kimi.cmd", &[], &"x".repeat(4_000)));
}
