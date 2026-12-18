# JayJay actions for Rex

Command palette actions for [Rex](https://www.superlogical.com/rex) that connect its panes to jj workspaces and JayJay. They watch files, not an agent's tool calls, so they work with any agent or shell.

- **JayJay: Session Workspaces…** lists the jj workspaces of the repositories this session's panes work in, with those written to in the last 12 hours first, and shows the one you pick in JayJay.
- **jj: Open Workspace…** opens a tab in a workspace of the focused pane's repository, or creates one from `trunk()` when you type a new name.
- **JayJay: Review Notes…** lists the review notes on the focused pane's working-copy change and shows the picked note's file in JayJay.

## Install

The actions are one Lua file. Rex has no plugin manager: it loads `init.lua` from its configuration directory, and `init.lua` loads the file with `require`.

1. Check the [requirements](#requirements):

   ```bash
   jayjay --version
   jj --version
   ```

2. Download the file beside `init.lua`. The directory is `~/.config/rex`, or `$XDG_CONFIG_HOME/rex` when that variable is set:

   ```bash
   mkdir -p ~/.config/rex
   curl -fsSL https://raw.githubusercontent.com/hewigovens/jayjay/main/plugins/rex/jayjay.lua -o ~/.config/rex/jayjay.lua
   ```

3. Load it from `init.lua`. This adds the line once and creates the file when it is missing:

   ```bash
   grep -qxF 'require("jayjay")' ~/.config/rex/init.lua 2>/dev/null || echo 'require("jayjay")' >> ~/.config/rex/init.lua
   ```

4. Make Rex read the configuration again:

   ```bash
   rex config reload
   ```

5. Confirm the three actions are there:

   ```bash
   rex actions | grep -E 'jayjay_|jj_workspace'
   ```

   If nothing is listed, `rex config check` ends with the error that stopped the file from loading.

Open the command palette in a pane that sits inside a jj repository and type `JayJay` or `jj` to find the actions.

### Update

Run the `curl` command of step 2 again, then `rex config reload`.

### Uninstall

Delete `~/.config/rex/jayjay.lua`, remove the `require("jayjay")` line from `init.lua`, and run `rex config reload`.

## Requirements

- JayJay 0.3.26-beta.1 or later, with the `jayjay` command on `PATH`.
- `jj` on `PATH`.
- macOS or Linux, with JayJay installed on the machine whose Rex server loads the file.
- A session on that machine. Rex for Mac runs actions on the Mac even when the session is on a remote host, so the actions refuse a remote session instead of running `jj` in the wrong place.

## Options

Session Workspaces takes `hours`, the window that counts as recently changed. Bind a key to use another one:

```lua
rex.bind("ctrl+b>w", "jayjay_session_workspaces", { hours = 2 })
```
