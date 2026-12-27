//! Reads a recording of a run, as a program built with `--record` writes it.

use std::collections::HashMap;
use std::path::Path;

pub struct Recording {
    pub path: String,
    /// What the program had from C, a line each: `sensor range_ahead() -> m?`.
    pub head: Vec<String>,
    /// Every reading of a sensor that is asked without values: how many seconds
    /// into the run it came, how old its driver called it then, and its numbers,
    /// or `None` for no reading.
    pub readings: HashMap<String, Vec<(f64, f64, Option<Vec<String>>)>>,
    /// What the run was started with: the name of a setting and its value.
    pub settings: Vec<(String, String)>,
}

pub const FIRST: &str = "dyno recording 1";

pub fn read(path: &str) -> Result<Recording, String> {
    let text = std::fs::read(Path::new(path)).map_err(|e| format!("can't read the recording {path}: {e}"))?;
    let text = String::from_utf8_lossy(&text);
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(FIRST) {
        return Err(format!("{path} is not a recording that this dyno can read. One is made with `dyno run file.dy hw.c --record`"));
    }
    let mut r = Recording { path: path.to_string(), head: vec![], readings: HashMap::new(), settings: vec![] };
    let mut maybe: HashMap<String, bool> = HashMap::new();
    let (mut now, mut ago) = (0.0, 0.0);
    for line in lines {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("program" | "sensor" | "motor" | "extern") => {
                let line = line.trim_end();
                if let Some(rest) = line.strip_prefix("sensor ") {
                    maybe.insert(rest.split('(').next().unwrap_or("").to_string(), line.ends_with('?'));
                }
                r.head.push(line.to_string());
            }
            Some("setting") => {
                if let Some((name, value)) = line.strip_prefix("setting ").and_then(|l| l.split_once(' ')) {
                    r.settings.push((name.to_string(), value.trim_end_matches(['\r', '\n']).to_string()));
                }
            }
            Some("t") => now = words.next().and_then(|w| w.parse::<i64>().ok()).unwrap_or(0) as f64 * 1e-9,
            Some("age") => ago = words.next().and_then(|w| w.parse::<f64>().ok()).filter(|a| *a > 0.0).unwrap_or(0.0),
            Some("s") => {
                let old = std::mem::take(&mut ago);
                let (Some(name), Some("=")) = (words.next(), words.next()) else { continue }; // one that is asked with values
                let mut rest: Vec<String> = words.map(str::to_string).collect();
                let reading = match maybe.get(name) {
                    Some(true) if rest.first().map(String::as_str) == Some("1") => Some(rest.split_off(1)),
                    Some(true) => None,
                    _ => Some(rest),
                };
                r.readings.entry(name.to_string()).or_default().push((now, old, reading));
            }
            _ => {}
        }
    }
    Ok(r)
}

/// A function from C that the recording has in one way and the program in
/// another. Then the numbers would mean something else.
pub fn clash<'a>(then: &'a [String], now: &'a [String]) -> Option<(&'a str, &'a str)> {
    let name = |l: &str| l.split('(').next().unwrap_or("").to_string();
    then.iter().find_map(|t| now.iter().find(|n| name(n) == name(t) && n.as_str() != t.as_str()).map(|n| (t.as_str(), n.as_str())))
}
