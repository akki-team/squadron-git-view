//! Runs one page call natively, to debug without Squadron: `cargo run --example call -- <folder> graph '{}'`
use std::process::Command;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = &a[1];
    let exec = |args: &[&str]| {
        let out = Command::new("git").current_dir(dir).args(args).output().map_err(|e| e.to_string())?;
        Ok(git_view::Out { code: out.status.code().unwrap_or(-1), stdout: String::from_utf8_lossy(&out.stdout).into(), stderr: String::from_utf8_lossy(&out.stderr).into() })
    };
    let args = serde_json::from_str(a.get(3).map_or("{}", String::as_str)).unwrap();
    match git_view::answer(&git_view::Git::new(&exec), &a[2], &args) {
        Ok(v) => println!("{v}"),
        Err(e) => eprintln!("{e}"),
    }
}
