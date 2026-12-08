//! Stable UTF-8 JSON entry point shared by Rust, C and Python clients.
#![deny(unsafe_op_in_unsafe_fn)]
mod ffi;
use ntk_roots::{Method, RootOptions, RootSession};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc};

pub const ABI_VERSION: u32 = 1;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Study {
        job: Value,
        workspace: Option<PathBuf>,
        profile: Option<PathBuf>,
    },
    RootStart {
        method: Method,
        bounds: [f64; 2],
        #[serde(default)]
        options: RootOptions,
    },
    RootTell {
        state: Box<RootSession>,
        x: f64,
        value: f64,
    },
}

fn root_reply(mut state: RootSession) -> Result<Value, String> {
    let next = state.ask().map_err(|e| e.to_string())?;
    Ok(json!({"next":next, "report":state.report(), "state":state}))
}

fn dispatch(input: &[u8]) -> Result<Value, (&'static str, String)> {
    let invalid = |e: serde_json::Error| ("invalid_request", e.to_string());
    let mut raw: Value = serde_json::from_slice(input).map_err(invalid)?;
    let version = raw
        .as_object_mut()
        .and_then(|obj| obj.remove("version"))
        .and_then(|v| v.as_u64())
        .ok_or_else(|| {
            (
                "invalid_request",
                "expected an object with an integer version".to_owned(),
            )
        })?;
    if version != u64::from(ABI_VERSION) {
        return Err((
            "unsupported_version",
            format!("unsupported request version {version}"),
        ));
    }
    let request = serde_json::from_value(raw).map_err(invalid)?;
    let result = match request {
        Request::Study {
            job,
            workspace,
            profile,
        } => {
            let dir = workspace.unwrap_or_else(|| PathBuf::from("."));
            let profile = profile.map(|p| dir.join(p));
            return ntk_studies::execute(
                job,
                &dir,
                profile.as_deref(),
                Arc::new(AtomicBool::new(false)),
            )
            .map(|(report, complete)| json!({"complete":complete, "report":report}))
            .map_err(|e| {
                (
                    ntk_studies::failure_code(&e).unwrap_or("calculation_error"),
                    format!("{e:#}"),
                )
            });
        }
        Request::RootStart {
            method,
            bounds,
            options,
        } => RootSession::new(method, bounds[0], bounds[1], options)
            .map_err(|e| e.to_string())
            .and_then(root_reply),
        Request::RootTell { state, x, value } => {
            let mut session = *state;
            session
                .validate()
                .and_then(|_| session.tell(x, value))
                .map_err(|e| e.to_string())
                .and_then(|_| root_reply(session))
        }
    };
    result.map_err(|message| ("calculation_error", message))
}

fn error(code: &str, message: &str) -> String {
    json!({"version":ABI_VERSION,"ok":false,"error":{"code":code,"message":message}}).to_string()
}

/// Execute one versioned request and return the complete JSON success or error envelope.
pub fn execute_json(input: &[u8]) -> String {
    match dispatch(input) {
        Ok(result) => json!({"version":ABI_VERSION,"ok":true,"result":result}).to_string(),
        Err((code, message)) => error(code, &message),
    }
}
