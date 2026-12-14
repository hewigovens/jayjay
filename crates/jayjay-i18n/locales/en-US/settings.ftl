settings-window-title = JayJay Settings
settings-page-appearance = Appearance
settings-page-fonts = Fonts
settings-page-diff = Diff & Files
settings-page-workflow = Workflow
settings-page-integrations = Integrations
settings-page-jujutsu = Jujutsu
settings-page-data-privacy = Data & Privacy
settings-page-about = About
settings-search = Search

settings-appearance-system = System
settings-appearance-light = Light
settings-appearance-dark = Dark
settings-language = Language
settings-language-system = System
settings-language-detail = Some system menus and update dialogs change after relaunch.
settings-language-relaunch = Relaunch
settings-colors = Colors
settings-theme = Theme
settings-light-theme = Light theme
settings-dark-theme = Dark theme
settings-theme-used-light = Used when the app appears light.
settings-theme-used-dark = Used when the app appears dark.
settings-wallpaper-tint = Tint window background with wallpaper color
settings-wallpaper-tint-detail = Allow macOS wallpaper tinting in dark mode. Turn off for a flat, neutral background.
settings-wallpaper-tint-unavailable = Wallpaper tinting is available with the { $theme } theme.

settings-interface-font = Interface Font
settings-code-font = Code Font
settings-code-font-detail = Used for diffs, editors, revsets, and identifiers.
settings-font-zoom-hint = Press { $zoom_in } or { $zoom_out } to change the interface and code font sizes, { $reset_zoom } to reset them.
settings-font-family = Family
settings-font-size = Size
settings-font-points = { NUMBER($size) } pt
settings-font-system = System
settings-font-system-mono = System Mono
settings-font-system-default = System default
settings-font-not-installed = { $family } is not installed; using { $fallback }.
settings-my-fonts = My Fonts
settings-coding-fonts = Coding Fonts
settings-other-monospaced = Other Monospaced
settings-line-spacing = Line spacing
settings-ligatures = Ligatures
settings-ligatures-unavailable = { $family } has no ligatures.
settings-system-font = The system font
settings-reset-fonts = Reset Fonts

settings-display = Display
settings-side-by-side = Side-by-side diff
settings-show-all-file-diffs = Show all files' diffs in one list
settings-syntax-aware-diff = Syntax-aware diff
settings-ignore-whitespace = Ignore whitespace changes
settings-tree-view = Tree view for files
settings-hide-reviewed = Hide reviewed files
settings-auto-expand = Auto-expand descriptions
settings-lfs-and-submodules = Git LFS and Submodules
settings-hide-lfs = Hide Git LFS-backed files
settings-show-submodule-changes = Show Git submodule changes

settings-confirmations = Confirmations
settings-confirm-abandon = Confirm before abandoning changes
settings-confirm-workspace-delete = Confirm before deleting a workspace
settings-confirm-drag-rebase = Confirm drag-to-rebase

settings-remotes = Remotes
settings-check-remote-updates = Check remotes for updates
settings-check-remote-updates-detail = Marks Pull when a tracked bookmark changed on its remote. JayJay asks the remote when you return to a repository window, at most every 10 minutes, and never fetches on its own.

settings-notifications = Notifications
settings-notify-background-events = Notify in the background
settings-notify-background-events-detail = Checks open repository windows for remote updates in the background and sends a macOS notification when a window is not active.
settings-notifications-disabled-in-system = Notifications for JayJay are turned off in System Settings.
settings-open-system-settings = Open System Settings

settings-coding-agents = Coding Agents
settings-agent-skill = Integrate with coding agents
settings-agent-skill-detail = Install the JayJay skill to work with review notes and review marks.
settings-agent-skill-agents = Teach Claude Code, Codex, and Cursor how to use JayJay. Applies to all your projects.
settings-agent-skill-cli = The skill requires the jayjay command. Install it in Version Control below.
settings-agent-skill-repair = Update Installation
settings-agent-skill-conflict = A custom or edited skill already exists at { $path }. Move it before installing the JayJay skill.
settings-mcp-server = MCP server
settings-mcp-server-detail = For agents that connect over MCP instead of the command line.
settings-mcp-copy-setup = Copy Setup
settings-mcp-copied-command = Copied. Run it in a terminal.
settings-mcp-copied-config = Copied. Merge it into { $file }.

