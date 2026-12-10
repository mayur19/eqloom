//! Tiny argument parser shared by the binaries: positional words plus
//! `--key value` and bare `--flag` options.

use std::collections::BTreeMap;

pub struct Args {
    pub positional: Vec<String>,
    opts: BTreeMap<String, Option<String>>,
}

impl Args {
    /// `flags` lists options that take no value.
    pub fn parse(raw: impl Iterator<Item = String>, flags: &[&str]) -> Result<Args, String> {
        let mut positional = Vec::new();
        let mut opts = BTreeMap::new();
        let mut it = raw.peekable();
        while let Some(a) = it.next() {
            if let Some(key) = a.strip_prefix("--") {
                if flags.contains(&key) {
                    opts.insert(key.to_string(), None);
                } else {
                    let v = it.next().ok_or(format!("--{} needs a value", key))?;
                    opts.insert(key.to_string(), Some(v));
                }
            } else {
                positional.push(a);
            }
        }
        Ok(Args { positional, opts })
    }

    pub fn flag(&self, key: &str) -> bool {
        self.opts.contains_key(key)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.opts.get(key).and_then(|v| v.as_deref())
    }

    pub fn get_or<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.get(key).unwrap_or(default)
    }

    pub fn num<T: std::str::FromStr>(&self, key: &str, default: T) -> Result<T, String> {
        match self.get(key) {
            None => Ok(default),
            Some(v) => v.parse().map_err(|_| format!("--{}: `{}` is not a valid number", key, v)),
        }
    }
}

/// Peak resident memory of this process in MiB, if the platform tells us.
pub fn peak_rss_mib() -> Option<f64> {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                let kb: f64 = rest.trim().trim_end_matches("kB").trim().parse().ok()?;
                return Some(kb / 1024.0);
            }
        }
    }
    peak_rss_rusage()
}

#[cfg(unix)]
fn peak_rss_rusage() -> Option<f64> {
    // struct rusage on 64-bit unix: two timevals (4 words) then 14 longs;
    // ru_maxrss is word 4. Linux reports KiB, macOS reports bytes.
    extern "C" {
        fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32;
    }
    let mut buf = [0i64; 18];
    // SAFETY: buf is large enough for struct rusage on 64-bit unix.
    let rc = unsafe { getrusage(0, &mut buf) };
    if rc != 0 {
        return None;
    }
    let raw = buf[4] as f64;
    if cfg!(target_os = "macos") {
        Some(raw / (1024.0 * 1024.0))
    } else {
        Some(raw / 1024.0)
    }
}

#[cfg(not(unix))]
fn peak_rss_rusage() -> Option<f64> {
    None
}
