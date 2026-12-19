//! Opt-in newline-delimited progress on stdout. Diagnostics stay on stderr.
use std::io::{self, Write};
pub fn emit(phase: &str, label: &str, done: usize, total: usize) {
    if let Ok(id) = std::env::var("BOTCUT_JOB") {
        let event =
            serde_json::json!({"job":id,"phase":phase,"label":label,"done":done,"total":total});
        let _ = writeln!(io::stdout().lock(), "{event}");
    }
}
pub fn stage(label: &str) {
    emit("working", label, 0, 0)
}
// The parent serializes cancellation against this one-way publication gate.
// A closed parent pipe never grants permission to publish.
pub fn publish(label: &str) -> Result<(), String> {
    if std::env::var_os("BOTCUT_JOB").is_some() {
        emit("publishing", label, 0, 0);
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        io::stdin()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if line.trim() != "authorize" {
            return Err("Canceled before saving".into());
        }
    }
    Ok(())
}

/// A receipt is generated only once the project rename succeeded.
pub fn stored(path: &std::path::Path) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    if std::env::var_os("BOTCUT_JOB").is_some() {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        emit("stored", &format!("{:x}", Sha256::digest(bytes)), 0, 0);
    }
    Ok(())
}
