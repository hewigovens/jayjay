-- Palette actions for jj workspaces, recently changed workspaces, and JayJay review notes.

local terminal = "com.superlogical.terminal"
local shell = "com.superlogical.terminal.shell"

-- The server may start with a bare PATH, so the usual install locations come first.
local home = os.getenv("HOME") or ""
local path = table.concat({
  home .. "/.local/bin",
  home .. "/.cargo/bin",
  "/opt/homebrew/bin",
  "/usr/local/bin",
  os.getenv("PATH") or "/usr/bin:/bin",
}, ":")

local function try(argv, cwd, timeout)
  local result, err = rex.exec(argv, { cwd = cwd, env = { PATH = path }, timeout = timeout or 20 })
  if result == nil then return nil, err end
  if not result.ok then
    local message = result.stderr ~= "" and result.stderr or result.stdout
    return nil, (message:gsub("%s+$", ""))
  end
  return result.stdout
end

local function run(argv, cwd, timeout)
  local stdout, err = try(argv, cwd, timeout)
  if stdout == nil then error(argv[1] .. ": " .. err, 0) end
  return stdout
end

local function pick(prompt)
  if not rex.ui then error("This Rex server is too old for palette prompts; restart it on the current version", 0) end
  local choice, why, detail = rex.ui.pick(prompt)
  if choice == nil and why ~= "cancelled" then error("No answer: " .. why .. " " .. (detail or ""), 0) end
  return choice
end

local function trim(text)
  return (text:gsub("^%s+", ""):gsub("%s+$", ""))
end

-- The foreground program's directory covers an agent that never told the shell where it works; the shell reports its own as a file:// URL.
local function block_directory(block_id)
  local process = rex.block.call(terminal, "process", { block_id = block_id })
  local foreground = process and process.foreground
  if foreground and foreground.cwd and foreground.cwd ~= "" then return foreground.cwd end
  local reported = rex.block.call(terminal, "pwd", { block_id = block_id })
  if not reported or not reported.pwd or reported.pwd == "" then return nil end
  local directory = reported.pwd:gsub("^file://[^/]*", "")
  return (directory:gsub("%%(%x%x)", function(hex) return string.char(tonumber(hex, 16)) end))
end

-- Rex for Mac runs an action on the Mac even when the session is on another host, where these commands would reach the wrong machine.
local function require_local_session(ctx)
  if ctx.server then
    error("This action needs a session on this computer; this one is on " .. tostring(ctx.server), 0)
  end
end

local function workspace_root(ctx)
  require_local_session(ctx)
  local directory = block_directory(ctx.block_id)
  if not directory then error("The focused pane has no working directory", 0) end
  return trim(run({ "jj", "--ignore-working-copy", "root" }, directory))
end

