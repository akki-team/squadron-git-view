//! Ported from Squadron's src-tauri/src/git.rs (feature/git-view), with git run through `host::exec`.

use serde::Serialize;

const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const LOG_LIMIT: &str = "500";
const DIFF: [&str; 5] = ["diff", "--no-renames", "--relative", "--no-color", "--no-ext-diff"];

pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    pub path: String,
    pub status: String,
    pub add: Option<u32>,
    pub del: Option<u32>,
}

/// `now` is empty for the working copy.
#[derive(Debug, Serialize)]
pub struct Changes {
    pub from: String,
    pub now: String,
    pub files: Vec<Change>,
}

#[derive(Serialize)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub body: String,
}

#[derive(Serialize)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub hash: String,
    pub upstream: String,
    pub ahead: u32,
    pub behind: u32,
    pub against: String,
    pub worktree: String,
}

#[derive(Serialize)]
pub struct Tag {
    pub name: String,
    pub hash: String,
}

#[derive(Serialize)]
pub struct Graph {
    pub head: String,
    pub hash: String,
    pub commits: Vec<Commit>,
    pub branches: Vec<Branch>,
    pub tags: Vec<Tag>,
}

pub fn is_rev(rev: &str) -> bool {
    rev == "HEAD" || (matches!(rev.len(), 40 | 64) && rev.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// A path of the folder: `git diff --no-index` would read any file it is given.
fn inside(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|part| part == "..")
}

fn track(text: &str) -> (u32, u32) {
    let count = |word: &str| text.split(", ").find_map(|part| part.strip_prefix(word)?.trim().parse().ok()).unwrap_or(0);
    (count("ahead"), count("behind"))
}

pub struct Git<'a> {
    exec: &'a dyn Fn(&[&str]) -> Result<Out, String>,
}

impl<'a> Git<'a> {
    pub fn new(exec: &'a dyn Fn(&[&str]) -> Result<Out, String>) -> Self {
        Git { exec }
    }

    fn out(&self, args: &[&str]) -> Result<Out, String> {
        let all: Vec<&str> = ["--literal-pathspecs", "-c", "core.quotepath=false"].iter().chain(args).copied().collect();
        (self.exec)(&all)
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = self.out(args)?;
        if out.code != 0 {
            return Err(out.stderr.trim().to_string());
        }
        Ok(out.stdout)
    }

    fn diff(&self, args: &[&str]) -> Result<String, String> {
        self.run(&[&DIFF[..], args].concat())
    }

