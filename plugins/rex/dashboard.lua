-- Dashboard and palette actions for jj workspaces, recently changed workspaces, and JayJay review notes.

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
  if result == nil then return nil, err, true end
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

local function workspaces(root, details)
  local fields = 'name ++ "\\t" ++ if(root, root, "") ++ "\\t" ++ target.change_id().shortest(8)'
    .. ' ++ "\\t" ++ if(target.conflict(), "!", "") ++ "\\t"'
  local stats = ' ++ target.diff().stat().files().len() ++ " " ++ target.diff().stat().total_added()'
    .. ' ++ " " ++ target.diff().stat().total_removed() ++ " " ++ target.committer().timestamp().ago()'
  local template = fields .. (details and stats or "") .. ' ++ "\\t" ++ target.description().first_line() ++ "\\n"'
  local listed, err = try({ "jj", "--ignore-working-copy", "workspace", "list", "-T", template }, root)
  -- Older jj versions may lack the diff statistics template methods.
  if not listed and details then return workspaces(root, false) end
  if not listed then return nil, err end
  local found = {}
  for line in listed:gmatch("[^\n]+") do
    local name, directory, change, conflict, summary, description =
      line:match("^([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t(.*)$")
    if name and directory ~= "" then
      local files, added, removed, age = summary:match("^(%d+) (%d+) (%d+) (.*)$")
      found[#found + 1] = {
        name = name, root = directory, change = change,
        conflict = conflict == "!", description = description,
        files = tonumber(files), added = added, removed = removed, age = age,
      }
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
  if not window then return nil, err end
  return { window_id = window.window_id, cwd = directory }
end

local function repository_root(found, root)
  for _, workspace in ipairs(found) do
    if workspace.name == "default" then return workspace.root end
  end
  return root
end

local function create_workspace(base, name)
  if not name:match("^[%w][%w._-]*$") then
    return nil, "Use letters, digits, dots, dashes and underscores"
  end
  local directory = base:gsub("/[^/]+/?$", "") .. "/" .. name
  local result, err = try({ "jj", "workspace", "add", "--name", name, "-r", "trunk()", directory }, base, 60)
  if not result then return nil, err end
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
  return try({ opener, url }, root)
end

local helper = os.getenv("JAYJAY_REVIEW") or "jayjay-review"

local function recent_writes(root, since)
  local paths, err, unavailable = try({ helper, "activity", "--since", since }, root)
  if unavailable then
    return try({ "jayjay", "workspace", "changed", "--since", since, "--repo", root }, root)
  end
  return paths, err
end

