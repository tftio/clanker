//! Droid integration against the shipped config, without provider access.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::{Command, Output};

use serde::Deserialize;
use tempfile::TempDir;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const ROOT_VARIABLES: [&str; 2] = ["FACTORY_HOME_OVERRIDE", "FACTORY_SESSIONS_HOME"];
const STUB: &str = r#"#!/bin/sh
printf 'HOME=%s\n' "$HOME"
printf 'FACTORY_HOME_OVERRIDE=%s\n' "$FACTORY_HOME_OVERRIDE"
printf 'FACTORY_SESSIONS_HOME=%s\n' "$FACTORY_SESSIONS_HOME"
printf 'FACTORY_API_KEY=%s\n' "${FACTORY_API_KEY:-}"
printf 'UNGRANTED=%s\n' "${UNGRANTED:-}"
printf 'HARNESS=%s\n' "$CLANKER_SESSION_HARNESS"
printf 'ARGS='
printf '%s|' "$@"
printf '\n'
if [ "${1:-}" = "--append-system-prompt-file" ]; then
    /bin/cat "$2"
fi
"#;

struct Sandbox {
    temp: TempDir,
}

impl Sandbox {
    fn new() -> TestResult<Self> {
        let temp = TempDir::new()?;
        let root = temp.path();
        fs::write(
            root.join("config.toml"),
            include_str!("../config/config.toml"),
        )?;
        for context in ["personal", "work"] {
            fs::create_dir_all(root.join(".config/droid").join(context))?;
        }
        let bundle = root.join(".local/prompter");
        fs::create_dir_all(bundle.join("library/families/claude"))?;
        fs::write(
            bundle.join("config.toml"),
            "[core.base]\ndepends_on = [\"base.md\"]\n[domain.eng]\ndepends_on = []\n",
        )?;
        fs::write(bundle.join("library/base.md"), "NEUTRAL DROID PROMPT\n")?;
        fs::write(
            bundle.join("library/families/claude/base.md"),
            "CLAUDE DROID PROMPT\n",
        )?;
        let bin = root.join(".local/share/clanker/shims");
        fs::create_dir_all(&bin)?;
        let stub = bin.join("droid");
        fs::write(&stub, STUB)?;
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))?;
        symlink(env!("CARGO_BIN_EXE_clanker"), bin.join("droid-launch"))?;
        Ok(Self { temp })
    }

    fn command(&self) -> Command {
        self.configure(Command::new(env!("CARGO_BIN_EXE_clanker")))
    }

    fn configure(&self, mut command: Command) -> Command {
        command
            .env_clear()
            .env("HOME", self.temp.path())
            .env("PATH", "/usr/bin:/bin")
            .env("CLANKER_CONFIG", self.temp.path().join("config.toml"))
            .env("CLANKER_CONTEXT", "personal")
            .env("FACTORY_HOME_OVERRIDE", "/inherited-home")
            .env("FACTORY_SESSIONS_HOME", "/inherited-sessions")
            .current_dir(self.temp.path());
        command
    }

    fn root(&self, context: &str) -> PathBuf {
        self.temp.path().join(".config/droid").join(context)
    }

    fn overlay(&self, text: &str) -> TestResult {
        fs::write(self.temp.path().join("local.toml"), text)?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
struct EnvironmentValue {
    value: String,
}

#[derive(Deserialize)]
struct Plan {
    harness: String,
    family: String,
    args: Vec<String>,
    environment: BTreeMap<String, EnvironmentValue>,
    prompt: String,
}

fn successful_text(output: &Output) -> TestResult<String> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout.clone())?)
}

#[test]
fn dry_run_selects_context_roots_and_composes_a_prompt_without_writing_files() -> TestResult {
    let sandbox = Sandbox::new()?;
    for context in ["personal", "work"] {
        let output = sandbox
            .command()
            .args(["--json", "droid", "--context", context, "--dry-run"])
            .output()?;
        let plan: Envelope<Plan> = serde_json::from_str(&successful_text(&output)?)?;
        assert_eq!(plan.data.harness, "droid");
        assert_eq!(plan.data.family, "claude");
        assert_eq!(plan.data.prompt, "CLAUDE DROID PROMPT\n");
        assert_eq!(
            plan.data.args,
            [
                "--append-system-prompt-file".to_owned(),
                sandbox
                    .temp
                    .path()
                    .join(".cache/clanker/prompts/dry-run-prompt.md")
                    .display()
                    .to_string(),
            ]
        );
        for variable in ROOT_VARIABLES {
            assert_eq!(
                plan.data
                    .environment
                    .get(variable)
                    .ok_or("missing Droid root")?
                    .value,
                sandbox.root(context).display().to_string()
            );
        }
    }
    assert!(!sandbox.temp.path().join(".cache").exists());
    Ok(())
}

