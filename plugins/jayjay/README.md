# JayJay for Claude Code

Lists the jj workspaces a Claude Code session changed and opens them in [JayJay](https://github.com/hewigovens/jayjay).

When Claude edits a file or runs a command that moves a workspace's working copy, that workspace joins the session's list, grouped by repository with the repository's other workspaces. `/jayjay-session` prints the list and opens the **Session workspaces** panel, and `/jayjay-session N` opens row N in JayJay.

## Install

In a Claude Code session:

```
/plugin install jayjay --marketplace hewigovens/jayjay
```

Or from a shell:

```bash
claude plugin marketplace add hewigovens/jayjay
claude plugin install jayjay@jayjay
```

Update later with `claude plugin update jayjay@jayjay`.

## Requirements

- Claude Code 2.1.345 or later.
- JayJay 0.3.26-beta.1 or later, with the `jayjay` command on `PATH`. Opening a workspace from the list works on macOS.
- `jj` on `PATH`.

With an older JayJay the list still fills from Claude's own file edits and from jj operations, but a shell command that only writes files goes unnoticed.

## What it runs

Everything stays on your machine; the plugin sends and fetches nothing.

- `jj workspace list`, read-only, to name a repository's workspaces.
- `jayjay workspace changed`, to find workspaces with files written during a shell command.
- `open jayjay://open?…`, when you pick a row.
- It reads `.jj` metadata to find workspace roots, watches Claude's `Bash`, `Edit`, `Write`, and `NotebookEdit` calls without changing them, and keeps the list of changed workspace roots with the session transcript.

## Settings

`autoOpenPanel` (default `false`) opens the panel by itself when the first changed workspace is listed. Left off, the panel opens only when you run `/jayjay-session`.

## Development

```bash
claude plugin validate plugins/jayjay
claude plugin test plugins/jayjay
```

Raise `version` in `.claude-plugin/plugin.json` by one patch with every change to the plugin; installed copies update only when it moves.
