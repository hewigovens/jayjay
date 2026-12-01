# JayJay dev dependencies. Install with `./scripts/setup.sh` (or `brew bundle`).
# Rust (rustup) and Xcode are not Homebrew-managed — see CONTRIBUTING.md.

brew "jj"          # Jujutsu — the VCS JayJay is a GUI for
brew "just"        # Task runner for this repo
brew "xcbeautify"  # Prettifies xcodebuild output
brew "swiftlint"   # Swift linter (just lint)
brew "swiftformat" # Swift formatter (just format)
brew "gh"          # GitHub CLI — PR status, checks, optional PR creation
brew "node"        # npm for the web workspaces; just lint, just format, and jj fix on web/ need it
brew "cmake"       # wasmtime-c-api-impl's build script installs its headers with cmake (jj-diff's WebAssembly grammars)
brew "llvm"        # clang with the WebAssembly backend Apple's lacks, for the web engine (scripts/build-diff-web.sh, just test-wasm)
brew "pngquant"    # shrinks the Dock and Flock icon PNGs; just release requires it
