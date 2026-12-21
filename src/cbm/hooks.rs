use super::{die, NAME};
use crate::paths::git;
use crate::{jsonedit, Ctx, Out};
use std::fs;
use std::io::Write;

const P: &str = "radin-cbm-hooks";
const MARKER: &str = "<!-- codebase-memory-mcp MCP tools -->";
const HEADING: &str = "## MCP Tools: codebase-memory-mcp";
const BODY: &str = r#"
## MCP Tools: codebase-memory-mcp

For a structural question (where a symbol is defined, who calls it, what a change
affects), use the codebase-memory-mcp tools before Grep/Glob/Read, because they
answer in fewer tokens than file scanning. A graph hit is a pointer: read the
file before editing it. An empty result proves nothing until
`check_index_coverage` confirms the path is indexed."#;

pub(super) fn claude_md(c: &Ctx) -> Out {
    let dir = c.home.join(".claude");
    let file = dir.join("CLAUDE.md");
    let shown = file.display();
    let existing = fs::read_to_string(&file).unwrap_or_default();
    if existing.contains(MARKER) || existing.contains(HEADING) {
        return (
            0,
            format!("PRESENT  {shown} (codebase-memory-mcp section)\n"),
            String::new(),
        );
    }
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)?;
        if f.metadata()?.len() > 0 {
            f.write_all(b"\n")?;
        }
        writeln!(f, "{MARKER}{BODY}")
    };
    match write() {
        Ok(()) => (
            0,
            format!("ADDED    {shown} (codebase-memory-mcp section)\n"),
            String::new(),
        ),
        Err(e) => die(P, &format!("{shown}: {e}")),
    }
}

pub(super) fn mcp(c: &Ctx, repo: &str, bin: &str) -> Out {
    let repo = if repo.is_empty() {
        git(&c.cwd, &["rev-parse", "--show-toplevel"])
            .map(|s| s.trim_end().to_string())
            .unwrap_or_default()
    } else {
        repo.to_string()
    };
    if repo.is_empty() {
        return die(P, "mcp: not inside a git repo and no repo-root given");
    }
    jsonedit::ensure_mcp(&format!("{repo}/.mcp.json"), NAME, bin)
}

pub(super) fn all(c: &Ctx, repo: &str, bin: &str) -> Out {
    let (code, mut out, mut err) = claude_md(c);
    if code != 0 {
        return (code, out, err);
    }
    let (code, o, e) = mcp(c, repo, bin);
    out.push_str(&o);
    err.push_str(&e);
    (code, out, err)
}