#[test]
fn launch_injects_a_readable_file_and_preserves_native_headless_arguments() -> TestResult {
    let sandbox = Sandbox::new()?;
    let output = sandbox
        .command()
        .env("FACTORY_API_KEY", "synthetic-test-value")
        .env("UNGRANTED", "synthetic-ungranted-value")
        .args([
            "droid",
            "--context",
            "work",
            "--",
            "exec",
            "--model",
            "gpt-6.1-sol",
            "--auto",
            "medium",
            "task with spaces",
        ])
        .output()?;
    let text = successful_text(&output)?;
    assert!(text.contains("CLAUDE DROID PROMPT\n"), "{text}");
    assert!(text.contains("|exec|--model|gpt-6.1-sol|--auto|medium|task with spaces|\n"));
    assert!(text.contains("HARNESS=droid\n"));
    assert!(text.contains("FACTORY_API_KEY=\n"));
    assert!(text.contains("UNGRANTED=\n"));
    assert!(text.contains(&format!("HOME={}\n", sandbox.temp.path().display())));
    for variable in ROOT_VARIABLES {
        assert!(text.contains(&format!("{variable}={}\n", sandbox.root("work").display())));
    }
    Ok(())
}

#[test]
fn an_explicit_domain_grant_passes_the_factory_api_key() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.overlay("[domain.eng]\ncredentials = [\"FACTORY_API_KEY\"]\n")?;
    let output = sandbox
        .command()
        .env("FACTORY_API_KEY", "synthetic-test-value")
        .args(["droid"])
        .output()?;
    assert!(successful_text(&output)?.contains("FACTORY_API_KEY=synthetic-test-value\n"));
    Ok(())
}

#[test]
fn a_missing_context_root_fails_without_creating_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    let missing = sandbox.root("work");
    fs::remove_dir(&missing)?;
    let output = sandbox
        .command()
        .args(["droid", "--context", "work"])
        .output()?;
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("config directory"), "{error}");
    assert!(error.contains(&missing.display().to_string()), "{error}");
    assert!(!missing.exists());
    Ok(())
}

#[test]
fn a_missing_prompt_bundle_fails_unless_explicitly_disabled() -> TestResult {
    let sandbox = Sandbox::new()?;
    fs::remove_file(sandbox.temp.path().join(".local/prompter/config.toml"))?;
    let output = sandbox.command().args(["droid"]).output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("prompter unavailable"));
    let output = sandbox
        .command()
        .args(["droid", "--no-prompt", "--", "--help"])
        .output()?;
    let text = successful_text(&output)?;
    assert!(text.contains("ARGS=--help|\n"));
    assert!(!text.contains("DROID PROMPT"));
    Ok(())
}

#[test]
fn exec_overrides_both_inherited_roots_and_omits_both_when_missing() -> TestResult {
    let sandbox = Sandbox::new()?;
    for context in ["personal", "work"] {
        let output = sandbox
            .command()
            .args(["exec", "--context", context, "--", "/usr/bin/env"])
            .output()?;
        let text = successful_text(&output)?;
        for variable in ROOT_VARIABLES {
            assert!(text.contains(&format!("{variable}={}\n", sandbox.root(context).display())));
        }
        assert!(!text.contains("/inherited-"));
        assert!(!text.contains("CLANKER_SESSION="));
    }
    fs::remove_dir(sandbox.root("work"))?;
    let mut command = sandbox.command();
    for variable in ROOT_VARIABLES {
        command.env_remove(variable);
    }
    let output = command
        .args(["exec", "--context", "work", "--", "/usr/bin/env"])
        .output()?;
    let text = successful_text(&output)?;
    for variable in ROOT_VARIABLES {
        assert!(!text.contains(&format!("{variable}=")));
    }
    assert!(String::from_utf8_lossy(&output.stderr).contains("skipping harness `droid`"));
    Ok(())
}

#[test]
fn providers_require_their_own_roots_and_export_them_when_present() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.overlay("[provider.zai]\n")?;
    let output = sandbox
        .command()
        .args(["droid", "--provider", "zai", "--dry-run"])
        .output()?;
    assert!(!output.status.success());
    let root = sandbox.temp.path().join(".config/droid-zai/personal");
    assert!(!root.exists());
    assert!(String::from_utf8_lossy(&output.stderr).contains("droid-zai/personal"));
    fs::create_dir_all(&root)?;
    let output = sandbox
        .command()
        .args(["droid", "--provider", "zai"])
        .output()?;
    let text = successful_text(&output)?;
    for variable in ROOT_VARIABLES {
        assert!(text.contains(&format!("{variable}={}\n", root.display())));
    }
    let output = sandbox
        .command()
        .args([
            "config",
            "dirs",
            "--context",
            "personal",
            "--provider",
            "zai",
        ])
        .output()?;
    let text = successful_text(&output)?;
    for variable in ROOT_VARIABLES {
        assert!(text.contains(&format!(
            "droid\tpersonal\tzai\t{variable}\t{}\ttrue",
            root.display()
        )));
    }
    Ok(())
}

#[test]
fn symlink_mode_preserves_arguments_and_exports_context_roots_without_a_prompt() -> TestResult {
    let sandbox = Sandbox::new()?;
    let launcher = sandbox
        .temp
        .path()
        .join(".local/share/clanker/shims/droid-launch");
    let output = sandbox
        .configure(Command::new(launcher))
        .args(["exec", "--help"])
        .output()?;
    let text = successful_text(&output)?;
    assert!(text.contains("ARGS=exec|--help|\n"));
    assert!(!text.contains("DROID PROMPT"));
    for variable in ROOT_VARIABLES {
        assert!(text.contains(&format!(
            "{variable}={}\n",
            sandbox.root("personal").display()
        )));
    }
    Ok(())
}
