//! `STATUS: SPLIT`: a leaf hands back a task too big for one agent, as slices that run beside each other.
use super::store::{self, deps_csv, entry_json, get, num, read_lines};
use super::{die, mkdir, write, S};
use crate::backlog::Fail;
use std::path::Path;

const DIR: &str = "split";
const CATEGORIES: [&str; 4] = ["feat", "fix", "chore", "refactor"];
const SIZES: [&str; 3] = ["low", "medium", "high"];
const MAX_SLICES: usize = 8;
/// The task that closes the slices may find one more round of parallel work.
const MAX_SPLITS: usize = 2;

#[derive(Debug, PartialEq)]
struct Slice {
    category: String,
    title: String,
    files: Vec<String>,
    size: String,
    todo: String,
}

fn parse(text: &str) -> Result<Vec<Slice>, String> {
    let mut out: Vec<Slice> = Vec::new();
    for l in text.lines().filter_map(|l| l.trim().strip_prefix("slice:")) {
        let part = |rest: &str, key: &str| {
            rest.split_once(key)
                .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()))
                .ok_or_else(|| format!("a slice has no \"{}\": {}", key.trim(), l.trim()))
        };
        let (head, rest) = part(l, "; files:")?;
        let (files, rest) = part(&rest, "; size:")?;
        let (size, todo) = part(&rest, "; do:")?;
        let (category, title) = part(&head, ": ")?;
        let files: Vec<String> = files
            .split(',')
            .map(|f| f.trim().trim_matches('`').trim_end_matches('/').to_string())
            .filter(|f| !f.is_empty())
            .collect();
        if !CATEGORIES.contains(&category.as_str()) || !SIZES.contains(&size.as_str()) {
            return Err(format!(
                "a slice needs a category ({}) and a size ({}): {}",
                CATEGORIES.join("|"),
                SIZES.join("|"),
                l.trim()
            ));
        }
        if title.is_empty() || files.is_empty() || todo.is_empty() {
            return Err(format!("a slice has an empty field: {}", l.trim()));
        }
        out.push(Slice {
            category,
            title,
            files,
            size,
            todo,
        });
    }
    if !(2..=MAX_SLICES).contains(&out.len()) {
        return Err(format!(
            "SPLIT needs 2 to {MAX_SLICES} \"slice:\" lines, got {}",
            out.len()
        ));
    }
    for (i, a) in out.iter().enumerate() {
        for b in &out[i + 1..] {
            for f in &a.files {
                if b.files
                    .iter()
                    .any(|g| Path::new(g).starts_with(f) || Path::new(f).starts_with(g))
                {
                    return Err(format!(
                        "two slices name {f}: \"{}\", \"{}\"",
                        a.title, b.title
                    ));
                }
            }
        }
    }
    Ok(out)
}

/// `(lane the split task left, its slice ids)` per split in one record file.
fn rows(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|l| l.split_once('\t'))
}

/// False for a slice, a hotfix and a task that used its splits.
pub fn allowed(state: &Path, id: &str) -> bool {
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    let slice = std::fs::read_dir(state.join(DIR))
        .into_iter()
        .flatten()
        .flatten()
        .any(|f| rows(&read(&f.path())).any(|(_, ids)| ids.split(',').any(|i| i == id)));
    !slice
        && !state.join("hotfix").join(id).exists()
        && rows(&read(&state.join(DIR).join(id))).count() < MAX_SPLITS
}

/// Why a SPLIT line cannot be saved, or `None`.
pub fn gap(s: &S, id: &str, text: &str) -> Option<String> {
    if !allowed(&s.state, id) {
        return Some(format!("{id} cannot split again, so finish it"));
    }
    parse(text).err()
}

