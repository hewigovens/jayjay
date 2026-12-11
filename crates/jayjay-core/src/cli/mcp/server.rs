use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::sync::{Mutex, mpsc};
use std::thread;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::jsonrpc::{
    ERR_INVALID_PARAMS, ERR_INVALID_REQUEST, ERR_METHOD_NOT_FOUND, ERR_PARSE, JSONRPC_VERSION,
    RpcRequest, RpcResponse,
};
use super::protocol::negotiate_protocol_version;
use super::tools::{call_tool, tool_definitions};
use crate::{CliCommandOutcome, SyncToken};

const MCP_USAGE: &str = "\
Start a Model Context Protocol (MCP) server over stdio.

Usage: jayjay mcp

Options:
  -h, --help  Print help
";

const SERVER_INSTRUCTIONS: &str = "JayJay MCP server for Jujutsu (jj) review state, sibling workspaces, pull request import, and (on macOS) JayJay window navigation. Review tools snapshot the working copy; serialize them per workspace and call review_status to obtain expected_commit before calling review_mark. The server cannot notify you of new review notes: call review_notes again when the person says they reviewed, and before you report reviewed work as finished.";

pub(crate) fn run_cli(arguments: &[String], version: &str) -> CliCommandOutcome {
    match arguments {
        [] => {}
        [flag] if flag == "-h" || flag == "--help" => {
            return CliCommandOutcome::ok(MCP_USAGE);
        }
        _ => {
            return CliCommandOutcome::err("error: usage: jayjay mcp\n");
        }
    }
    match serve_mcp(io::stdin().lock(), io::stdout(), version) {
        Ok(()) => CliCommandOutcome::ok(""),
        Err(error) => CliCommandOutcome::err(format!("error: mcp stdio failed: {error}\n")),
    }
}

pub fn serve_mcp<R: BufRead, W: Write + Send>(
    reader: R,
    writer: W,
    version: &str,
) -> io::Result<()> {
    let writer = Mutex::new(writer);
    let active = Mutex::new(HashMap::new());
    let (jobs, queue) = mpsc::channel::<ToolJob>();
    thread::scope(|scope| {
        // One worker keeps tool calls serial, so two never snapshot a working copy at once, while the reader stays free to answer pings and cancel.
        let worker = scope.spawn(|| -> io::Result<()> {
            for job in queue {
                let output = (!job.sync.is_canceled())
                    .then(|| call_tool(&job.call.name, job.call.arguments, &job.sync));
                active.lock().unwrap().remove(&job.id.to_string());
                let response = match output {
                    None => continue,
                    Some(Some(output)) => RpcResponse::ok(job.id, output.into_value()),
                    Some(None) => RpcResponse::err(
                        job.id,
                        ERR_INVALID_PARAMS,
                        format!("unknown tool: {}", job.call.name),
                    ),
                };
                match job.reply {
                    Some(reply) => drop(reply.send(response)),
                    None => write_json_line(&writer, &response)?,
                }
            }
            Ok(())
        });
        let session = Session {
            version,
            writer: &writer,
            active: &active,
            jobs,
        };
        let read = reader
            .lines()
            .try_for_each(|line| session.handle_line(line?.trim()));
        drop(session);
        let worked = worker
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("mcp worker thread panicked")));
        read.and(worked)
    })
}

struct ToolJob {
    id: Value,
    call: ToolCallParams,
    sync: SyncToken,
    reply: Option<mpsc::Sender<RpcResponse>>,
}

#[derive(Deserialize)]
struct ToolCallParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

struct Session<'a, W> {
    version: &'a str,
    writer: &'a Mutex<W>,
    active: &'a Mutex<HashMap<String, SyncToken>>,
    jobs: mpsc::Sender<ToolJob>,
}

