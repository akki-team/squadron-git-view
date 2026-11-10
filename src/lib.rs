//! Git view: the branch graph, commit files and branch switching of the folder an agent works in.
//! The page asks with `{ id, call, args }`, the answer goes back as `{ id, ok, result | error }`.

mod git;

use serde_json::{Value, json};

pub use git::{Git, Out};

fn value<T: serde::Serialize>(v: Result<T, String>) -> Result<Value, String> {
    v.map(|x| serde_json::to_value(x).unwrap_or(Value::Null))
}

/// Answers one call of the page.
pub fn answer(git: &Git, call: &str, args: &Value) -> Result<Value, String> {
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("");
    match call {
        "graph" => value(git.graph()),
        "changes" => value(git.changes()),
        "commit" => value(git.commit_changes(text("hash"))),
        "patch" => value(git.patch(text("from"), text("now"), text("path"))),
        "file" => value(git.file(text("rev"), text("path"))),
        "switch" => value(git.switch(text("branch"), args.get("stash").and_then(Value::as_bool).unwrap_or(false))),
        _ => Err(format!("Unknown call {call}.")),
    }
}

/// The reply to a `panel.message` event, or None when the message is not a call.
pub fn reply(dir: Option<&str>, data: &str, exec: &dyn Fn(&[&str], Option<&str>) -> Result<Out, String>) -> Option<(String, String)> {
    let data: Value = serde_json::from_str(data).ok()?;
    let panel = data.get("panel")?.as_str()?.to_string();
    let message = data.get("message")?;
    let id = message.get("id")?.clone();
    let call = message.get("call")?.as_str()?;
    let result = match dir {
        Some(dir) => answer(&Git::new(&|args| exec(args, Some(dir))), call, message.get("args").unwrap_or(&Value::Null)),
        None => Err("Open Git next to an agent: it reads the agent's folder.".into()),
    };
    let body = match result {
        Ok(result) => json!({ "id": id, "ok": true, "result": result }),
        Err(error) => json!({ "id": id, "ok": false, "error": error }),
    };
    Some((panel, body.to_string()))
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use squadron_extension_api::{Agent, Extension, host, squadron_extension};

    fn exec(args: &[&str], dir: Option<&str>) -> Result<super::Out, String> {
        let out = host::exec("git", &args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), dir)?;
        Ok(super::Out { code: out.code, stdout: out.stdout, stderr: out.stderr })
    }

    struct GitView;

    impl Extension for GitView {
        fn on_event(name: String, agent: Option<Agent>, data: String) {
            match name.as_str() {
                "panel.message" => {
                    if let Some((panel, body)) = super::reply(agent.as_ref().map(|a| a.dir.as_str()), &data, &exec) {
                        host::panel_post(&panel, &body);
                    }
                }
                // An agent's turn may have committed or switched: open pages read again.
                "agent.done" | "agent.waiting" => host::panel_post("main", r#"{"event":"refresh"}"#),
                _ => {}
            }
        }
    }

    squadron_extension!(GitView);
}
