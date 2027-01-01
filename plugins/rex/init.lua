local function setup(options)
  options = options or {}
  local config = os.getenv("REX_CONFIG")
  local directory = config and config:match("^(.*)/[^/]+$")
    or (os.getenv("XDG_CONFIG_HOME") or os.getenv("HOME") .. "/.config") .. "/rex"
  local helper = options.helper or os.getenv("JAYJAY_REVIEW") or directory .. "/plugins/jayjay/jayjay-review"
  local toggle = require("plugins.jayjay.dashboard")(helper)
  if not rex.plugin then return end

  local diff = options.diff or {}
  local placement = diff.placement or "right"
  local sidebar = diff.sidebar or "auto"
  assert(placement == "right" or placement == "tab", "diff.placement must be right or tab")
  assert(sidebar == "auto" or sidebar == "show" or sidebar == "hide", "diff.sidebar must be auto, show or hide")
  rex.plugin{
    name = "org.jayjay.dashboard", module = "plugins.jayjay.dashboard",
    env = { JAYJAY_REVIEW = helper, JAYJAY_DIFF_PLACEMENT = placement },
  }
  rex.plugin{
    name = "org.jayjay.review.diff", module = "plugins.jayjay.diff",
    env = { JAYJAY_REVIEW = helper, JAYJAY_DIFF_SIDEBAR = sidebar },
  }
  rex.action{
    name = "jayjay_dashboard", title = "JayJay: Workspace Dashboard", category = "jj", run = toggle,
  }
  if options.shortcut ~= false then
    rex.bind(options.shortcut or "alt+cmd+j", function(ctx, ev)
      if ev.action ~= "repeat" then toggle(ctx) end
      return true
    end)
  end
end

return { setup = setup }
