use anyhow::Result;
use std::path::PathBuf;

pub fn cache_dir() -> Result<PathBuf> {
    let base = dirs::cache_dir().ok_or_else(|| anyhow::anyhow!("no cache dir on this platform"))?;
    let p = base.join("builds");
    std::fs::create_dir_all(&p)?;
    Ok(p)
}

pub fn read(key: &str) -> Option<String> {
    let dir = cache_dir().ok()?;
    std::fs::read_to_string(dir.join(key)).ok()
}

pub fn write(key: &str, value: &str) -> Result<()> {
    let dir = cache_dir()?;
    std::fs::write(dir.join(key), value)?;
    Ok(())
}
