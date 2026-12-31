use super::{die, S};
use crate::backlog::Fail;
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write;
use std::path::Path;

pub const MAX_ATTEMPTS: u64 = 3;
pub const FINDING_SECTIONS: &str = "outcome decisions alternatives changes reach-and-reuse rubrics-triggered modes-and-states order testing risks out-of-scope";

/// One field of a JSONL line; `Null` when the line is not a JSON object or lacks the key.
fn field(line: &str, key: &str) -> Value {
    let mut de = serde_json::Deserializer::from_str(line);
    match de.deserialize_map(Pick(key)) {
        Ok(v) if de.end().is_ok() => v,
        _ => Value::Null,
    }
}

/// Reads one key of an object and skips the rest: a run reads tens of thousands of journal lines.
struct Pick<'k>(&'k str);

impl<'de> Visitor<'de> for Pick<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Value, A::Error> {
        let mut out = Value::Null;
        while let Some(hit) = m.next_key_seed(IsKey(self.0))? {
            if hit {
                out = m.next_value()?;
            } else {
                m.next_value::<IgnoredAny>()?;
            }
        }
        Ok(out)
    }
}

struct IsKey<'k>(&'k str);

impl<'de> DeserializeSeed<'de> for IsKey<'_> {
    type Value = bool;

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<bool, D::Error> {
        d.deserialize_str(self)
    }
}

impl Visitor<'_> for IsKey<'_> {
    type Value = bool;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a key")
    }

    fn visit_str<E>(self, s: &str) -> Result<bool, E> {
        Ok(s == self.0)
    }
}

/// False when `line` cannot hold the string `v`, without a parse. A `v` that JSON may escape always passes.
pub fn may_hold(line: &str, v: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_. ".contains(&b);
    !v.bytes().all(plain) || line.contains(v)
}

/// A string field of a JSONL line, empty when absent or not a string.
pub fn get(line: &str, key: &str) -> String {
    field(line, key).as_str().unwrap_or_default().to_string()
}

/// A number field of a JSONL line, 0 when absent.
pub fn num(line: &str, key: &str) -> u64 {
    field(line, key).as_u64().unwrap_or(0)
}

pub fn deps_csv(line: &str) -> String {
    match field(line, "depends_on") {
        Value::Array(v) => v
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    }
}

/// One JSONL line from ordered key and value pairs.
pub fn line(pairs: &[(&str, Value)]) -> String {
    let m: Map<String, Value> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect();
    Value::Object(m).to_string()
}

#[allow(clippy::too_many_arguments)]
pub fn entry_json(
    id: &str,
    order: u64,
    status: &str,
    reason: &str,
    deps: &str,
    attempts: u64,
    debugged: u64,
    note: &str,
) -> String {
    let deps: Vec<&str> = deps
        .split(',')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .collect();
    line(&[
        ("id", json!(id)),
        ("order", json!(order)),
        ("status", json!(status)),
        ("reason", json!(reason)),
        ("depends_on", json!(deps)),
        ("attempts", json!(attempts)),
        ("debugged", json!(debugged)),
        ("note", json!(note)),
    ])
}

pub fn read_lines(p: &Path) -> Vec<String> {
    fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

pub fn entry_line(p: &Path, id: &str) -> Option<String> {
    fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .find(|l| may_hold(l, id) && get(l, "id") == id)
        .map(String::from)
}

pub fn write_atomic(p: &Path, text: &str) -> std::io::Result<()> {
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, text)?;
    fs::rename(tmp, p)
}

pub fn append(p: &Path, text: &str) {
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = f.write_all(text.as_bytes());
    }
}

pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

pub fn run_stamp() -> String {
    format!(
        "r{}-{}",
        now_utc().replace(['-', ':'], ""),
        std::process::id()
    )
}

