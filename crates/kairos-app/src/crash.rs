use std::backtrace::Backtrace;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static CRASH_CONTEXT: OnceLock<Mutex<CrashContext>> = OnceLock::new();

#[derive(Clone, Debug, Default)]
pub struct CrashContext {
    pub screen: String,
    pub mode: String,
    pub frame: u32,
}

fn context_cell() -> &'static Mutex<CrashContext> {
    CRASH_CONTEXT.get_or_init(|| Mutex::new(CrashContext::default()))
}

pub fn update_crash_context(screen: impl Into<String>, mode: impl Into<String>, frame: u32) {
    if let Ok(mut guard) = context_cell().lock() {
        guard.screen = screen.into();
        guard.mode = mode.into();
        guard.frame = frame;
    }
}

/// Formats a sanitized crash report containing engine version, OS/arch, timestamp,
/// last simulation context, panic location/payload, and stack backtrace.
/// No environment variables, credentials, tokens, or personal data are collected.
pub fn format_crash_report(
    message: &str,
    location: Option<(&str, u32, u32)>,
    ctx: &CrashContext,
    backtrace_text: &str,
) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let loc_str = location
        .map(|(file, line, col)| format!("{file}:{line}:{col}"))
        .unwrap_or_else(|| "unknown".to_owned());

    format!(
        "=== KAIROS CRASH REPORT ===\n\
         timestamp_unix: {ts}\n\
         engine_version: {}\n\
         os: {} ({})\n\
         screen: {}\n\
         mode: {}\n\
         frame: {}\n\
         location: {loc_str}\n\
         panic: {message}\n\
         \n\
         backtrace:\n\
         {backtrace_text}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        if ctx.screen.is_empty() { "unknown" } else { &ctx.screen },
        if ctx.mode.is_empty() { "unknown" } else { &ctx.mode },
        ctx.frame,
    )
}

pub fn write_crash_log(logs_dir: &Path, report: &str) -> std::io::Result<PathBuf> {
    fs::create_dir_all(logs_dir)?;
    let path = logs_dir.join("crash.log");
    let mut f = OpenOptions::new().create(true).append(true).open(&path)?;
    f.write_all(report.as_bytes())?;
    Ok(path)
}

/// Installs a global panic hook that records structured diagnostics to `logs/crash.log`
/// and prints a clean user-facing report notice to stderr.
pub fn install_crash_hook(logs_dir: PathBuf) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic payload".to_owned()
        };
        let loc = info
            .location()
            .map(|l| (l.file(), l.line(), l.column()));
        let ctx = context_cell()
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        let bt = Backtrace::force_capture().to_string();
        let report = format_crash_report(&msg, loc, &ctx, &bt);
        match write_crash_log(&logs_dir, &report) {
            Ok(path) => {
                eprintln!(
                    "\n[KAIROS] Unexpected error caught. A crash report (without personal data) was saved to '{}'. Please attach it at https://github.com/matheusjustino-08/Kairos/issues\n",
                    path.display()
                );
            }
            Err(err) => {
                eprintln!("\n[KAIROS] Unexpected error caught (could not write crash.log: {err}).\n");
            }
        }
        default_hook(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_report_formats_sanitized_fields_and_writes_crash_log() {
        let dir = std::env::temp_dir().join(format!(
            "kairos_crash_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let ctx = CrashContext {
            screen: "InMatch".to_owned(),
            mode: "CpuVersus".to_owned(),
            frame: 420,
        };
        let report = format_crash_report(
            "simulated assertion failure",
            Some(("crates/kairos-app/src/main.rs", 123, 5)),
            &ctx,
            "0: kairos_app::main",
        );
        assert!(report.contains("engine_version:"));
        assert!(report.contains("screen: InMatch"));
        assert!(report.contains("mode: CpuVersus"));
        assert!(report.contains("frame: 420"));
        assert!(report.contains("simulated assertion failure"));
        assert!(!report.contains("PASSWORD"));
        assert!(!report.contains("TOKEN"));

        let path = write_crash_log(&dir, &report).expect("write crash log");
        let saved = fs::read_to_string(&path).expect("read crash log");
        assert!(saved.contains("KAIROS CRASH REPORT"));
        let _ = fs::remove_dir_all(&dir);
    }
}
