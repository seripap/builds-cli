use std::path::{Path, PathBuf};
use std::process::Command;

pub const USER_BUNDLE: &str = "cacert.pem";
pub const MOZILLA_BUNDLE_URL: &str = "https://curl.se/ca/cacert.pem";

pub fn user_bundle_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("builds").join(USER_BUNDLE))
}

const SYSTEM_CERT_PATHS: &[&str] = &[
    "/etc/ssl/cert.pem",
    "/etc/ssl/certs/ca-certificates.crt",
    "/nix/var/nix/profiles/default/etc/ssl/certs/ca-bundle.crt",
];

pub fn resolved_cert_file() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("NIX_SSL_CERT_FILE") {
        return Some(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("SSL_CERT_FILE") {
        return Some(PathBuf::from(v));
    }
    if let Some(p) = user_bundle_path() {
        if p.exists() {
            return Some(p);
        }
    }
    SYSTEM_CERT_PATHS
        .iter()
        .map(Path::new)
        .find(|p| p.exists())
        .map(|p| p.to_path_buf())
}

pub fn command() -> Command {
    let mut c = Command::new("nix");
    c.args(["--extra-experimental-features", "nix-command flakes"]);
    if std::env::var_os("NIX_SSL_CERT_FILE").is_none()
        && std::env::var_os("SSL_CERT_FILE").is_none()
    {
        if let Some(path) = resolved_cert_file() {
            c.env("NIX_SSL_CERT_FILE", path);
        }
    }
    c
}

/// Flake reference for the current project. We use `path:<dir>` so nix doesn't
/// refuse to read an untracked `flake.nix` when the project lives inside a git repo.
pub fn local_flake_ref(dir: &std::path::Path) -> String {
    format!("path:{}", dir.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_bundle_path_lives_under_builds() {
        let p = user_bundle_path().unwrap();
        assert!(p.to_string_lossy().contains("builds"));
        assert!(p.to_string_lossy().ends_with(USER_BUNDLE));
    }
}