impl<W: Write> Session<'_, W> {
    fn handle_line(&self, line: &str) -> io::Result<()> {
        if line.is_empty() {
            return Ok(());
        }
        match serde_json::from_str(line) {
            Err(error) => write_json_line(
                self.writer,
                &RpcResponse::err(Value::Null, ERR_PARSE, format!("parse error: {error}")),
            ),
            Ok(Value::Array(batch)) if batch.is_empty() => write_json_line(
                self.writer,
                &RpcResponse::err(Value::Null, ERR_INVALID_REQUEST, "empty batch request"),
            ),
            Ok(Value::Array(batch)) => {
                let responses: Vec<RpcResponse> = batch
                    .into_iter()
                    .filter_map(|message| self.handle_message(message, true))
                    .collect();
                if responses.is_empty() {
                    return Ok(());
                }
                write_json_line(self.writer, &responses)
            }
            Ok(message) => match self.handle_message(message, false) {
                Some(response) => write_json_line(self.writer, &response),
                None => Ok(()),
            },
        }
    }

    fn handle_message(&self, message: Value, in_batch: bool) -> Option<RpcResponse> {
        let request: RpcRequest = match serde_json::from_value(message) {
            Ok(request) => request,
            Err(error) => {
                return Some(RpcResponse::err(
                    Value::Null,
                    ERR_INVALID_REQUEST,
                    format!("invalid request: {error}"),
                ));
            }
        };
        let Some(id) = request.id else {
            if request.method == "notifications/cancelled"
                && let Some(canceled) = request.params.get("requestId")
                && let Some(sync) = self.active.lock().unwrap().get(&canceled.to_string())
            {
                sync.cancel();
            }
            return None;
        };
        if request.jsonrpc != JSONRPC_VERSION {
            return Some(RpcResponse::err(
                id,
                ERR_INVALID_REQUEST,
                "jsonrpc must be \"2.0\"",
            ));
        }
        match request.method.as_str() {
            "initialize" => Some(self.initialize(id, &request.params)),
            "ping" => Some(RpcResponse::ok(id, json!({}))),
            "tools/list" => Some(RpcResponse::ok(id, json!({ "tools": tool_definitions() }))),
            "tools/call" => self.call_tool(id, request.params, in_batch),
            other => Some(RpcResponse::err(
                id,
                ERR_METHOD_NOT_FOUND,
                format!("unknown method: {other}"),
            )),
        }
    }

    fn initialize(&self, id: Value, params: &Value) -> RpcResponse {
        let requested = params.get("protocolVersion").and_then(Value::as_str);
        RpcResponse::ok(
            id,
            json!({
                "protocolVersion": negotiate_protocol_version(requested),
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "jayjay", "version": self.version },
                "instructions": SERVER_INSTRUCTIONS
            }),
        )
    }

    fn call_tool(&self, id: Value, params: Value, in_batch: bool) -> Option<RpcResponse> {
        let call: ToolCallParams = match serde_json::from_value(params) {
            Ok(call) => call,
            Err(error) => {
                return Some(RpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    format!("invalid params: {error}"),
                ));
            }
        };
        let sync = SyncToken::standalone();
        self.active
            .lock()
            .unwrap()
            .insert(id.to_string(), sync.clone());
        let (reply, response) = in_batch.then(mpsc::channel).unzip();
        let job = ToolJob {
            id,
            call,
            sync,
            reply,
        };
        self.jobs.send(job).ok()?;
        response?.recv().ok()
    }
}

fn write_json_line<W: Write>(writer: &Mutex<W>, value: &impl Serialize) -> io::Result<()> {
    let mut writer = writer.lock().unwrap();
    serde_json::to_writer(&mut *writer, value).map_err(io::Error::other)?;
    writer.write_all(b"\n")?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::cli::args;
    use crate::run_app_cli_command;

    fn round_trip(lines: &[&str]) -> Vec<Value> {
        let input = format!("{}\n", lines.join("\n"));
        let mut output = Vec::new();
        serve_mcp(Cursor::new(input.as_bytes()), &mut output, "0.9.0").expect("serve");
        String::from_utf8(output)
            .expect("utf8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("json response"))
            .collect()
    }

    #[test]
    fn cli_help_and_invalid_arguments_return_stable_outcomes() {
        for flag in ["-h", "--help"] {
            let outcome = run_app_cli_command(&args(&["mcp", flag]), "1.0.0").expect("handled");
            assert!(!outcome.is_error());
            assert!(outcome.message.contains("Usage: jayjay mcp"));
        }
        let rejected = run_app_cli_command(&args(&["mcp", "extra"]), "1.0.0").expect("handled");
        assert_eq!(
            rejected,
            CliCommandOutcome::err("error: usage: jayjay mcp\n")
        );
    }

    #[test]
    fn initialize_ping_notifications_and_tools_list_follow_jsonrpc() {
        let responses = round_trip(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2099-01-01"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
        ]);
        assert_eq!(responses.len(), 3);

        assert_eq!(responses[0]["id"], 1);
        assert_eq!(responses[0]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(responses[0]["result"]["serverInfo"]["name"], "jayjay");
        assert_eq!(responses[0]["result"]["serverInfo"]["version"], "0.9.0");

        assert_eq!(responses[1]["id"], 2);
        assert_eq!(responses[1]["result"], json!({}));

        let tools = responses[2]["result"]["tools"]
            .as_array()
            .expect("tools array");
        assert!(!tools.is_empty());
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn invalid_requests_return_jsonrpc_errors_and_bad_tool_args_return_is_error() {
        let protocol_errors = round_trip(&[
            "not json",
            r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"bogus/method"}"#,
        ]);
        assert_eq!(protocol_errors.len(), 3);
        assert_eq!(protocol_errors[0]["error"]["code"], ERR_PARSE);
        assert_eq!(protocol_errors[1]["error"]["code"], ERR_INVALID_REQUEST);
        assert_eq!(protocol_errors[2]["error"]["code"], ERR_METHOD_NOT_FOUND);

        let tool_errors = round_trip(&[
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"no_such_tool","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"review_status","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"review_status","arguments":{"repo":".","unknown":1}}}"#,
        ]);
        assert_eq!(tool_errors.len(), 3);
        assert_eq!(tool_errors[0]["error"]["code"], ERR_INVALID_PARAMS);
        assert_eq!(tool_errors[1]["result"]["isError"], true);
        assert_eq!(tool_errors[2]["result"]["isError"], true);
    }

    #[test]
    fn batch_requests_and_empty_batches_follow_jsonrpc() {
        let responses = round_trip(&[
            "[]",
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"ping"}]"#,
        ]);
        assert_eq!(responses.len(), 2);
        assert_eq!(responses[0]["error"]["code"], ERR_INVALID_REQUEST);
        let batch = responses[1].as_array().expect("batch array");
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0]["id"], 1);
        assert_eq!(batch[1]["id"], 2);
    }
}