    fn commit(&self, rev: &str) -> Option<String> {
        self.run(&["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")]).ok().map(|sha| sha.trim().to_string())
    }

    fn head(&self) -> String {
        let found = self.run(&["rev-parse", "--verify", "--quiet", "HEAD^{tree}"]).is_ok();
        if found { "HEAD" } else { EMPTY_TREE }.to_string()
    }

    fn base_branch(&self) -> Option<String> {
        self.run(&["symbolic-ref", "--quiet", "--short", "refs/remotes/origin/HEAD"])
            .ok()
            .map(|name| name.trim().to_string())
            .filter(|name| self.commit(name).is_some())
            .or_else(|| ["origin/main", "main", "origin/master", "master"].into_iter().find(|name| self.commit(name).is_some()).map(str::to_string))
    }

    /// The files changed from `from` to `now`, or to the working copy when `now` is empty.
    fn between(&self, from: String, now: String) -> Result<Changes, String> {
        let to: &[&str] = if now.is_empty() { &[] } else { &[&now] };
        let names = self.diff(&[&["--name-status", "-z", &from][..], to].concat())?;
        let stats = self.diff(&[&["--numstat", "-z", &from][..], to].concat())?;
        let mut counts = std::collections::HashMap::new();
        for record in stats.split('\0').filter(|r| !r.is_empty()) {
            let mut parts = record.splitn(3, '\t');
            let (Some(add), Some(del), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            counts.insert(path.to_string(), (add.parse().ok(), del.parse().ok()));
        }
        let fields: Vec<&str> = names.split('\0').collect();
        let mut files: Vec<Change> = fields
            .chunks(2)
            .filter(|pair| pair.len() == 2 && !pair[1].is_empty())
            .map(|pair| {
                let (add, del) = counts.get(pair[1]).copied().unwrap_or((None, None));
                Change { path: pair[1].to_string(), status: pair[0].chars().take(1).collect(), add, del }
            })
            .collect();
        if now.is_empty() {
            let untracked = self.run(&["ls-files", "--others", "--exclude-standard", "-z"])?;
            files.extend(untracked.split('\0').filter(|p| !p.is_empty()).map(|path| Change { path: path.into(), status: "A".into(), add: None, del: None }));
            files.sort_by(|a, b| a.path.cmp(&b.path));
        }
        Ok(Changes { from, now, files })
    }

    pub fn changes(&self) -> Result<Changes, String> {
        self.between(self.head(), String::new())
    }

    pub fn commit_changes(&self, hash: &str) -> Result<Changes, String> {
        if !is_rev(hash) || hash == "HEAD" {
            return Err("Unknown revision.".into());
        }
        let parent = self.commit(&format!("{hash}^1")).unwrap_or_else(|| EMPTY_TREE.to_string());
        self.between(parent, hash.to_string())
    }

    /// An untracked file of the working copy, as a patch from nothing.
    fn added(&self, path: &str, context: &str) -> Result<String, String> {
        let out = self.out(&["diff", "--no-index", "--no-color", "--no-ext-diff", context, "--", "/dev/null", path])?;
        // --no-index answers 1 when the files differ, which is the point.
        if out.code > 1 {
            return Err(out.stderr.trim().to_string());
        }
        Ok(out.stdout)
    }

    pub fn patch(&self, from: &str, now: &str, path: &str) -> Result<String, String> {
        if !is_rev(from) || !(now.is_empty() || is_rev(now)) || !inside(path) {
            return Err("Unknown revision.".into());
        }
        if !now.is_empty() {
            return self.diff(&["-U3", from, now, "--", path]);
        }
        let tracked = self.diff(&["-U3", from, "--", path])?;
        if !tracked.is_empty() {
            return Ok(tracked);
        }
        self.added(path, "-U3")
    }

    /// The text of a file at a commit, or in the working copy when `rev` is empty. None for a binary or missing file.
    pub fn file(&self, rev: &str, path: &str) -> Result<Option<String>, String> {
        if !(rev.is_empty() || is_rev(rev)) || !inside(path) {
            return Err("Unknown revision.".into());
        }
        if !rev.is_empty() {
            return Ok(self.run(&["show", &format!("{rev}:./{path}")]).ok());
        }
        let patch = self.added(path, "--unified=100000000")?;
        if !patch.contains("\n@@ ") {
            return Ok(None);
        }
        let mut text = String::new();
        let mut newline = true;
        for line in patch.lines().skip_while(|l| !l.starts_with("@@ ")).skip(1) {
            if let Some(kept) = line.strip_prefix('+') {
                text.push_str(kept);
                text.push('\n');
            } else if line.starts_with('\\') {
                newline = false;
            }
        }
        if !newline {
            text.pop();
        }
        Ok(Some(text))
    }

    pub fn switch(&self, branch: &str, stash: bool) -> Result<(), String> {
        if branch.is_empty() || branch.starts_with('-') {
            return Err("Unknown branch.".into());
        }
        self.run(&["check-ref-format", "--branch", branch])?;
        let top = || self.commit("refs/stash");
        let before = top();
        if stash {
            self.run(&["stash", "push", "--include-untracked", "-m", &format!("Squadron: before switching to {branch}")])?;
        }
        let stashed = stash && top() != before;
        self.run(&["switch", branch]).map(|_| ()).inspect_err(|_| {
            // The switch failed: give the work back rather than leave it hidden in a stash.
            if stashed {
                let _ = self.run(&["stash", "pop", "--index"]);
            }
        })
    }

    pub fn graph(&self) -> Result<Graph, String> {
        let head = self.run(&["symbolic-ref", "--quiet", "--short", "HEAD"]).unwrap_or_default().trim().to_string();
        let hash = self.commit("HEAD").unwrap_or_default();
        // Stashes and the detached HEADs of other worktrees stay out of the graph.
        let mut log = vec!["log", "--topo-order", "-z", "-n", LOG_LIMIT, "--format=%H%x1f%P%x1f%an%x1f%aI%x1f%s%x1f%b", "--branches", "--remotes", "--tags"];
        if !hash.is_empty() {
            log.push("HEAD");
        }
        let commits = if hash.is_empty() && self.run(&["for-each-ref", "--count=1"])?.is_empty() {
            Vec::new()
        } else {
            self.run(&log)?
                .split('\0')
                .filter_map(|record| {
                    let mut f = record.trim_start_matches('\n').splitn(6, '\x1f');
                    Some(Commit {
                        hash: f.next().filter(|h| !h.is_empty())?.into(),
                        parents: f.next()?.split_whitespace().map(str::to_string).collect(),
                        author: f.next()?.into(),
                        date: f.next()?.into(),
                        subject: f.next()?.into(),
                        body: f.next().unwrap_or("").trim().into(),
                    })
                })
                .collect()
        };
        let base = self.base_branch().unwrap_or_default();
        let refs = self.run(&[
            "for-each-ref",
            "--format=%(refname)%1f%(objectname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(worktreepath)%1f%(symref)",
            "refs/heads",
            "refs/remotes",
        ])?;
        let mut branches = Vec::new();
        for line in refs.lines() {
            let f: Vec<&str> = line.split('\x1f').collect();
            let [refname, hash, upstream, tracked, worktree, symref] = f[..] else {
                continue;
            };
            let (remote, name) = match (refname.strip_prefix("refs/heads/"), refname.strip_prefix("refs/remotes/")) {
                (Some(name), _) => (false, name),
                (_, Some(name)) if name.contains('/') && symref.is_empty() => (true, name),
                _ => continue,
            };
            let (mut ahead, mut behind, mut against) = (0, 0, String::new());
            if !remote && !upstream.is_empty() {
                (ahead, behind) = track(tracked);
                against = upstream.into();
            } else if !remote && !base.is_empty() && base != name {
                let counts = self.run(&["rev-list", "--left-right", "--count", &format!("{base}...{hash}")]).unwrap_or_default();
                let mut n = counts.split_whitespace().map(|n| n.parse().unwrap_or(0));
                behind = n.next().unwrap_or(0);
                ahead = n.next().unwrap_or(0);
                against = base.clone();
            }
            branches.push(Branch { name: name.into(), remote, hash: hash.into(), upstream: upstream.into(), ahead, behind, against, worktree: worktree.into() });
        }
        let tags = self
            .run(&["for-each-ref", "--format=%(refname:short)%1f%(*objectname)%1f%(objectname)", "refs/tags"])?
            .lines()
            .filter_map(|line| {
                let mut f = line.split('\x1f');
                let name = f.next()?.to_string();
                let peeled = f.next()?;
                let hash = if peeled.is_empty() { f.next()? } else { peeled };
                Some(Tag { name, hash: hash.into() })
            })
            .collect();
        Ok(Graph { head, hash, commits, branches, tags })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    #[test]
    fn graph_changes_files_and_switches_with_a_stash() {
        let dir = std::env::temp_dir().join(format!("git-view-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exec = |args: &[&str]| {
            let out = Command::new("git").current_dir(&dir).args(args).output().map_err(|e| e.to_string())?;
            Ok(Out { code: out.status.code().unwrap_or(-1), stdout: String::from_utf8_lossy(&out.stdout).into(), stderr: String::from_utf8_lossy(&out.stderr).into() })
        };
        let git = Git::new(&exec);
        let sh = |args: &[&str]| git.run(args).unwrap();
        sh(&["init", "-q", "-b", "main"]);
        sh(&["config", "user.email", "t@t"]);
        sh(&["config", "user.name", "t"]);
        let commit = |file: &str, text: &str| {
            fs::write(dir.join(file), text).unwrap();
            sh(&["add", "-A"]);
            sh(&["-c", "commit.gpgsign=false", "commit", "-qnm", file]);
        };
        commit("a.txt", "one\n");
        sh(&["tag", "v1"]);
        sh(&["checkout", "-qb", "feat"]);
        commit("b.txt", "two\n");
        commit("a.txt", "changed\n");
        sh(&["checkout", "-q", "main"]);
        fs::write(dir.join("a.txt"), "draft\n").unwrap();
        sh(&["stash", "-q"]);
        fs::write(dir.join("a.txt"), "draft\n").unwrap();
        fs::write(dir.join("new.txt"), "fresh\nno end").unwrap();

        let found = git.graph().unwrap();
        assert_eq!(found.head, "main");
        assert_eq!(found.commits.len(), 3, "the stash stays out of the graph");
        assert_eq!(found.commits[0].subject, "a.txt");
        let feat = found.branches.iter().find(|b| b.name == "feat").unwrap();
        assert_eq!((feat.ahead, feat.behind, feat.against.as_str()), (2, 0, "main"));
        assert_eq!(found.tags[0].hash, found.commits[2].hash);
        let paths: Vec<_> = git.commit_changes(&found.commits[1].hash).unwrap().files.into_iter().map(|f| f.path).collect();
        assert_eq!(paths, ["b.txt"]);

        let wip = git.changes().unwrap();
        assert_eq!(wip.files.iter().map(|f| (f.path.as_str(), f.status.as_str(), f.add)).collect::<Vec<_>>(), [("a.txt", "M", Some(1)), ("new.txt", "A", None)]);
        assert!(git.patch(&wip.from, "", "a.txt").unwrap().contains("+draft"));
        assert!(git.patch(&wip.from, "", "new.txt").unwrap().contains("+fresh"));
        assert_eq!(git.file("", "new.txt").unwrap().as_deref(), Some("fresh\nno end"));
        assert_eq!(git.file(&found.commits[2].hash, "a.txt").unwrap().as_deref(), Some("one\n"));
        assert!(git.file("", "../etc/passwd").is_err());
        assert!(git.patch(&wip.from, "", "/etc/passwd").is_err());

        fs::remove_file(dir.join("new.txt")).unwrap();
        assert!(git.switch("feat", false).is_err(), "git refuses to overwrite the draft");
        assert!(git.switch("--force", false).is_err());
        assert!(git.switch("nope", true).is_err());
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "draft\n", "a failed switch gives the draft back");
        git.switch("feat", true).unwrap();
        assert_eq!(git.graph().unwrap().head, "feat");
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "changed\n");
        let _ = fs::remove_dir_all(&dir);
    }
}
