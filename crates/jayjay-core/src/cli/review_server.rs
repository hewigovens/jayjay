use std::io::{self, BufRead, Write};
use std::path::Path;

use jayjay_primitives::NoteSide;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::dispatch::describe_error;
use super::jsonrpc::{
    ERR_INVALID_PARAMS, ERR_INVALID_REQUEST, ERR_METHOD_NOT_FOUND, ERR_PARSE, JSONRPC_VERSION,
    RpcRequest, RpcResponse,
};
use crate::repo::Repo;
use crate::review_view::ReviewAction;
use crate::{
    JayError, JayResult, LiveReview, LiveReviewOptions, LiveReviewSelection, ReviewableChange,
    enclosing_workspace_root,
};

const ERR_REVIEW: i64 = -32000;

/// Serves one mutable change at a time, `@` by default, to a review UI as line-delimited JSON-RPC until `reader` closes.
pub fn serve_review(path: &Path, reader: impl BufRead, mut writer: impl Write) -> io::Result<()> {
    let root = enclosing_workspace_root(path);
    let mut server = ReviewServer {
        path: root.as_deref().unwrap_or(path),
        review: None,
        session: 0,
        listed_heads: None,
    };
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.respond(&line) {
            serde_json::to_writer(&mut writer, &response)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

struct ReviewServer<'a> {
    path: &'a Path,
    review: Option<LiveReview>,
    session: u64,
    /// The operation heads at which `changes` last answered.
    listed_heads: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(default)]
struct OpenParams {
    /// Records disk edits first, as `jayjay review status` does.
    snapshot: bool,
    /// A change id; `@` without one.
    change: Option<String>,
    file: Option<String>,
    view: Option<String>,
    options: LiveReviewOptions,
    languages: Vec<String>,
}

impl Default for OpenParams {
    fn default() -> Self {
        Self {
            snapshot: true,
            change: None,
            file: None,
            view: None,
            options: LiveReviewOptions::default(),
            languages: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct OutdatedParams {
    #[serde(default)]
    snapshot: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChangesParams {
    /// Answers null when no operation ran since the last list.
    #[serde(default)]
    if_moved: bool,
}

#[derive(Deserialize)]
struct RenderParams {
    selection: LiveReviewSelection,
}

#[derive(Deserialize)]
struct MutateParams {
    selection: LiveReviewSelection,
    action: ReviewAction,
}

#[derive(Deserialize)]
struct ImageParams {
    selection: LiveReviewSelection,
    side: NoteSide,
}

#[derive(Deserialize)]
struct SourceParams {
    path: String,
}

enum RequestError {
    UnknownMethod,
    InvalidParams(serde_json::Error),
    Review(JayError),
}

impl From<JayError> for RequestError {
    fn from(error: JayError) -> Self {
        Self::Review(error)
    }
}

fn params<T: DeserializeOwned>(value: Value) -> Result<T, RequestError> {
    serde_json::from_value(value).map_err(RequestError::InvalidParams)
}

/// Omitted params mean every default.
fn object(value: Value) -> Value {
    if value.is_null() {
        Value::Object(serde_json::Map::new())
    } else {
        value
    }
}

impl ReviewServer<'_> {
    fn respond(&mut self, line: &str) -> Option<RpcResponse> {
        let request: RpcRequest = match serde_json::from_str(line) {
            Ok(request) => request,
            Err(error) => {
                return Some(RpcResponse::err(
                    Value::Null,
                    ERR_PARSE,
                    format!("parse error: {error}"),
                ));
            }
        };
        let id = request.id?;
        if request.jsonrpc != JSONRPC_VERSION {
            return Some(RpcResponse::err(
                id,
                ERR_INVALID_REQUEST,
                "jsonrpc must be \"2.0\"",
            ));
        }
        Some(match self.handle(&request.method, request.params) {
            Ok(result) => RpcResponse::ok(id, result),
            Err(RequestError::UnknownMethod) => RpcResponse::err(
                id,
                ERR_METHOD_NOT_FOUND,
                format!("unknown method: {}", request.method),
            ),
            Err(RequestError::InvalidParams(error)) => {
                RpcResponse::err(id, ERR_INVALID_PARAMS, format!("invalid params: {error}"))
            }
            Err(RequestError::Review(error)) => {
                RpcResponse::err(id, ERR_REVIEW, describe_error(&error))
            }
        })
    }

    fn handle(&mut self, method: &str, value: Value) -> Result<Value, RequestError> {
        match method {
            "open" => self.open(params(object(value))?).map_err(Into::into),
            "outdated" => {
                let OutdatedParams { snapshot } = params(object(value))?;
                Ok(match &mut self.review {
                    Some(review) => review.is_outdated(snapshot)?,
                    None => true,
                }
                .into())
            }
            "render" => {
                let RenderParams { selection } = params(value)?;
                Ok(self.review()?.render(&selection)?)
            }
            "mutate" => {
                let MutateParams { selection, action } = params(value)?;
                Ok(self.review()?.mutate(&selection, action)?)
            }
            "image" => {
                let ImageParams { selection, side } = params(value)?;
                Ok(self.review()?.image(&selection, side)?)
            }
            "source" => {
                let SourceParams { path } = params(value)?;
                Ok(self.review()?.source(&path)?)
            }
            "changes" => {
                let ChangesParams { if_moved } = params(object(value))?;
                Ok(self.changes(if_moved).map_err(|e| self.explain(e))?)
            }
            _ => Err(RequestError::UnknownMethod),
        }
    }

    fn open(&mut self, params: OpenParams) -> JayResult<Value> {
        if !params.languages.is_empty() {
            jayjay_i18n::set_preferred_languages(&params.languages);
        }
        let opened = LiveReview::open(
            self.path,
            params.change.as_deref(),
            self.session + 1,
            params.snapshot,
        );
        let mut review = match opened {
            Ok(review) => review,
            Err(error) => {
                // A failed open keeps the last review, so the UI can still show it beside the error.
                if let Some(last) = &mut self.review {
                    last.reopen_failed();
                }
                return Err(self.explain(error));
            }
        };
        let selection = LiveReviewSelection {
            session: self.session + 1,
            file: params
                .file
                .and_then(|path| review.file_index(&path))
                .unwrap_or(0),
            options: params.options,
            view: params.view,
        };
        let result = review.render(&selection)?;
        self.session += 1;
        self.review = Some(review);
        Ok(result)
    }

    fn changes(&mut self, if_moved: bool) -> JayResult<Value> {
        // Read before the list, so an operation in between is reported next time.
        let heads = Some(Repo::op_head_ids(self.path)?);
        if if_moved && self.listed_heads == heads {
            return Ok(Value::Null);
        }
        let changes = ReviewableChange::list(self.path)?;
        self.listed_heads = heads;
        Ok(serde_json::json!(changes))
    }

    fn explain(&self, error: JayError) -> JayError {
        if !matches!(error, JayError::RepoNotFound { .. }) {
            return error;
        }
        let git = self.path.ancestors().find(|dir| dir.join(".git").exists());
        JayError::review(match git {
            Some(root) => format!(
                "This is a Git repository without jj, and JayJay reviews jj changes. To use jj alongside Git, run `jj git init --colocate` in {}",
                root.display()
            ),
            None => "This folder is not in a jj repository".to_owned(),
        })
    }

    fn review(&mut self) -> JayResult<&mut LiveReview> {
        self.review
            .as_mut()
            .ok_or_else(|| JayError::review("Open the review first"))
    }
}
