use serde_json::json;

use crate::cli::mcp::protocol::{ToolAnnotations, ToolDefinition};

pub(crate) fn tool_definitions() -> Vec<ToolDefinition> {
    let mut tools = review_tools();
    tools.extend(workspace_tools());
    #[cfg(target_os = "macos")]
    tools.extend(app_tools());
    tools
}

fn review_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "review_status",
            description: "Show the review state of every file in the working-copy change (@), or the change `revision` names, including change_id, commit_id, and review marks. Snapshots the working copy.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "revision": { "type": "string", "description": "jj revision naming the one change to act on (default: @)" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(false),
        },
        ToolDefinition {
            name: "review_notes",
            description: "List line-anchored review notes on the working-copy change (@), or the change `revision` names. Snapshots the working copy. New notes are not pushed to you: call this again when the person says they reviewed, and before you report reviewed work as finished.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "revision": { "type": "string", "description": "jj revision naming the one change to act on (default: @)" },
                    "include_resolved": { "type": "boolean", "description": "Include resolved notes (default: false)" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(false),
        },
        ToolDefinition {
            name: "review_add_note",
            description: "Add a review note anchored to a changed line on the working-copy change (@), or the change `revision` names.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "revision": { "type": "string", "description": "jj revision naming the one mutable change to act on (default: @)" },
                    "file": { "type": "string", "description": "File path relative to the repository root" },
                    "line": { "type": "integer", "minimum": 1, "description": "1-based line number in the file" },
                    "side": { "type": "string", "enum": ["new", "old"], "description": "Diff side the note applies to (default: new)" },
                    "message": { "type": "string", "description": "Review note message" }
                },
                "required": ["repo", "file", "line", "message"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(false),
        },
        ToolDefinition {
            name: "review_resolve_note",
            description: "Resolve a review note by its id on the working-copy change (@), or the change `revision` names.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "revision": { "type": "string", "description": "jj revision naming the one change to act on (default: @)" },
                    "id": { "type": "string", "description": "Review note id" }
                },
                "required": ["repo", "id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
        ToolDefinition {
            name: "review_mark",
            description: "Mark a file, or one change group, as agent-reviewed on the working-copy change (@), or the change `revision` names. Requires expected_commit from review_status for the same revision.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "revision": { "type": "string", "description": "jj revision naming the one mutable change to act on (default: @)" },
                    "file": { "type": "string", "description": "File path relative to the repository root" },
                    "expected_commit": { "type": "string", "description": "Commit id reported by review_status when the diff was inspected" },
                    "line": { "type": "integer", "minimum": 1, "description": "1-based changed line whose change group to mark; omit to mark the whole file" },
                    "side": { "type": "string", "enum": ["new", "old"], "description": "Diff side the line is on (default: new)" }
                },
                "required": ["repo", "file", "expected_commit"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
        ToolDefinition {
            name: "review_unmark",
            description: "Drop agent-owned review marks on the working-copy change (@), or the change `revision` names, leaving a person's marks in place.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "revision": { "type": "string", "description": "jj revision naming the one change to act on (default: @)" },
                    "file": { "type": "string", "description": "File path to unmark; omit to clear every agent mark on the change" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
    ]
}

fn workspace_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "workspace_list",
            description: "List the repository's jj workspaces with each one's path, working-copy change ID and description, without snapshotting any working copy.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
        ToolDefinition {
            name: "overview",
            description: "List every lane of mutable work in the repository, as the JayJay Overview window shows them: each lane's changes from head to base, the trunk or other commit it is based on and how far behind trunk that is, the workspaces checked out in it, and what needs attention. Does not snapshot any working copy.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
        ToolDefinition {
            name: "workspace_add",
            description: "Create a sibling jj workspace at ../<name> starting on the given revision (default: trunk()).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "name": { "type": "string", "description": "Workspace name (created at ../<name>)" },
                    "revision": { "type": "string", "description": "Revision the new working copy starts on (default: trunk())" }
                },
                "required": ["repo", "name"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(false),
        },
        ToolDefinition {
            name: "workspace_prune",
            description: "Forget and delete workspaces whose changes are all in trunk(), keeping any workspace with pending work.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "names": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Specific workspace names to prune"
                    },
                    "all": { "type": "boolean", "description": "Prune every workspace except the current one and the store owner" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::destructive(),
        },
        ToolDefinition {
            name: "import_pull_request",
            description: "Import a GitHub pull request or GitLab merge request into a new jj workspace, or report the existing workspace if already imported.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Path to the jj repository" },
                    "url": { "type": "string", "description": "Pull request or merge request URL" },
                    "name": { "type": "string", "description": "Workspace name override" },
                    "dest": { "type": "string", "description": "Workspace directory override, relative to the repository's parent" }
                },
                "required": ["repo", "url"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::remote_write(),
        },
    ]
}

#[cfg(target_os = "macos")]
fn app_tools() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "app_open_repo",
            description: "Open or activate a repository window in the JayJay macOS app, optionally setting the revset, selecting a change, and showing a file.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute local path inside a jj workspace" },
                    "revset": { "type": "string", "description": "Optional revset to display in the graph" },
                    "change": { "type": "string", "description": "Optional jj revision expression to select" },
                    "file": { "type": "string", "description": "Optional repo-relative file path to show" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
        ToolDefinition {
            name: "app_select_change",
            description: "Select a change (and optionally update the revset) in a JayJay macOS repository window.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "change": { "type": "string", "description": "jj revision expression to select" },
                    "repo": { "type": "string", "description": "Optional absolute path of the repository, opened if it has no window (defaults to the front repository)" },
                    "revset": { "type": "string", "description": "Optional revset to set before selecting the change" }
                },
                "required": ["change"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
        ToolDefinition {
            name: "app_show_file",
            description: "Select a file of the currently selected change in a JayJay macOS repository window.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "file": { "type": "string", "description": "File path relative to the workspace root" },
                    "repo": { "type": "string", "description": "Optional absolute path of the repository, opened if it has no window (defaults to the front repository)" }
                },
                "required": ["file"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
        ToolDefinition {
            name: "app_show_overview",
            description: "Open the Overview window of a repository in the JayJay macOS app, which shows every lane of mutable work with its workspaces side by side. Optionally narrow it to the lanes matching a filter and select the lane holding a change. Returns the selected lane's ID, as the overview tool reports it.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Absolute local path inside a jj workspace" },
                    "filter": { "type": "string", "description": "Text narrowing the lanes shown, matched against descriptions, change IDs, bookmarks and workspace names (default: no filter)" },
                    "change": { "type": "string", "description": "Optional jj revision expression naming one change; its lane is selected and its details are shown" }
                },
                "required": ["repo"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::local_write(true),
        },
        ToolDefinition {
            name: "app_get_selection",
            description: "Read the open repository path, revset, selected change IDs, and status from the running JayJay macOS app without launching it or opening a window. Returns {\"open\": false} when the app is not running or has no window for `repo`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repo": { "type": "string", "description": "Optional workspace root path (defaults to the front repository)" }
                },
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only(),
        },
    ]
}