settings-applications = Applications
settings-editor = Editor
settings-terminal = Terminal
settings-command = Command
settings-app-name = App name
settings-example = e.g. { $example }
settings-ai-commit-message = AI Commit Message
settings-ai-providers = AI Providers
settings-ai-providers-detail = Drag to reorder. The first provider that answers wins.
settings-available = Available
settings-not-available = Not available
settings-version-control = Version Control
settings-jj-tool-config = jj tool configuration
settings-jj-tool-config-detail = diff, edit & merge
settings-copy-jj-tool-config = Copy jj tool configuration
settings-copy-config = Copy Config
settings-cli-unavailable = Unavailable: no home directory
settings-cli-link-missing = Link target is missing: { $target }
settings-cli-links-to = This entry links to { $target }
settings-cli-unknown-file = A file JayJay didn't install is already here
settings-cli-unmanaged = { $reason }; remove it manually if JayJay should manage this command.
settings-forges = Forges
settings-not-signed-in = Not signed in
settings-sign-in-title = Sign In to { $host }
settings-sign-in-detail = Enter this code in your browser to let JayJay use your account.
settings-sign-in-code = Enter { $code } at { $url }
settings-requesting-code = Requesting a sign-in code…
settings-waiting-for-approval = Waiting for approval…
settings-copy-code-and-open = Copy Code & Open Browser

settings-identity = Identity
settings-identity-not-set-up = Not set up
settings-identity-title = Set Up Identity
settings-identity-detail = jj records this name and email on the changes you create.
settings-identity-name = Name
settings-identity-name-placeholder = Your Name
settings-identity-email = Email
settings-loading-config = Loading jj config…
settings-config-not-loaded = jj config has not been loaded.
settings-config-not-found = Config not found

settings-tagline = A native GUI for Jujutsu
settings-version = Version { $version }
settings-version-build = Version { $version } • Build { $build }
settings-love-jayjay = Love JayJay?
settings-sponsor = Sponsor
settings-star-on-github = Star on GitHub
settings-check-updates = Check for updates automatically
settings-update-channel = Update channel
settings-update-stable = Stable
settings-update-beta = Beta

settings-privacy = Privacy
settings-diagnostics = Diagnostics
settings-debug-mode = Debug mode
settings-debug-mode-detail = Logs more detail. Send Feedback attaches the log in Mail, or reveals it for you to attach in other mail apps.
settings-review-data = Review Data
settings-review-data-detail = Review marks and notes are stored on this Mac. Clearing them affects every repository and cannot be undone.
settings-review-marks-and-notes = Review marks and notes
settings-review-summary =
    { $marks ->
        [one] { $marks } mark
       *[other] { $marks } marks
    }, { $notes ->
        [one] { $notes } note
       *[other] { $notes } notes
    }
