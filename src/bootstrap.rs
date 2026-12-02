use anyhow::{Context, Result};
use std::io::{BufRead, IsTerminal, Write};
use std::process::Command;

const DETERMINATE_INSTALLER: &str = "https://install.determinate.systems/nix";
const OFFICIAL_INSTALLER: &str = "https://nixos.org/nix/install";
const BOOTSTRAP_ENV: &str = "BUILDS_NO_BOOTSTRAP";

/// Guard called before any command that needs nix. If nix is missing, prompt
/// the user to install it. Returns Ok even if the user declines — the command
/// itself will then fail with its own error.
pub fn ensure_nix() -> Result<()> {
    if std::env::var_os(BOOTSTRAP_ENV).is_some() {
        return Ok(());
    }
    if nix_present() {
        return Ok(());
    }

    eprintln!("builds: `nix` is not on PATH.");
    eprintln!();
    offer_nix_install(false)?;
    eprintln!();
    Ok(())
}

pub fn nix_present() -> bool {
    Command::new("nix")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn offer_nix_install(auto: bool) -> Result<()> {
    if !has_cmd("curl") {
        println!("              `curl` is required to install nix. Install curl first.");
        return Ok(());
    }
    if !has_cmd("sh") {
        println!("              `sh` not available — can't run the installer.");
        return Ok(());
    }

    println!("              builds requires Nix. Install options:");
    println!(
        "                [1] Determinate Systems installer (recommended, flakes on by default)"
    );
    println!("                [2] Official NixOS installer");
    println!("                [n] Skip and install manually later");
    println!();

    let choice = if auto {
        println!("              --fix: choosing [1] Determinate installer");
        "1".to_string()
    } else if !std::io::stdin().is_terminal() {
        println!(
            "              (non-interactive; skipping. Run `builds doctor --fix` to install.)"
        );
        return Ok(());
    } else {
        prompt("              Choice [1/2/n]: ")?
    };

    let trimmed = choice.trim().to_ascii_lowercase();
    match trimmed.as_str() {
        "1" | "" => run_installer(DETERMINATE_INSTALLER, &["install"]),
        "2" => run_installer(OFFICIAL_INSTALLER, &["--daemon"]),
        _ => {
            println!();
            println!("              skipped. Install nix later, then rerun `builds`.");
            Ok(())
        }
    }
}

fn run_installer(url: &str, args: &[&str]) -> Result<()> {
    println!(
        "              → curl -fsSL {url} | sh -s -- {}",
        args.join(" ")
    );
    println!("              (the installer will prompt for sudo)");
    println!();

    let curl = Command::new("curl")
        .args(["-fsSL", url])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .context("spawning curl")?;
    let curl_stdout = curl.stdout.context("no stdout from curl")?;

    let mut sh = Command::new("sh");
    sh.arg("-s").arg("--").args(args).stdin(curl_stdout);
    let status = sh.status().context("spawning sh")?;
    if !status.success() {
        anyhow::bail!("installer exited with status {status}");
    }
    println!();
    println!("              ✓ nix installer finished. You may need to open a new shell");
    println!("                (or `source /etc/profile.d/nix.sh`) for `nix` to be on PATH.");
    Ok(())
}

fn prompt(message: &str) -> Result<String> {
    print!("{message}");
    std::io::stdout().flush().ok();
    let stdin = std::io::stdin();
    let mut line = String::new();
    stdin.lock().read_line(&mut line)?;
    Ok(line)
}

fn has_cmd(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