-- Only local terminal paths make sense to jj running on this host.
local function session_workspaces(id, hours)
  local since = string.format("%.0f", (os.time() - (hours or 12) * 3600) * 1000)
  local listed, err = rex.session.list_blocks({})
  if not listed then return nil, err end
  local host
  for _, block in ipairs(listed.blocks or {}) do
    if block.block_id == id then host = block.host_id end
  end
  local rows, others, covered = {}, {}, {}
  for _, block in ipairs(listed.blocks or {}) do
    local directory = block.creator_name == terminal and host == block.host_id
      and block_directory(block.block_id)
    local root = directory and try({ "jj", "--ignore-working-copy", "root" }, directory)
    root = root and trim(root)
    if root and not covered[root] then
      covered[root] = true
      local written = {}
      local paths, reason = recent_writes(root, since)
      if not paths then return nil, reason end
      for line in paths:gmatch("[^\n]+") do
        written[line] = true
      end
      local found, list_error = workspaces(root, rex.block_type ~= nil)
      if not found then return nil, list_error end
      local repository = repository_root(found, root)
      for _, workspace in ipairs(found) do
        covered[workspace.root] = true
        workspace.base = repository
        workspace.repository = repository:match("[^/]+$") or repository
        workspace.changed = written[workspace.root]
        local group = workspace.changed and rows or others
        group[#group + 1] = workspace
      end
    end
  end
  for _, workspace in ipairs(others) do rows[#rows + 1] = workspace end
  return rows
end

-- Rex loads this module once in the config and separately in the block process.
local dashboard = "org.jayjay.dashboard"

if rex.block_type then
  local base, bar, selection = "#10131a", "#1a2230", "#1e3a67"
  local ink, muted, blue = "#e4e9f2", "#97a0af", "#93c5fd"
  local green, red, amber = "#77e887", "#ff7a73", "#fbbf54"

  local function refresh(self)
    local cache = self.cache
    if cache.loading then return end
    cache.loading = true
    local rows, err = session_workspaces(self.id)
    cache.loading = false
    cache.error = err
    cache.rows = rows or {}
    cache.index = 1
    local first = cache.rows[1]
    cache.repository = first and first.repository
    for i, row in ipairs(cache.rows) do
      if row.base ~= first.base then cache.repository = nil end
      if row.root == self.state.root then cache.index = i end
    end
    if cache.rows[1] then self.state.root = cache.rows[cache.index].root end
    self:redraw()
  end

  local use_tab = os.getenv("JAYJAY_DIFF_PLACEMENT") == "tab"

  local function open_diff(self, row, tab)
    local pane = self.state.diff
    if not tab and pane then
      local listed, err = rex.session.list_blocks({})
      if not listed then return err end
      local windows = {}
      for _, block in ipairs(listed.blocks) do
        windows[block.block_id] = block.window_id
      end
      if windows[pane] and windows[pane] == windows[self.id] then
        local result, why = rex.block.call("org.jayjay.review", "switch", { block_id = pane, repo = row.root })
        if not result then return why end
        local _, focus_error = rex.session.focus_block{ block_id = pane }
        return focus_error
      end
    end
    local layout = rex.layout.block{
      flavor = "org.jayjay.review.diff",
      options = { repo = row.root, dashboard = self.id, preview = tab },
    }
    if tab then
      local _, err = rex.session.new_window{ window_label = row.name .. " · Diff", layout = layout }
      return err
    end
    local split, err = rex.session.new_split{
      anchor_id = self.id, direction = "horizontal", side = "after", ratio = 0.36,
      focus = true, layout = layout,
    }
    if split then self.state.diff = split.block_ids[1] end
    return err
  end

  local function key(self, ev)
    local cache = self.cache
    local rows = cache.rows
    if ev.key == "q" then return self:close() end
    if ev.key == "esc" then
      if self.options.origin then
        local focused = rex.session.focus_block{ block_id = self.options.origin }
        if focused then return end
      end
      return rex.session.focus_previous_pane{}
    end
    if ev.key == "r" then return refresh(self) end
    if not rows or #rows == 0 then return end
    local row = rows[cache.index]
    cache.error = nil
    local up = ev.key == "up" or ev.key == "k"
    if up or ev.key == "down" or ev.key == "j" then
      cache.index = math.max(1, math.min(#rows, cache.index + (up and -1 or 1)))
      self.state.root = rows[cache.index].root
    elseif ev.key == "d" or ev.key == "shift+d" then
      if cache.opening then return end
      cache.opening = true
      cache.error = open_diff(self, row, (ev.key == "shift+d") ~= use_tab)
      cache.opening = false
    elseif ev.key == "enter" then
      local _, err = open_in_jayjay(row.root, {})
      cache.error = err
    elseif ev.key == "t" or ev.key == "n" then
      local directory, name = row.root, row.name
      if ev.key == "n" then
        name = self:input{ title = "New workspace from trunk()" }
        if not name then return end
        name = trim(name)
        directory, cache.error = create_workspace(row.base, name)
        if not directory then return end
        self.state.root = directory
        refresh(self)
      end
      local _, err = open_tab(directory, name)
      cache.error = err
    end
  end

  local function draw(self, frame)
    local cache, w, h = self.cache, frame.width, frame.height
    local rows = cache.rows or {}
    local function put(x, y, text, fg, bg, bold, limit)
      local room = math.min(limit or w, w - x + 1)
      if room <= 0 or x < 1 or y > h then return end
      text = text:gsub("%c", " ")
      if rex.text.width(text) > room then
        text = rex.text.truncate(text, room - 1) .. "…"
      end
      local style = rex.tui.style{ fg = fg, bg = bg, bold = bold or false }
      frame:print(x, y, style(text))
    end
    local blank = string.rep(" ", w)
    local footer = h >= 7 and 2 or 0
    for y = 1, h do
      put(1, y, blank, ink, (y == 1 or y > h - footer) and bar or base)
    end
    local count = tostring(#rows)
    put(2, 1, "JayJay", blue, bar, true)
    put(10, 1, "Workspaces", ink, bar, true)
    if w >= 24 then put(21, 1, count, blue, bar, true) end
    if cache.repository and w >= 36 then
      local name = cache.repository
      put(math.max(26, w - rex.text.width(name)), 1, name, muted, bar)
    end
    if #rows == 0 then
      put(2, 3, cache.error or (cache.rows and "No jj workspaces in this session" or "Loading…"), muted, base)
      return
    end

    local available = h - 1 - footer
    local stride = available >= #rows * 3 and 3 or (available >= 4 and 2 or 1)
    local visible = math.floor(available / stride)
    local first = math.max(1, math.min(cache.index - math.floor(visible / 2), #rows - visible + 1))
    for i = first, math.min(first + visible - 1, #rows) do
      local row = rows[i]
      local y = 2 + (i - first) * stride
      local active = i == cache.index
      local bg = active and selection or base
      local secondary = active and "#c3d6ef" or muted
      if active then
        for line = y, y + math.min(1, stride - 1) do
          put(1, line, blank, ink, bg)
          put(1, line, "▌", blue, bg, true)
        end
      end
      put(3, y, row.conflict and "!" or (row.changed and "●" or "○"),
        row.conflict and amber or (row.changed and blue or muted), bg, true)
      local right = w
      local function suffix(text, color)
        local x = right - rex.text.width(text)
        if x < 16 then return end
        put(x, y, text, color, bg)
        right = x - 1
      end
      if row.files == 0 then
        suffix("Empty", secondary)
      elseif row.files then
        if w >= 24 + #row.added + #row.removed then
          local function delta(sign, value, color)
            local text = sign .. value
            suffix(string.rep(" ", w >= 64 and math.max(0, 5 - #value) or 0) .. text, color)
          end
          delta("−", row.removed, red)
          delta("+", row.added, green)
        end
        if right >= 38 then suffix(row.files .. (row.files == 1 and " file " or " files "), secondary) end
      end
      if row.conflict then suffix("Conflict ", amber) end
      local name = row.name
      put(5, y, name, ink, bg, true, right - 5)
      local repoX = 7 + rex.text.width(name)
      if not cache.repository and repoX + rex.text.width(row.repository) < right then
        put(repoX, y, row.repository, secondary, bg)
      end
      if stride > 1 then
        local edge = w
        if row.age and w >= 60 then
          edge = w - rex.text.width(row.age) - 2
          put(edge + 2, y + 1, row.age, secondary, bg)
        end
        put(5, y + 1, row.change, blue, bg)
        local start = 6 + rex.text.width(row.change)
        put(start, y + 1, subtitle(row), secondary, bg, false, edge - start)
      end
    end
    if footer > 0 then
      if cache.error then
        put(2, h - 1, cache.error, amber, bar)
      else
        put(2, h - 1, "●", blue, bar)
        local marker = w >= 31 and 21 or 10
        put(4, h - 1, w >= 31 and "Written in 12h" or "12h", muted, bar)
        put(marker, h - 1, "!", amber, bar, true)
        put(marker + 2, h - 1, "Conflict", muted, bar)
        local position = cache.index .. "/" .. #rows
        if w >= 40 then put(w - #position, h - 1, position, muted, bar) end
      end
      put(2, h, use_tab and "d Tab" or "d Pane", blue, bar, true)
      put(10, h, use_tab and "D Pane ↵ JayJay" or "D Tab  ↵ JayJay", ink, bar)
      if w >= 33 then put(27, h, "t Shell", ink, bar) end
      if w >= 40 then put(36, h, "n New", ink, bar) end
      if w >= 51 then put(43, h, "r Refresh", ink, bar) end
      if w >= 69 then put(54, h, "Esc Back  q Quit", muted, bar) end
    end
  end

  rex.block_type{
    name = dashboard,
    title = "JayJay Workspaces",
    options = { origin = "string?" },
    create = function(self)
      self:every(30, refresh)
      refresh(self)
    end,
    key = key,
    draw = draw,
  }
  return
end

local function toggle_dashboard(ctx)
  require_local_session(ctx)
  local listed = assert(rex.session.list_blocks({}))
  local window
  for _, block in ipairs(listed.blocks) do
    if block.block_id == ctx.block_id then window = block.window_id end
  end
  if not window then error("No active pane", 0) end
  for _, block in ipairs(listed.blocks) do
    if block.window_id == window and block.flavor == dashboard then
      return assert(rex.call("block.close", { session_id = ctx.session_id, block_id = block.block_id }))
    end
  end
  return assert(rex.session.new_split{
    anchor_id = ctx.block_id,
    direction = "horizontal",
    side = "after",
    focus = true,
    layout = rex.layout.block{ flavor = dashboard, options = { origin = ctx.block_id } },
  })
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
    local found = assert(workspaces(root))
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
      if workspace.name == name then return assert(open_tab(workspace.root, name)) end
    end
    local directory = assert(create_workspace(repository_root(found, root), name))
    return assert(open_tab(directory, name))
  end,
}

rex.action{
  name = "jayjay_session_workspaces",
  title = "JayJay: Session Workspaces…",
  description = "List the jj workspaces of the repositories this session's panes work in, recently changed ones first, and show the picked one in JayJay",
  category = "jj",
  keywords = "jujutsu changed agent sibling",
  args = { hours = "number?" },
  run = function(ctx, args)
    require_local_session(ctx)
    local rows = assert(session_workspaces(ctx.block_id, args.hours))
    local items = {}
    for _, workspace in ipairs(rows) do
      items[#items + 1] = {
        id = workspace.root,
        title = workspace.name,
        subtitle = subtitle(workspace),
        detail = workspace.repository .. " · " .. workspace.change .. (workspace.changed and " · changed" or ""),
        icon = "folder",
      }
    end
    local picked = pick{
      title = #items == 0 and "No jj workspaces in this session's panes" or "Session workspaces",
      placeholder = "Filter workspaces",
      confirm = "Show in JayJay",
      items = items,
    }
    if picked == nil then return end
    assert(open_in_jayjay(picked, {}))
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
    local listed, failure, unavailable = try({ helper, "notes", "--format", "json" }, root, 60)
    if unavailable then
      listed = run({ "jayjay", "review", "notes", "--repo", root, "--format", "json" }, root, 60)
    elseif not listed then
      error(failure, 0)
    end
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
    assert(open_in_jayjay(root, { { "change", "@" }, { "file", paths[picked] } }))
    return { note = picked, path = paths[picked] }
  end,
}

return function(binary)
  helper = binary
  return toggle_dashboard
end
