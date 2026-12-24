use crate::shellwords;
use crate::Out;
use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;

type Obj = Map<String, Value>;

pub struct Ctx {
    pub home: Option<String>,
    pub path: Option<String>,
}

struct Fail {
    code: i32,
    msg: String,
}

pub enum Parsed {
    Absent,
    Invalid,
    Ok(Value),
}

fn fail<T>(code: i32, msg: String) -> Result<T, Fail> {
    Err(Fail { code, msg })
}

fn run(f: impl FnOnce(&mut String) -> Result<i32, Fail>) -> Out {
    let mut out = String::new();
    match f(&mut out) {
        Ok(code) => (code, out, String::new()),
        Err(e) => (e.code, out, e.msg),
    }
}

pub fn parse_file(path: &str) -> Parsed {
    if path.is_empty() {
        return Parsed::Absent;
    }
    match fs::read_to_string(path) {
        Err(_) => Parsed::Absent,
        Ok(t) => serde_json::from_str(&t).map_or(Parsed::Invalid, Parsed::Ok),
    }
}

fn load_lax(path: &str) -> Obj {
    match parse_file(path) {
        Parsed::Ok(Value::Object(m)) => m,
        _ => Obj::new(),
    }
}

fn write_file(path: &str, v: &Value) -> Result<(), String> {
    let tmp = format!("{path}.radin.tmp");
    let body = format!("{}\n", serde_json::to_string_pretty(v).unwrap());
    fs::write(&tmp, body).map_err(|_| format!("radin: cannot write {tmp}\n"))?;
    fs::rename(&tmp, path).map_err(|_| format!("radin: cannot write {path}\n"))
}

fn write(path: &str, root: &Obj) -> Result<(), Fail> {
    write_file(path, &Value::Object(root.clone())).or_else(|msg| fail(1, msg))
}

fn expanduser(ctx: &Ctx, p: &str) -> String {
    match (&ctx.home, p.strip_prefix('~')) {
        (Some(h), Some(rest)) if rest.is_empty() || rest.starts_with('/') => format!("{h}{rest}"),
        _ => p.to_string(),
    }
}

fn is_exec_file(p: &str) -> bool {
    // shortcut: any exec bit counts, not access(X_OK) for this user; use libc to tighten.
    fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn on_path_executable(ctx: &Ctx, word: &str) -> bool {
    if word.contains('/') {
        return is_exec_file(&expanduser(ctx, word));
    }
    let Some(path) = &ctx.path else { return false };
    path.split(':').any(|d| {
        let d = if d.is_empty() { "." } else { d };
        is_exec_file(&format!("{d}/{word}"))
    })
}

fn blank(s: &str) -> bool {
    s.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
}

fn command_str(h: &Value) -> Option<&str> {
    h.get("command")?.as_str()
}

fn hook_lists(hooks: &mut Obj) -> impl Iterator<Item = (&String, &mut Vec<Value>)> {
    hooks
        .iter_mut()
        .filter_map(|(k, v)| Some((k, v.as_array_mut()?)))
}

pub fn dead_hooks(ctx: &Ctx, path: &str) -> Out {
    run(|out| {
        let mut root = load_lax(path);
        let Some(Value::Object(hooks)) = root.get_mut("hooks") else {
            return Ok(0);
        };
        let mut dead = 0;
        for (key, entries) in hook_lists(hooks) {
            for entry in entries.iter() {
                for h in entry
                    .get("hooks")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let Some(s) = command_str(h).filter(|s| !blank(s)) else {
                        continue;
                    };
                    let ok = if h.get("args").is_some() {
                        on_path_executable(ctx, s)
                    } else {
                        shellwords::split(s)
                            .filter(|w| !w.is_empty())
                            .is_none_or(|w| on_path_executable(ctx, &w[0]))
                    };
                    if !ok {
                        let _ = writeln!(
                            out,
                            "DEAD     {path} (hooks.{key}: '{s}' not on PATH or not executable)"
                        );
                        dead += 1;
                    }
                }
            }
        }
        Ok(if dead > 0 { 5 } else { 0 })
    })
}

