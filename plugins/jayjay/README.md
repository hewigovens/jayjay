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

## What it runs and sends

Nothing leaves your computer. The plugin makes no network request and contacts no host; the only thing it passes on is a workspace's path, to the three local programs below. Each command is fixed text in the hooks module, with the values in angle brackets filled in.

| Program | Command | Why |
| --- | --- | --- |
| `jj` | `jj --ignore-working-copy --at-op @ --color never -R <workspace> workspace list -T <template>` | Read-only. Names a repository's workspaces with their change, age, file count and description. The template is a fixed string that prints those fields as JSON. |
| `jayjay` | `jayjay workspace changed --help` | Once per session, to learn whether the installed JayJay has the subcommand. |
| `jayjay` | `jayjay workspace changed --since <time> --repo <workspace>` | Read-only. After a shell command, finds the workspaces with files written while it ran. |
| `open` | `open jayjay://open?path=<workspace>` | When you pick a row. Hands the workspace's path to the JayJay app on the same computer, which shows it in that workspace's window. |

It also reads files without writing any: whether a `.jj` folder exists, the `.jj/repo` pointer of a secondary workspace, and the modification time of `.jj/working_copy/checkout`. It watches Claude's `Bash`, `Edit`, `Write`, and `NotebookEdit` calls without changing them, and keeps the list of changed workspace roots in the session's state, saved with the transcript.

## Settings

`autoOpenPanel` (default `false`) opens the panel by itself when the first changed workspace is listed. Left off, the panel opens only when you run `/jayjay-session`.

## Development

```bash
claude plugin validate plugins/jayjay
claude plugin test plugins/jayjay
```

Raise `version` in `.claude-plugin/plugin.json` by one patch with every change to the plugin; installed copies update only when it moves.