local function workspaces(root)
  local template = 'name ++ "\\t" ++ if(root, root, "") ++ "\\t" ++ target.change_id().shortest(8)'
    .. ' ++ "\\t" ++ target.description().first_line() ++ "\\n"'
  local listed = run({ "jj", "--ignore-working-copy", "workspace", "list", "-T", template }, root)
  local found = {}
  for line in listed:gmatch("[^\n]+") do
    local name, directory, change, description = line:match("^([^\t]*)\t([^\t]*)\t([^\t]*)\t(.*)$")
    if name and directory ~= "" then
      found[#found + 1] = { name = name, root = directory, change = change, description = description }
    end
  end
  return found
end

local function subtitle(workspace)
  return workspace.description ~= "" and workspace.description or "(no description set)"
end

local function open_tab(directory, label)
  local window, err = rex.session.new_window{
    window_label = label,
    layout = rex.layout.block{ flavor = shell, options = { cwd = directory } },
  }
  if window == nil then error(err, 0) end
  return { window_id = window.window_id, cwd = directory }
end

local function create_workspace(found, root, name)
  if not name:match("^[%w][%w._-]*$") then
    error("A workspace name uses letters, digits, dots, dashes, and underscores", 0)
  end
  -- Siblings sit beside the default workspace, wherever the action was run from.
  local base = root
  for _, workspace in ipairs(found) do
    if workspace.name == "default" then base = workspace.root end
  end
  local directory = base:gsub("/[^/]+/?$", "") .. "/" .. name
  run({ "jj", "workspace", "add", "--name", name, "-r", "trunk()", directory }, base, 60)
  return directory
end

-- `fields` is a list of { key, value } pairs so the link keeps their order.
local function open_in_jayjay(root, fields)
  local function encoded(text)
    return (text:gsub("[^%w%-%._~]", function(char) return string.format("%%%02X", char:byte()) end))
  end
  local url = "jayjay://open?path=" .. encoded(root)
  for _, field in ipairs(fields) do
    url = url .. "&" .. field[1] .. "=" .. encoded(field[2])
  end
  local opener = run({ "uname" }):match("Darwin") and "open" or "xdg-open"
  run({ opener, url }, root)
end

rex.action{
  name = "jj_workspace",
  title = "jj: Open Workspace…",
  description = "Open a tab in a jj workspace of the focused pane's repository, or type a new name to create one from trunk",
  category = "jj",
  keywords = "jujutsu jayjay sibling",
  args = { name = "string?" },
  run = function(ctx, args)
    local root = workspace_root(ctx)
    local found = workspaces(root)
    local choice = args.name and { text = args.name }
    if not choice then
      local items = {}
      for _, workspace in ipairs(found) do
        items[#items + 1] = {
          id = workspace.name,
          title = workspace.name,
          subtitle = subtitle(workspace),
          detail = workspace.change .. (workspace.root == root and " · here" or ""),
          icon = "folder",
        }
      end
      choice = pick{
        title = "jj workspace",
        placeholder = "Filter, or type a new workspace name",
        confirm = "Open",
        items = items,
        allow_other = true,
      }
      if choice == nil then return end
    end
    local name = trim(type(choice) == "table" and choice.text or choice)
    for _, workspace in ipairs(found) do
      if workspace.name == name then return open_tab(workspace.root, name) end
    end
    return open_tab(create_workspace(found, root, name), name)
  end,
}

-- Every workspace of the repositories this session's panes work in, those with files written since `since` first.
local function session_workspaces(since)
  local listed, err = rex.session.list_blocks()
  if listed == nil then error(err, 0) end
  local changed, others, covered = {}, {}, {}
  for _, block in ipairs(listed.blocks or {}) do
    local directory = block.creator_name == terminal and block_directory(block.block_id)
    local root = directory and try({ "jj", "--ignore-working-copy", "root" }, directory)
    root = root and trim(root)
    if root and not covered[root] then
      covered[root] = true
      local written = {}
      for line in run({ "jayjay", "workspace", "changed", "--since", since, "--repo", root }, root):gmatch("[^\n]+") do
        written[line] = true
      end
      local found = workspaces(root)
      local repository = root
      for _, workspace in ipairs(found) do
        if workspace.name == "default" then repository = workspace.root end
      end
      for _, workspace in ipairs(found) do
        covered[workspace.root] = true
        workspace.repository = repository:match("[^/]+$") or repository
        local group = written[workspace.root] and changed or others
        group[#group + 1] = workspace
      end
    end
  end
  return changed, others
end

rex.action{
  name = "jayjay_session_workspaces",
  title = "JayJay: Session Workspaces…",
  description = "List the jj workspaces of the repositories this session's panes work in, recently changed ones first, and show the picked one in JayJay",
  category = "jj",
  keywords = "jujutsu changed agent sibling",
  args = { hours = "number?" },
  run = function(ctx, args)
    require_local_session(ctx)
    local hours = args.hours or 12
    local changed, others = session_workspaces(string.format("%.0f", (os.time() - hours * 3600) * 1000))
    local items = {}
    for _, group in ipairs({ changed, others }) do
      for _, workspace in ipairs(group) do
        items[#items + 1] = {
          id = workspace.root,
          title = workspace.name,
          subtitle = subtitle(workspace),
          detail = workspace.repository .. " · " .. workspace.change .. (group == changed and " · changed" or ""),
          icon = "folder",
        }
      end
    end
    local picked = pick{
      title = #items == 0 and "No jj workspaces in this session's panes" or "Session workspaces",
      placeholder = "Filter workspaces",
      confirm = "Show in JayJay",
      items = items,
    }
    if picked == nil then return end
    open_in_jayjay(picked, {})
    return { workspace = picked }
  end,
}

rex.action{
  name = "jayjay_review_notes",
  title = "JayJay: Review Notes…",
  description = "List the review notes on the focused pane's working-copy change and show the picked one's file in JayJay",
  category = "jj",
  keywords = "jujutsu review feedback",
  run = function(ctx)
    local root = workspace_root(ctx)
    local listed = run({ "jayjay", "review", "notes", "--repo", root, "--format", "json" }, root, 60)
    local parsed, err = rex.json.decode(listed)
    if parsed == nil then error("jayjay review notes: " .. err, 0) end
    local items, paths = {}, {}
    for _, entry in ipairs(parsed.notes or {}) do
      local note = entry.note
      paths[note.id] = note.path
      items[#items + 1] = {
        id = note.id,
        title = note.body:match("[^\n]*"),
        subtitle = note.path .. ":" .. tostring(note.line),
        detail = entry.status,
        icon = "document",
      }
    end
    local picked = pick{
      title = #items == 0 and "No review notes on this change" or "Review notes",
      placeholder = "Filter notes",
      confirm = "Show in JayJay",
      items = items,
    }
    if picked == nil then return end
    open_in_jayjay(root, { { "change", "@" }, { "file", paths[picked] } })
    return { note = picked, path = paths[picked] }
  end,
}
