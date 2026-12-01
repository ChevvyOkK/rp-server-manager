use serde::Deserialize;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Deserialize)]
pub struct DbParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub database: String,
}

/// Database names go into command-line arguments, so keep them to a safe alphabet.
pub fn validate_db_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '-');
    if ok {
        Ok(())
    } else {
        Err(format!("invalid database name '{name}'"))
    }
}

fn base_args(p: &DbParams) -> Vec<String> {
    vec![format!("--host={}", p.host), format!("--port={}", p.port), format!("--user={}", p.user)]
}

/// The password is deliberately absent: it is passed through MYSQL_PWD so it
/// does not show up in the process list.
pub fn dump_args(p: &DbParams) -> Vec<String> {
    let mut a = base_args(p);
    a.extend(["--single-transaction".into(), "--routines".into(), p.database.clone()]);
    a
}

pub fn restore_args(p: &DbParams) -> Vec<String> {
    let mut a = base_args(p);
    a.push(p.database.clone());
    a
}

/// Converts days since 1970-01-01 to a civil date (Hinnant's algorithm), which
/// avoids pulling in a date crate just to name a file.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

pub fn backup_filename(database: &str, unix_secs: u64) -> String {
    let secs = unix_secs as i64;
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!(
        "{database}_{y:04}{m:02}{d:02}_{:02}{:02}{:02}.sql",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn command(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

pub fn run_backup(mysqldump: &str, p: &DbParams, out_dir: &Path) -> Result<PathBuf, String> {
    validate_db_name(&p.database)?;
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let path = out_dir.join(backup_filename(&p.database, now));
    let file = File::create(&path).map_err(|e| e.to_string())?;
    let out = command(mysqldump)
        .args(dump_args(p))
        .env("MYSQL_PWD", &p.password)
        .stdout(Stdio::from(file))
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| {
            let _ = std::fs::remove_file(&path);
            format!("cannot run {mysqldump}: {e}")
        })?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&path);
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(path)
}

pub fn run_restore(mysql: &str, p: &DbParams, dump: &Path) -> Result<(), String> {
    validate_db_name(&p.database)?;
    let file = File::open(dump).map_err(|e| format!("cannot open {}: {e}", dump.display()))?;
    let out = command(mysql)
        .args(restore_args(p))
        .env("MYSQL_PWD", &p.password)
        .stdin(Stdio::from(file))
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("cannot run {mysql}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> DbParams {
        DbParams {
            host: "127.0.0.1".into(),
            port: 3306,
            user: "root".into(),
            password: "secret".into(),
            database: "rp".into(),
        }
    }

    #[test]
    fn db_name_validation() {
        assert!(validate_db_name("rp_server-1").is_ok());
        let too_long = "a".repeat(65);
        for bad in ["", "a b", "x;drop", "../etc", too_long.as_str()] {
            assert!(validate_db_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn dump_args_never_contain_password() {
        let args = dump_args(&params());
        assert!(args.iter().all(|a| !a.contains("secret")));
        assert_eq!(args.last().unwrap(), "rp");
        assert!(args.contains(&"--single-transaction".to_string()));
    }

    #[test]
    fn restore_args_target_database() {
        assert_eq!(
            restore_args(&params()),
            vec!["--host=127.0.0.1", "--port=3306", "--user=root", "rp"]
        );
    }

    #[test]
    fn filename_from_unix_epoch() {
        assert_eq!(backup_filename("rp", 0), "rp_19700101_000000.sql");
    }

    #[test]
    fn filename_handles_leap_day() {
        // 2024-02-29 12:34:56 UTC
        assert_eq!(backup_filename("rp", 1_709_210_096), "rp_20240229_123456.sql");
    }

    #[test]
    fn missing_binary_gives_readable_error() {
        let dir = std::env::temp_dir().join("rpsm-test-backup");
        let err = run_backup("definitely-not-mysqldump", &params(), &dir).unwrap_err();
        assert!(err.contains("cannot run"));
    }

    #[test]
    fn restore_of_missing_file_fails() {
        let err = run_restore("mysql", &params(), Path::new("no-such-dump.sql")).unwrap_err();
        assert!(err.contains("cannot open"));
    }
}