/// Files the slices, and makes the task wait to close them. Returns the slice ids.
pub fn apply(s: &S, id: &str, text: &str) -> Result<Vec<String>, Fail> {
    if let Some(why) = gap(s, id, text) {
        return Err(die(why));
    }
    let slices = parse(text).map_err(die)?;
    let entry = s.need_entry(id)?;
    let lane = super::lanes::task_epic(s, id)?;
    let whole = s.field(id, "TASK_BODY").map_err(die)?;
    let mut ids: Vec<String> = Vec::new();
    let undo = |ids: &[String]| {
        for i in ids {
            let _ = s.bl(&["remove", i], "");
        }
    };
    for sl in &slices {
        let body = format!(
            "One slice of `{id}`. Other agents do the other slices now, so edit only these files, and the specs and docs that name them: {}.\n\n{}\n\n## The whole task, for its decisions only\n\n{whole}\n",
            sl.files.join(", "),
            sl.todo
        );
        let args = [
            "add",
            &sl.category,
            &sl.title,
            "--origin",
            id,
            "--complexity",
            &sl.size,
            "--epic",
            super::lanes::lane_epic(&lane),
        ];
        match s.bl_must(&args, &body) {
            Ok(new) => ids.push(new.trim().to_string()),
            Err(e) => {
                undo(&ids);
                return Err(e);
            }
        }
    }
    let csv = ids.join(",");
    let mut deps = s.live_deps(id, &entry);
    if !deps.is_empty() {
        deps.push(',');
    }
    deps += &csv;
    if let Err(e) = s.bl_must(&["set-deps", id, &deps], "") {
        undo(&ids);
        return Err(e);
    }
    s.entry_note(
        id,
        &format!("split into {csv}. Once they land, do what they missed, then prove every acceptance criterion."),
    );
    let order = num(&entry, "order");
    let mut steps = String::new();
    for l in read_lines(&s.steps) {
        if get(&l, "id") == id {
            let mut all = deps_csv(&l);
            if !all.is_empty() {
                all.push(',');
            }
            all += &csv;
            let note = format!("waiting on its slices: {csv}");
            steps += &entry_json(id, order, "blocked", "dependency", &all, 0, 0, &note);
        } else {
            steps += &l;
        }
        steps.push('\n');
    }
    for i in &ids {
        steps += &entry_json(i, order, "pending", "", "", 0, 0, "");
        steps.push('\n');
    }
    store::write_atomic(&s.steps, &steps).map_err(|e| die(e.to_string()))?;
    super::lanes::spread(s, &lane, &ids)?;
    mkdir(s, DIR);
    let rel = format!("{DIR}/{id}");
    write(s, &rel, &format!("{}{lane}\t{csv}\n", s.read(&rel)));
    s.journal("split", id, &csv);
    Ok(ids)
}

/// The running lane that still holds the commits a slice builds on, until it merges.
pub(super) fn waits_for(s: &S, id: &str) -> Option<String> {
    s.files_in(DIR).iter().find_map(|(task, _)| {
        rows(&s.read(&format!("{DIR}/{task}")))
            .find(|(lane, ids)| {
                ids.split(',').any(|i| i == id)
                    && s.read(&format!("lanes/{lane}")).trim() == "running"
            })
            .map(|(lane, _)| lane.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_slices_and_rejects_a_shared_path() {
        let a = "slice: chore: Delete the maze; files: `src/maze.lua`, tests/maze/; size: low; do: delete it; its specs go too";
        let b =
            "slice: refactor: Drop the rooms; files: src/rooms.lua; size: medium; do: drop them";
        let got = parse(&format!("STATUS: SPLIT — big\n{a}\n{b}")).unwrap();
        assert_eq!(
            got[0],
            Slice {
                category: "chore".into(),
                title: "Delete the maze".into(),
                files: vec!["src/maze.lua".into(), "tests/maze".into()],
                size: "low".into(),
                todo: "delete it; its specs go too".into(),
            }
        );
        let err = |t: String| parse(&t).unwrap_err();
        let inside = b.replace("src/rooms.lua", "tests/maze/a_spec.lua");
        assert!(err(format!("{a}\n{inside}")).starts_with("two slices name tests/maze:"));
        assert!(err(a.into()).ends_with("got 1"));
        assert!(err(b.replace("; size: medium", "")).contains("no \"; size:\""));
        assert!(err(b.replace("medium", "huge")).contains("low|medium|high"));
    }
}