impl S<'_> {
    pub fn journal(&self, event: &str, id: &str, detail: &str) {
        self.journal_ctx(event, id, detail, &[]);
    }

    /// `dispatch` is a number, every other extra a string; empty extras are skipped.
    pub fn journal_ctx(&self, event: &str, id: &str, detail: &str, extras: &[(&str, String)]) {
        if self.state.is_dir() {
            let mut p = vec![("ts", json!(now_utc())), ("run", json!(self.run_id()))];
            for (k, v) in extras.iter().filter(|(_, v)| !v.is_empty()) {
                p.push((
                    k,
                    if *k == "dispatch" {
                        v.parse::<u64>().map_or_else(|_| json!(v), |n| json!(n))
                    } else {
                        json!(v)
                    },
                ));
            }
            p.extend([
                ("event", json!(event)),
                ("id", json!(id)),
                ("detail", json!(detail)),
            ]);
            append(
                &self.state.join("journal.jsonl"),
                &format!("{}\n", line(&p)),
            );
        }
    }

    pub fn run_id(&self) -> String {
        get(&self.read("baseline.json"), "run_id")
    }

    /// Takes the next run-wide dispatch number for `id`; 0 without a state dir.
    pub fn dispatch_new(&self, id: &str, kind: &str) -> u64 {
        if !self.state.is_dir() {
            return 0;
        }
        let n = self.read("dispatch-seq").trim().parse::<u64>().unwrap_or(0) + 1;
        let _ = fs::write(self.state.join("dispatch-seq"), n.to_string());
        let _ = fs::create_dir_all(self.state.join("dispatch"));
        append(
            &self.state.join(format!("dispatch/{id}")),
            &format!("{n} {kind} {}\n", now_utc()),
        );
        n
    }

    /// The dispatches of `id` as (number, kind, ts), oldest first.
    pub fn dispatches(&self, id: &str) -> Vec<(u64, String, String)> {
        read_lines(&self.state.join(format!("dispatch/{id}")))
            .iter()
            .filter_map(|l| {
                let mut f = l.split(' ');
                Some((f.next()?.parse().ok()?, f.next()?.into(), f.next()?.into()))
            })
            .collect()
    }

    /// Dispatch extras for a journal line: the last dispatch of `id`, of `kind` when given.
    pub fn dispatch_extras(&self, id: &str, kind: Option<&str>) -> Vec<(&'static str, String)> {
        self.dispatches(id)
            .into_iter()
            .rfind(|d| kind.is_none_or(|k| d.1 == k))
            .map_or_else(Vec::new, |(n, k, _)| {
                vec![("dispatch", n.to_string()), ("kind", k)]
            })
    }

    pub fn entry(&self, id: &str) -> Option<String> {
        entry_line(&self.steps, id)
    }

    pub fn need_entry(&self, id: &str) -> Result<String, Fail> {
        self.entry(id)
            .ok_or_else(|| die(format!("no entry with id: {id}")))
    }

    /// Rewrites entry `id` with an empty reason; `debugged` None keeps the entry's own flag.
    pub fn write_entry(
        &self,
        id: &str,
        status: &str,
        attempts: u64,
        note: &str,
        debugged: Option<u64>,
    ) -> Result<(), Fail> {
        self.write_entry_as(id, status, "", attempts, note, debugged)
    }

    pub fn write_entry_as(
        &self,
        id: &str,
        status: &str,
        reason: &str,
        attempts: u64,
        note: &str,
        debugged: Option<u64>,
    ) -> Result<(), Fail> {
        let mut found = false;
        let mut out = String::new();
        let mut from = String::new();
        let mut unchanged = false;
        for line in read_lines(&self.steps) {
            if get(&line, "id") == id {
                from = get(&line, "status");
                unchanged = from == status
                    && num(&line, "attempts") == attempts
                    && get(&line, "note") == note;
                let deps = deps_csv(&line);
                let dbg = debugged.unwrap_or_else(|| num(&line, "debugged"));
                out += &entry_json(
                    id,
                    num(&line, "order"),
                    status,
                    reason,
                    &deps,
                    attempts,
                    dbg,
                    note,
                );
                found = true;
            } else {
                out += &line;
            }
            out.push('\n');
        }
        write_atomic(&self.steps, &out).map_err(|e| die(e.to_string()))?;
        if !found {
            return Err(die(format!("no entry with id: {id}")));
        }
        if !unchanged {
            let mut x = vec![("from", from)];
            x.extend(self.dispatch_extras(id, None));
            self.journal_ctx(status, id, note, &x);
        }
        Ok(())
    }

    /// Blocks `id` for `reason`; writes nothing when the entry already holds that block.
    pub fn set_blocked(&self, id: &str, reason: &str, note: &str) -> Result<bool, Fail> {
        let entry = self.need_entry(id)?;
        if get(&entry, "status") == "blocked"
            && get(&entry, "reason") == reason
            && get(&entry, "note") == note
        {
            return Ok(false);
        }
        self.write_entry_as(id, "blocked", reason, num(&entry, "attempts"), note, None)?;
        Ok(true)
    }

    /// Dependencies of `id`: the backlog's current list, else the copy `steps-init` stored.
    pub fn live_deps(&self, id: &str, entry: &str) -> String {
        let live = self.find_deps(id).replace(' ', "");
        if live.is_empty() {
            deps_csv(entry)
        } else {
            live
        }
    }

    /// `live_deps` without the finished ones, which left the backlog, so `set-deps` rejects them.
    pub fn open_deps(&self, id: &str, entry: &str) -> String {
        self.live_deps(id, entry)
            .split(',')
            .filter(|d| !d.is_empty() && self.completed_get(d).is_none())
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn set_status(&self, id: &str, status: &str, note: &str) -> Result<(), Fail> {
        let entry = self.need_entry(id)?;
        self.write_entry(id, status, num(&entry, "attempts"), note, None)
    }

    pub fn next_pending(&self) -> Option<(String, u64)> {
        self.next_pending_where(|_| true)
    }

    /// Lowest-order pending task of `epic`; an id the map lacks is `maintenance`.
    pub fn next_pending_in(
        &self,
        epic_of: &std::collections::HashMap<String, String>,
        epic: &str,
    ) -> Option<(String, u64)> {
        self.next_pending_where(|id| epic_of.get(id).map_or("maintenance", String::as_str) == epic)
    }

    fn next_pending_where(&self, keep: impl Fn(&str) -> bool) -> Option<(String, u64)> {
        let mut best: Option<(String, u64)> = None;
        for l in read_lines(&self.steps) {
            if get(&l, "status") != "pending" || !keep(&get(&l, "id")) {
                continue;
            }
            let o = num(&l, "order");
            if best.as_ref().is_none_or(|(_, b)| o < *b) {
                best = Some((get(&l, "id"), o));
            }
        }
        best
    }

    /// Bumps attempts and sets `status`; Ok(false) once MAX_ATTEMPTS is passed and the entry is blocked.
    pub fn claim(&self, id: &str, status: &str, note: &str) -> Result<bool, Fail> {
        let entry = self.need_entry(id)?;
        let attempts = num(&entry, "attempts") + 1;
        if attempts > MAX_ATTEMPTS {
            self.write_entry_as(
                id,
                "blocked",
                "max-attempts",
                attempts - 1,
                &format!("dispatched {MAX_ATTEMPTS} times without a terminal status (MAX_ATTEMPTS) -- needs a human look before another retry"),
                None,
            )?;
            self.entry_note(
                id,
                &format!("dispatched {MAX_ATTEMPTS} times without finishing. Any work is committed as wip on its branch."),
            );
            super::park::park(
                self,
                id,
                "dispatched too many times without a terminal status",
            )?;
            return Ok(false);
        }
        self.dispatch_new(
            id,
            if status == "pending" {
                "planning"
            } else {
                "execution"
            },
        );
        self.write_entry(id, status, attempts, note, None)?;
        Ok(true)
    }

    pub fn completed_get(&self, id: &str) -> Option<String> {
        entry_line(&self.completed, id).map(|l| get(&l, "commit"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_json_keeps_the_key_order_older_lines_have() {
        assert_eq!(
            entry_json("a", 2, "pending", "", "b", 1, 0, "n\"q"),
            "{\"id\":\"a\",\"order\":2,\"status\":\"pending\",\"reason\":\"\",\"depends_on\":[\"b\"],\"attempts\":1,\"debugged\":0,\"note\":\"n\\\"q\"}"
        );
    }

    #[test]
    fn field_readers_take_the_last_match_and_unescape() {
        let l = entry_json(
            "t-1",
            7,
            "blocked",
            "max-attempts",
            "x, y",
            3,
            1,
            "say \"hi\" \\ done",
        );
        assert_eq!(get(&l, "id"), "t-1");
        assert_eq!(get(&l, "reason"), "max-attempts");
        assert_eq!(get(&l, "note"), "say \"hi\" \\ done");
        assert_eq!(
            (num(&l, "order"), num(&l, "attempts"), num(&l, "debugged")),
            (7, 3, 1)
        );
        assert_eq!(deps_csv(&l), "x,y");
        assert_eq!(get(&l, "absent"), "");
        assert_eq!(num(&l, "absent"), 0);
    }

    #[test]
    fn a_line_that_is_not_one_object_reads_as_empty() {
        for l in ["", "[1]", "{\"id\":\"a\"} x", "{\"id\":\"a\"", "\"id\""] {
            assert_eq!(get(l, "id"), "", "{l}");
        }
        assert_eq!(get("{\"i\\u0064\":\"a\",\"x\":{\"id\":\"b\"}}", "id"), "a");
        assert!(may_hold("{\"id\":\"a\\\"b\"}", "a\"b"));
        assert!(!may_hold("{\"id\":\"ab\"}", "a-b"));
    }

    #[test]
    fn a_control_character_survives_a_write_and_a_read() {
        let raw = "a\\b\"c\td\ne\u{1}";
        assert_eq!(get(&line(&[("k", json!(raw))]), "k"), raw);
    }

    #[test]
    fn now_utc_has_the_iso_shape() {
        let t = now_utc();
        assert_eq!(t.len(), 20);
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T');
        assert!(t.starts_with("20"));
    }
}
