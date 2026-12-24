use crate::rail::{self, Paint, Rail};
use crate::{Ctx, Out};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const INSTALLER_URL: &str =
    "https://github.com/shortcuts/radin/releases/latest/download/radin-installer.sh";

fn fail(msg: String) -> Out {
    (1, String::new(), format!("radin update: {msg}\n"))
}

/// Fetches the newest release installer, runs it, then runs the new binary's `install --update`.
pub fn run(c: &Ctx, args: &[String]) -> Out {
    if args
        .iter()
        .any(|a| matches!(a.as_str(), "help" | "--help" | "-h"))
    {
        let usage = "usage: radin update [install flags]\nDownloads the newest release, then runs `radin install --update` with the flags.\n";
        return (0, usage.into(), String::new());
    }
    let url = (c.env)("RADIN_INSTALLER_URL")
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| INSTALLER_URL.into());
    let rail = (rail::live(c.env) && !args.iter().any(|a| a == "--verbose"))
        .then(|| Rail::new(Paint::new(true, c.env)));
    let fail = |msg: String| {
        if let Some(r) = &rail {
            r.finish("", false);
        }
        fail(msg)
    };
    if let Some(r) = &rail {
        println!("{}", r.paint.head("radin update"));
        r.begin("Downloading the latest release");
    }
    let tmp = std::env::temp_dir().join(format!("radin-installer-{}.sh", std::process::id()));
    let got = Command::new("curl")
        .args(["-fsSL", &url, "-o"])
        .arg(&tmp)
        // curl's own error would land inside the frame.
        .stderr(if rail.is_some() {
            Stdio::null()
        } else {
            Stdio::inherit()
        })
        .status();
    match got {
        Err(_) => return fail("curl not found -- install curl, then re-run.".into()),
        Ok(s) if !s.success() => return fail(format!("could not download {url}")),
        Ok(_) => {}
    }
    let (ran, log) = match &rail {
        Some(_) => rail::stream(
            Command::new("sh")
                .args(["-c", "exec sh \"$0\" 2>&1"])
                .arg(&tmp),
            &|_| {},
        ),
        None => (
            Command::new("sh")
                .arg(&tmp)
                .status()
                .is_ok_and(|s| s.success()),
            String::new(),
        ),
    };
    let _ = std::fs::remove_file(&tmp);
    if !ran {
        if let Some(r) = &rail {
            r.log(&log);
        }
        return fail("the release installer failed.".into());
    }
    if let Some(r) = &rail {
        r.finish("Latest release downloaded", true);
    }
    let cargo = (c.env)("CARGO_HOME")
        .filter(|d| !d.is_empty())
        .map_or_else(|| c.home.join(".cargo"), PathBuf::from);
    let mut install = Command::new(cargo.join("bin/radin"));
    if rail.is_some() {
        install.env(rail::OPEN_ENV, "1");
    }
    let code = install
        .args(["install", "--update"])
        .args(args)
        .status()
        .map_or(1, |s| s.code().unwrap_or(1));
    (code, String::new(), String::new())
}
