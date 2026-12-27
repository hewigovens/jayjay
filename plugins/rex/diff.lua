local ink, muted, blue = "#dce5f4", "#91a1bc", "#92c8ff"
local base, bar = "#121824", "#202b3d"
local colors = {
  Keyword = "#d9a2ff", StringLit = "#a6dda3", Comment = muted,
  Number = "#ffbc83", Type = "#71dad5", Function = blue,
  Property = "#98cdff", Constant = "#ffbc83", Tag = "#75dfc4",
  Operator = "#ef9fc2", Punctuation = "#aebfda",
}
local backgrounds = { removed = "#40242e", added = "#15372f", separator = "#1b2639" }
local highlights = { removed = "#813345", added = "#17604a" }
local accents = { removed = "#ff94a3", added = "#7ce7b5", separator = blue }
local signs = { removed = "−", added = "+", separator = "⋯" }

local function request(self, revision, ...)
  local result, err = rex.exec({
    os.getenv("JAYJAY_REVIEW") or "jayjay-review", "diff", "--revision", revision, ...
  }, { cwd = self.state.repo or self.options.repo, timeout = 10 })
  if result and result.ok then return rex.json.decode(result.stdout) end
  return nil, err or (result and result.stderr) or "Could not load diff"
end

local function load(self, index, refresh)
  local c = self.cache
  c.busy = true
  c.top, c.left = 1, 0
  if refresh then
    local old = c.list and c.list.files[c.index + 1]
    c.list, c.error = request(self, self.options.rev or "@", "--files")
    if old and c.list then
      for i, file in ipairs(c.list.files) do
        if file.path == old.path then index = i - 1 break end
      end
    end
  end
  c.data = nil
  if c.list then
    c.index = index % #c.list.files
    c.cursor = c.index
    local args = { "--index", tostring(c.index) }
    if self.state.split then args[#args + 1] = "--split" end
    c.data, c.error = request(self, c.list.head, unpack(args))
  end
  c.busy = false
  self:redraw()
end

local function key(self, ev)
  local c, k = self.cache, ev.key
  if k == "q" then return self:close() end
  if k == "esc" then
    local dashboard = self.options.dashboard
    if dashboard then
      local listed = rex.session.list_blocks({})
      local origin, current
      for _, block in ipairs(listed and listed.blocks or {}) do
        if block.block_id == dashboard then origin = block.window_id end
        if block.block_id == self.id then current = block.window_id end
      end
      if origin and rex.session.focus_block{ block_id = dashboard } then
        -- Rex for Mac can keep showing a separate tab after the server changes focus.
        if current and current ~= origin and self.options.preview then return self:close() end
        return
      end
    end
    return rex.session.focus_previous_pane{}
  end
  if c.busy then return end
  if k == "r" then return load(self, c.index or 0, true) end
  if not c.list then return end
  if k == "f" then
    self.state.files = not c.visible
    c.focus = self.state.files
  elseif k == "tab" then
    if not c.visible then self.state.files = true end
    c.focus = not c.focus
  elseif k == "]" then return load(self, c.index + 1)
  elseif k == "[" then return load(self, c.index - 1)
  elseif k == "s" then
    self.state.split = not self.state.split
    load(self, c.index)
  elseif c.focus then
    if k == "enter" then
      c.focus = false
      if c.cursor ~= c.index then load(self, c.cursor) end
    elseif k == "j" or k == "down" then
      c.cursor = math.min(c.cursor + 1, #c.list.files - 1)
    elseif k == "k" or k == "up" then
      c.cursor = math.max(0, c.cursor - 1)
    end
  elseif k == "j" or k == "down" then
    c.top = math.min(c.top + 1, c.last or 1)
  elseif k == "k" or k == "up" then
    c.top = math.max(1, c.top - 1)
  elseif k == "right" then
    c.left = c.left + 8
  elseif k == "left" then
    c.left = math.max(0, c.left - 8)
  end
end

local badges = {
  Modified = { "M", blue }, Added = { "A", accents.added }, Removed = { "D", accents.removed },
  Renamed = { "R", "#d9a2ff" }, Copied = { "C", "#71dad5" },
}

local function tail(text, width)
  if width < 1 then return "" end
  if rex.text.width(text) <= width then return text end
  return "…" .. rex.text.truncate_left(text, width - 1)
end

local function draw(self, frame)
  local w, h = frame.width, frame.height
  local c = self.cache
  local function put(x, y, width, text, fg, bg, bold)
    if width <= 0 or x > w or y > h then return 0 end
    local clean = text:gsub("%c", " ")
    local used = rex.text.width(clean)
    if used > width then clean = rex.text.truncate(clean, width) end
    local style = rex.tui.style{fg = fg, bg = bg, bold = bold or false}
    frame:print(x, y, style(clean))
    return used
  end
  local function fill(x, y, width, bg)
    if width > 0 then put(x, y, width, string.rep(" ", width), ink, bg) end
  end
  local function side(x, y, width, row)
    local bg = backgrounds[row.style] or base
    fill(x, y, width, bg)
    local gutter = string.format("%4s %s ", row.newLine or row.oldLine or "", signs[row.style] or " ")
    local offset = put(x, y, width, gutter, accents[row.style] or muted, bg)
    local skip = c.left
    for _, part in ipairs(row.spans or {}) do
      if offset >= width then break end
      local text = part.text:gsub("\t", "    ")
      local size = rex.text.width(text)
      if skip >= size then
        skip = skip - size
      else
        if skip > 0 then text = rex.text.truncate_left(text, size - skip) end
        skip = 0
        local color = highlights[part.style]
        offset = offset + put(x + offset, y, width - offset, text,
          color and "#ffffff" or colors[part.token] or ink, color or bg)
      end
    end
  end
  local list, d = c.list, c.data
  if not list then
    put(1, 1, w, c.error or "Loading diff…", ink, base)
    if c.error then put(1, 2, w, "r reload", muted, bar) end
    return
  end
  local split = self.state.split
  local show = self.state.files
  if show == nil then
    local sidebar = os.getenv("JAYJAY_DIFF_SIDEBAR") or "auto"
    show = sidebar == "show" or (sidebar == "auto" and w >= (split and 130 or 96))
  end
  c.visible = show and w >= 32
  if not c.visible then c.focus = false end
  local sidebar = c.visible and math.min(42, math.max(26, math.floor(w * 0.31))) or 0
  fill(1, 1, w, bar)
  if c.visible then
    local files = list.files
    local cursor = c.focus and c.cursor or c.index
    local height = math.max(1, math.floor((h - 2) / 2))
    local first = math.max(0, math.min(cursor - math.floor(height / 2), #files - height))
    put(2, 1, sidebar - 2, "Files  " .. #files, c.focus and blue or ink, bar, true)
    for y = 2, h - 1 do
      local i = first + math.floor((y - 2) / 2)
      local file = files[i + 1]
      local active = i == cursor
      local bg = active and (c.focus and "#1e3a67" or bar) or "#10131a"
      fill(1, y, sidebar - 1, bg)
      put(sidebar, y, 1, "│", muted, base)
      if file then
        if i == c.index then put(1, y, 1, "▌", blue, bg) end
        if y % 2 == 0 then
          local badge = badges[file.status]
          put(3, y, 1, badge[1], badge[2], bg, true)
          local name = file.path:match("[^/]+$")
          put(5, y, sidebar - 5, tail(name, sidebar - 5), ink, bg, active)
        else
          local right = sidebar - 1
          if file.added + file.removed > 0 then
            local minus, plus = "−" .. file.removed, "+" .. file.added
            right = right - rex.text.width(minus)
            put(right, y, sidebar - right, minus, accents.removed, bg)
            right = right - #plus - 1
            put(right, y, #plus, plus, accents.added, bg)
          end
          local parent = file.path:match("^(.*)/") or ""
          put(5, y, right - 6, tail(parent, right - 6), muted, bg)
        end
      end
    end
  end
  local x, width = sidebar + 1, w - sidebar
  local stats = d and string.format("+%d  −%d ", d.added, d.removed) or ""
  local room = width - rex.text.width(stats)
  put(x, 1, room, "  " .. tail(list.files[c.index + 1].path, room - 3), ink, bar, true)
  if room > 0 and d then put(x + room, 1, width - room, stats, blue, bar, true) end
  local rows = d and d.rows or {}
  local half = math.floor(width / 2)
  c.last = math.max(1, #rows - h + 3)
  local first = math.min(c.top, c.last)
  for y = 2, h - 1 do
    local r = rows[first + y - 2]
    if not r then
      fill(x, y, width, base)
      if y == 2 and c.error then put(x, y, width, c.error, muted, base) end
    elseif r.cells[2] and not r.fullWidth then
      side(x, y, half, r.cells[1])
      put(x + half, y, 1, "│", muted, bar)
      side(x + half + 1, y, width - half - 1, r.cells[2])
    else
      side(x, y, width, r.fullWidth and r.cells[2] or r.cells[1])
    end
  end
  fill(1, h, w, bar)
  local action = c.focus and "↕ choose  Enter open" or "↕ ↔ scroll"
  local hint = string.format(" %d/%d  f Files  Tab focus  %s  [ ] file  s %s  r reload",
    c.index + 1, #list.files, action, split and "unified" or "split")
  if rex.text.width(hint) > w then
    local keys = c.focus and "↕ choose  Enter open" or "[ ] file  s layout  r"
    hint = string.format(" %d/%d  f Files  Tab  %s", c.index + 1, #list.files, keys)
  end
  if rex.text.width(hint) + 18 <= w then hint = hint .. "  Esc Back  q Quit" end
  if rex.text.width(hint) + 10 <= w then hint = hint .. "  " .. list.head:sub(1, 8) end
  put(1, h, w, hint, muted, bar)
end

rex.block_type{
  name = "org.jayjay.review.diff", title = "JayJay Diff",
  options = { repo = "string", rev = "string?", dashboard = "string?", preview = "boolean?" },
  methods = {
    switch = {
      description = "Show another workspace in the diff pane",
      args = { repo = "string" },
      run = function(self, args)
        if self.cache.busy then error("Diff is loading") end
        if args.repo ~= (self.state.repo or self.options.repo) then
          self.state.repo = args.repo
          self.cache.list = nil
        end
        self.cache.focus = false
        load(self, 0, true)
        return {}
      end,
    },
  },
  create = function(self) load(self, 0, true) end,
  key = key, draw = draw,
}