fn invalid<T>(prefix: &str, path: &str) -> Result<T, Fail> {
    fail(
        1,
        format!("{prefix}: {path} is not valid JSON -- fix it first, nothing written\n"),
    )
}

fn root_of(prefix: &str, path: &str) -> Result<Option<Obj>, Fail> {
    match parse_file(path) {
        Parsed::Absent => Ok(None),
        Parsed::Ok(Value::Object(m)) => Ok(Some(m)),
        _ => invalid(prefix, path),
    }
}

fn resolve(arg: &str) -> String {
    fs::canonicalize(arg).map_or_else(|_| arg.to_string(), |p| p.to_string_lossy().into_owned())
}

pub fn edit_allow(arg: &str, add: bool, rules: &[&str]) -> Out {
    edit_allow_once(arg, add, rules, &|_| false)
}

/// On add, also keeps one copy of every string rule that `ours` flags, such as another home's radin rule in a shared file.
pub fn edit_allow_once(arg: &str, add: bool, rules: &[&str], ours: &dyn Fn(&str) -> bool) -> Out {
    run(|out| {
        let path = &resolve(arg);
        let bad = || invalid("radin", path);
        let mut root = match root_of("radin", path)? {
            Some(r) => r,
            None if add => Obj::new(),
            None => return Ok(0),
        };
        let allow_ok = root.get("permissions").is_none_or(|p| {
            p.as_object()
                .is_some_and(|p| p.get("allow").is_none_or(Value::is_array))
        });
        if !allow_ok {
            return bad();
        }
        let has_allow = root
            .get("permissions")
            .and_then(|p| p.get("allow"))
            .is_some();
        if !has_allow && !add {
            return Ok(0);
        }
        let perms = root
            .entry("permissions")
            .or_insert_with(|| Value::Object(Obj::new()));
        let allow = perms
            .as_object_mut()
            .unwrap()
            .entry("allow")
            .or_insert_with(|| Value::Array(vec![]));
        let allow = allow.as_array_mut().unwrap();
        let mut changed = false;
        if add {
            let mut seen: Vec<String> = Vec::new();
            allow.retain(|v| match v.as_str() {
                Some(r) if ours(r) && seen.iter().any(|x| x == r) => {
                    let _ = writeln!(out, "DEDUPED  {path} (permissions.allow {r})");
                    changed = true;
                    false
                }
                Some(r) => {
                    seen.push(r.to_string());
                    true
                }
                None => true,
            });
        }
        for rule in rules {
            let at = allow.iter().rposition(|v| v.as_str() == Some(rule));
            match (add, at) {
                (true, None) => {
                    allow.push(Value::String(rule.to_string()));
                    let _ = writeln!(out, "ADDED    {path} (permissions.allow {rule})");
                    changed = true;
                }
                (false, Some(_)) => {
                    while let Some(i) = allow.iter().rposition(|v| v.as_str() == Some(rule)) {
                        allow.remove(i);
                        let _ = writeln!(out, "REMOVED  {path} (permissions.allow {rule})");
                    }
                    changed = true;
                }
                (true, Some(_)) => {
                    let before = allow.len();
                    let mut seen = false;
                    allow.retain(|v| {
                        v.as_str() != Some(rule) || !std::mem::replace(&mut seen, true)
                    });
                    if allow.len() != before {
                        let _ = writeln!(out, "DEDUPED  {path} (permissions.allow {rule})");
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        if changed {
            write(path, &root)?;
        }
        Ok(0)
    })
}

/// Keeps exactly one `entry` in `hooks.<event>` on add, at the place of the first entry `ours` flags; removes every such entry otherwise.
pub fn edit_hook(
    arg: &str,
    event: &str,
    entry: &Value,
    ours: &dyn Fn(&Value) -> bool,
    add: bool,
) -> Out {
    run(|out| {
        let path = &resolve(arg);
        let mut root = match root_of("radin", path)? {
            Some(r) => r,
            None if add => Obj::new(),
            None => return Ok(0),
        };
        let shape_ok = root.get("hooks").is_none_or(|h| {
            h.as_object()
                .is_some_and(|h| h.get(event).is_none_or(Value::is_array))
        });
        if !shape_ok {
            return invalid("radin", path);
        }
        if !add && root.get("hooks").and_then(|h| h.get(event)).is_none() {
            return Ok(0);
        }
        let hooks = root
            .entry("hooks")
            .or_insert_with(|| Value::Object(Obj::new()))
            .as_object_mut()
            .unwrap();
        let list = hooks
            .entry(event)
            .or_insert_with(|| Value::Array(vec![]))
            .as_array_mut()
            .unwrap();
        let mine: Vec<usize> = (0..list.len()).filter(|&i| ours(&list[i])).collect();
        if add && mine.len() == 1 && list[mine[0]] == *entry || !add && mine.is_empty() {
            return Ok(0);
        }
        let at = mine.first().copied().unwrap_or(list.len());
        list.retain(|e| !ours(e));
        if add {
            list.insert(at, entry.clone());
            let _ = writeln!(out, "ADDED    {path} (hooks.{event} radin entry)");
        } else {
            let _ = writeln!(out, "REMOVED  {path} (hooks.{event} radin entry)");
            if list.is_empty() {
                hooks.remove(event);
            }
        }
        write(path, &root)?;
        Ok(0)
    })
}

pub fn edit_ext_dir(arg: &str, add: bool, globs: &[&str]) -> Out {
    run(|out| {
        let path = &resolve(arg);
        let mut root = match root_of("radin", path)? {
            Some(r) => r,
            None if add => Obj::new(),
            None => return Ok(0),
        };
        let perms = root.get("permission");
        let ext = perms.and_then(|p| p.get("external_directory"));
        if perms.is_some_and(|p| !p.is_object()) || ext.is_some_and(|e| !e.is_object()) {
            return fail(
                3,
                format!("radin: {path}: permission.external_directory is not an object -- nothing written\n"),
            );
        }
        if ext.is_none() && !add {
            return Ok(0);
        }
        let perms = root
            .entry("permission")
            .or_insert_with(|| Value::Object(Obj::new()));
        let ext = perms
            .as_object_mut()
            .unwrap()
            .entry("external_directory")
            .or_insert_with(|| Value::Object(Obj::new()));
        let ext = ext.as_object_mut().unwrap();
        let mut changed = false;
        for g in globs {
            if add {
                if ext.get(*g).and_then(Value::as_str) == Some("allow") {
                    continue;
                }
                ext.insert(g.to_string(), Value::String("allow".into()));
                let _ = writeln!(out, "ADDED    {path} (permission.external_directory {g})");
            } else if ext.shift_remove(*g).is_some() {
                let _ = writeln!(out, "REMOVED  {path} (permission.external_directory {g})");
            } else {
                continue;
            }
            changed = true;
        }
        if changed {
            write(path, &root)?;
        }
        Ok(0)
    })
}

/// Adds or removes opencode's `mcp.<name>` local server. An existing entry is never rewritten.
pub fn opencode_mcp(path: &str, name: &str, command: &[&str], add: bool) -> Out {
    run(|out| {
        let mut root = match root_of("radin", path)? {
            Some(r) => r,
            None if add => Obj::new(),
            None => return Ok(0),
        };
        if root.get("mcp").is_some_and(|m| !m.is_object()) {
            return fail(
                3,
                format!("radin: {path}: mcp is not an object -- nothing written\n"),
            );
        }
        let servers = root
            .entry("mcp")
            .or_insert_with(|| Value::Object(Obj::new()))
            .as_object_mut()
            .unwrap();
        if !add {
            if servers.shift_remove(name).is_some() {
                write(path, &root)?;
                let _ = writeln!(out, "REMOVED  {path} (mcp.{name})");
            }
            return Ok(0);
        }
        if servers.contains_key(name) {
            let _ = writeln!(out, "PRESENT  {path} (mcp.{name})");
            return Ok(0);
        }
        servers.insert(
            name.into(),
            serde_json::json!({"type": "local", "command": command, "enabled": true}),
        );
        write(path, &root)?;
        let _ = writeln!(out, "ADDED    {path} (mcp.{name})");
        Ok(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    struct T {
        d: tempfile::TempDir,
    }

    impl T {
        fn new() -> T {
            T {
                d: tempfile::tempdir().unwrap(),
            }
        }
        fn p(&self, n: &str) -> String {
            self.d.path().join(n).to_string_lossy().into_owned()
        }
        fn put(&self, n: &str, body: &str) -> String {
            let p = self.p(n);
            fs::write(&p, body).unwrap();
            p
        }
        fn get(&self, n: &str) -> String {
            fs::read_to_string(self.p(n)).unwrap()
        }
        fn exe(&self, n: &str) -> String {
            let p = self.put(n, "");
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
            p
        }
        fn ctx(&self) -> Ctx {
            Ctx {
                home: Some(self.d.path().to_string_lossy().into_owned()),
                path: Some(self.p("bin")),
            }
        }
    }

    fn no_ctx() -> Ctx {
        Ctx {
            home: None,
            path: None,
        }
    }

    #[test]
    fn numbers_and_key_order_survive_a_write() {
        let t = T::new();
        let p = t.put(
            "s.json",
            r#"{"b": 1.50, "a": 12345678901234567890123, "permissions": {}}"#,
        );
        edit_allow(&p, true, &["Read(//x/**)"]);
        let body = t.get("s.json");
        assert!(body.contains("\"b\": 1.50"), "{body}");
        assert!(body.contains("12345678901234567890123"), "{body}");
        assert!(body.find("\"b\"").unwrap() < body.find("\"a\"").unwrap());
    }

    #[test]
    fn ensure_allow_adds_once_keeps_foreign_rules_and_follows_a_symlink() {
        let t = T::new();
        let real = t.put(
            "real.json",
            r#"{"model": "opus", "permissions": {"allow": ["Bash(ls)"]}}"#,
        );
        let link = t.p("settings.json");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let r = format!("Read(//{}/.radin/**)", "h");
        let (code, out, err) = edit_allow(&link, true, &[&r, "Bash(ls)"]);
        let real_path = fs::canonicalize(&real)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!((code, err.as_str()), (0, ""));
        assert_eq!(
            out,
            format!("ADDED    {real_path} (permissions.allow {r})\n")
        );
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        let v: Value = serde_json::from_str(&fs::read_to_string(&real).unwrap()).unwrap();
        assert_eq!(v["permissions"]["allow"], json!(["Bash(ls)", r]));
        let before = fs::read_to_string(&real).unwrap();
        assert_eq!(
            edit_allow(&link, true, &[&r]),
            (0, String::new(), String::new())
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), before);
        assert!(before.starts_with("{\n  \"model\": \"opus\","));
    }

    #[test]
    fn ensure_allow_creates_a_missing_file() {
        let t = T::new();
        let p = t.p("s.json");
        let (code, out, _) = edit_allow(&p, true, &["a"]);
        assert_eq!(code, 0);
        assert_eq!(out, format!("ADDED    {p} (permissions.allow a)\n"));
        assert_eq!(
            t.get("s.json"),
            "{\n  \"permissions\": {\n    \"allow\": [\n      \"a\"\n    ]\n  }\n}\n"
        );
    }

    #[test]
    fn remove_allow_drops_every_copy_and_only_the_named_rule() {
        let t = T::new();
        let p = t.put(
            "s.json",
            r#"{"permissions": {"allow": ["a", "keep", "a"]}}"#,
        );
        let p = fs::canonicalize(p).unwrap().to_string_lossy().into_owned();
        let (code, out, _) = edit_allow(&p, false, &["a", "missing"]);
        assert_eq!(code, 0);
        assert_eq!(
            out,
            format!("REMOVED  {p} (permissions.allow a)\nREMOVED  {p} (permissions.allow a)\n")
        );
        let v: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["permissions"]["allow"], json!(["keep"]));
    }

    #[test]
    fn remove_allow_leaves_missing_and_invalid_files_alone() {
        let t = T::new();
        assert_eq!(
            edit_allow(&t.p("none.json"), false, &["a"]),
            (0, String::new(), String::new())
        );
        assert!(!Path::new(&t.p("none.json")).exists());
        let p = t.put("bad.json", "not json");
        let (code, out, err) = edit_allow(&p, false, &["a"]);
        assert_eq!((code, out.as_str()), (1, ""));
        assert!(
            err.ends_with("is not valid JSON -- fix it first, nothing written\n"),
            "{err}"
        );
        assert_eq!(t.get("bad.json"), "not json");
    }

    #[test]
    fn allow_refuses_wrong_typed_containers_and_non_object_roots() {
        let t = T::new();
        for body in [
            r#"{"permissions": []}"#,
            r#"{"permissions": {"allow": "x"}}"#,
            "[]",
        ] {
            let p = t.put("s.json", body);
            assert_eq!(edit_allow(&p, true, &["a"]).0, 1, "{body}");
            assert_eq!(t.get("s.json"), body);
        }
    }

    #[test]
    fn ext_dir_adds_once_removes_and_keeps_foreign_keys() {
        let t = T::new();
        let p = t.put(
            "o.json",
            r#"{"theme": "x", "permission": {"external_directory": {"/keep": "deny"}}}"#,
        );
        let (code, out, _) = edit_ext_dir(&p, true, &["/a", "/keep"]);
        assert_eq!(code, 0);
        let p = fs::canonicalize(&p).unwrap().to_string_lossy().into_owned();
        assert_eq!(out, format!("ADDED    {p} (permission.external_directory /a)\nADDED    {p} (permission.external_directory /keep)\n"));
        let v: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(
            v["permission"]["external_directory"],
            json!({"/keep": "allow", "/a": "allow"})
        );
        assert_eq!(edit_ext_dir(&p, true, &["/a"]).1, "");
        let (_, out, _) = edit_ext_dir(&p, false, &["/a", "/nope"]);
        assert_eq!(
            out,
            format!("REMOVED  {p} (permission.external_directory /a)\n")
        );
        let v: Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(
            v["permission"]["external_directory"],
            json!({"/keep": "allow"})
        );
    }

    #[test]
    fn ext_dir_creates_a_missing_file_and_symlink_survives() {
        let t = T::new();
        let p = t.p("o.json");
        assert_eq!(edit_ext_dir(&p, true, &["/a"]).0, 0);
        assert!(t.get("o.json").contains("\"external_directory\""));
        let link = t.p("link.json");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        edit_ext_dir(&link, true, &["/b"]);
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(t.get("o.json").contains("/b"));
    }

    #[test]
    fn ext_dir_exits_1_on_invalid_json_and_3_on_a_string_value() {
        let t = T::new();
        let p = t.put("o.json", "{ // jsonc\n}");
        assert_eq!(edit_ext_dir(&p, true, &["/a"]).0, 1);
        assert_eq!(t.get("o.json"), "{ // jsonc\n}");
        let body = r#"{"permission": {"external_directory": "allow"}}"#;
        let p = t.put("s.json", body);
        let (code, out, err) = edit_ext_dir(&p, true, &["/a"]);
        assert_eq!((code, out.as_str()), (3, ""));
        assert!(
            err.contains("permission.external_directory is not an object"),
            "{err}"
        );
        assert_eq!(t.get("s.json"), body);
        assert_eq!(edit_ext_dir(&t.p("none.json"), false, &["/a"]).0, 0);
    }

    #[test]
    fn opencode_mcp_adds_keeps_a_foreign_entry_and_removes() {
        let t = T::new();
        let p = t.put("o.json", r#"{"z": 1}"#);
        assert_eq!(
            opencode_mcp(&p, "fff", &["/b/fff-mcp", "--x"], true).1,
            format!("ADDED    {p} (mcp.fff)\n")
        );
        let v: Value = serde_json::from_str(&t.get("o.json")).unwrap();
        assert_eq!(
            v["mcp"]["fff"],
            json!({"type": "local", "command": ["/b/fff-mcp", "--x"], "enabled": true})
        );
        let foreign = t.put("f.json", r#"{"mcp": {"fff": {"command": ["mine"]}}}"#);
        assert_eq!(
            opencode_mcp(&foreign, "fff", &["other"], true).1,
            format!("PRESENT  {foreign} (mcp.fff)\n")
        );
        assert!(t.get("f.json").contains("mine"));
        assert_eq!(
            opencode_mcp(&p, "fff", &[], false).1,
            format!("REMOVED  {p} (mcp.fff)\n")
        );
        assert!(!t.get("o.json").contains("fff"));
        assert_eq!(opencode_mcp(&t.p("none.json"), "fff", &[], false).0, 0);
        assert!(!Path::new(&t.p("none.json")).exists());
        let bad = t.put("b.json", r#"{"mcp": []}"#);
        assert_eq!(opencode_mcp(&bad, "fff", &["x"], true).0, 3);
    }

    #[test]
    fn dead_hooks_flags_unrunnable_commands_with_exit_5() {
        let t = T::new();
        fs::create_dir(t.p("bin")).unwrap();
        let live = t.exe("bin/live-shim");
        let body = json!({"hooks": {"S": [
        {"hooks": [
            {"command": "live-shim --x"},
            {"command": "ghost-shim"},
            {"command": live.clone()},
            {"command": "/gone/hook"},
            {"command": "/gone/with space", "args": ["a"]},
            {"command": "   "},
            {"command": "'unterminated"},
        ]}]}});
        let p = t.put("s.json", &body.to_string());
        let (code, out, _) = dead_hooks(&t.ctx(), &p);
        assert_eq!(code, 5);
        assert_eq!(
            out,
            format!(
                "DEAD     {p} (hooks.S: 'ghost-shim' not on PATH or not executable)\nDEAD     {p} (hooks.S: '/gone/hook' not on PATH or not executable)\nDEAD     {p} (hooks.S: '/gone/with space' not on PATH or not executable)\n"
            )
        );
        assert_eq!(
            dead_hooks(&t.ctx(), &t.p("none")),
            (0, String::new(), String::new())
        );
        assert_eq!(dead_hooks(&no_ctx(), &p).0, 5);
    }

    #[test]
    fn expanduser_expands_only_a_leading_tilde_slash() {
        let c = Ctx {
            home: Some("/h".into()),
            path: None,
        };
        assert_eq!(expanduser(&c, "~"), "/h");
        assert_eq!(expanduser(&c, "~/x"), "/h/x");
        assert_eq!(expanduser(&c, "~bob/x"), "~bob/x");
        assert_eq!(expanduser(&c, "a/~"), "a/~");
        assert_eq!(expanduser(&no_ctx(), "~/x"), "~/x");
    }

    #[test]
    fn parse_file_tells_absent_from_invalid() {
        let t = T::new();
        assert!(matches!(parse_file(""), Parsed::Absent));
        assert!(matches!(parse_file(&t.p("none")), Parsed::Absent));
        assert!(matches!(parse_file(&t.put("bad", "{")), Parsed::Invalid));
        assert!(matches!(parse_file(&t.put("ok", "[1]")), Parsed::Ok(_)));
        assert_eq!(load_lax(&t.p("bad")), Obj::new());
    }
}