settings-clear-review-title = Clear all review marks and notes?
settings-clear-review-message = Removes { $summary } for every repository. This cannot be undone.
settings-prune-review = Prune…
settings-prune-review-title = Prune review data?
settings-prune-review-confirm = Prune
settings-prune-review-message = Removes { $summary } that no longer belong to a mutable change in your recent repositories, including all review data for repositories not in that list. This cannot be undone.
settings-prune-review-nothing-title = Nothing to prune
settings-prune-review-nothing = Every review mark and note belongs to a mutable change in your recent repositories.
settings-prune-review-failed-title = Couldn't prune review data
settings-custom = Custom
settings-file-explorer = File Explorer
settings-cli-install-is-not-supported-on = CLI install is not supported on this platform yet
settings-cli-already-installed = CLI Already Installed
settings-cli-installed = CLI Installed
settings-cli-install-failed = CLI Install Failed
settings-cli-binary-not-found-in-app = CLI binary not found in app bundle
settings-cli-not-installed-by-jayjay = { $path } was not installed by JayJay; remove it manually
settings-appimage-not-found = AppImage not found at { $path }
settings-cli-not-on-path-fish = { $dir } is not on your PATH. Add to ~/.config/fish/config.fish: fish_add_path { $dir }
settings-cli-not-on-path = { $dir } is not on your PATH. Add to { $file }: export PATH="{ $dir }:$PATH"
settings-cli-not-executable = CLI binary not executable: { $path }
settings-cli-add-to-rc-fish =
    Add to { $file }:
    fish_add_path { $dir }
settings-cli-add-to-rc =
    Add to { $file }:
    export PATH="{ $dir }:$PATH"
settings-terminal-app-name = App name
settings-terminal-command = Command
settings-terminal-command-powershell = Command (accepts PowerShell arguments)
settings-cli-nothing-installed-at = Nothing is installed at { $path }
settings-cli-already-linked-at = jayjay is already linked at { $path }.
settings-cli-linked-at = jayjay is linked at { $path }.
settings-cli-linked-not-in-path =
    jayjay is linked at { $path }, but the directory is not in your PATH.
    
    { $hint }
settings-cli-was-linked-not-in-path =
    jayjay was linked at { $path }, but the directory is not in your PATH.
    
    { $hint }

settings-page-flock = Flock
settings-flock-title = JayJay Flock
settings-flock-dock-icon = Dock icon
settings-flock-dock-icon-detail = Your selected bird also appears in About.
settings-flock-claim = A small gift for sponsors
settings-flock-unlock = Unlock with GitHub…
settings-flock-verify = Verify sponsorship
settings-flock-verify-detail = A keepsake feather and a few new birds for your Dock.
settings-flock-checking = Checking GitHub sign-in…
settings-flock-another-account = Use another GitHub account…
settings-flock-not-sponsored = We couldn’t find a personal sponsorship for { $login }. Try another account, or become a sponsor to unwrap your gift.
settings-flock-thanks = You helped this bird fly.
settings-flock-feather-title = Flock Feather
settings-flock-keep = Your feather is yours to keep.
settings-flock-replay = Replay feather animation
settings-flock-your-feather = Your feather
settings-flock-privacy-detail = We’ll try your existing GitHub login first. If it can’t confirm your sponsorship, sign-in requests read-only profile access.
settings-flock-sponsor = Become a sponsor
settings-flock-icon-classic = Classic
settings-flock-icon-fish-owl = Fish Owl
settings-flock-icon-golden-pheasant = Golden Pheasant
settings-flock-icon-kingfisher = Kingfisher
settings-flock-icon-flycatcher = Flycatcher
settings-flock-sign-in-failed = GitHub could not verify this sign-in. Try again.
settings-flock-forget = Forget this account
settings-flock-code-enter = Enter sponsor code…
settings-flock-code-title = Enter your sponsor code
settings-flock-code-detail = It’s in your GitHub Sponsors welcome email. No sign-in needed.
settings-flock-code-field = Sponsor code
settings-flock-code-name = Name for your feather
settings-flock-code-unlock = Unlock
settings-flock-code-invalid = That code doesn’t match. Check it and try again.

settings-flock-about-icon = About icon
settings-flock-about-detail = Choose the bird shown in About.
settings-flock-gift-detail = A keepsake feather and a few new birds for About.
settings-repository-windows = Repository windows
settings-repo-tabs = Open repositories and workspaces in tabs
settings-repo-tabs-detail = When off, each one opens in its own window.
settings-workspace-tabs = Open a repository's workspaces in tabs
settings-workspace-tabs-detail = When off, each workspace opens in its own window. Each repository always has its own window.
