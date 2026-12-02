# Sourced by web-grammars.sh: compiles pinned grammar sources to WebAssembly.
registry="${CARGO_HOME:-$HOME/.cargo}/registry/src"

locked_version() {
  local versions
  versions="$(awk -v name="$1" '$0 == "name = \"" name "\"" { getline; gsub(/version = |"/, ""); print }' "$root/Cargo.lock")"
  if [[ -z "$versions" || "$versions" == *$'\n'* ]]; then
    echo "expected exactly one locked version of $1, found: ${versions:-none}" >&2
    exit 1
  fi
  echo "$versions"
}

# tree-sitter's CLI downloads and caches the WASI SDK it compiles with, and reads the grammar's name from src/grammar.json, which a vendored grammar may lack.
build_wasm() {
  if [[ ! -f "$1/src/grammar.json" && ! -f "$1/grammar.js" ]]; then
    printf '{"name":"%s","rules":{}}\n' "$3" > "$1/src/grammar.json"
  fi
  (cd "$1" && npx -y "tree-sitter-cli@$(locked_version tree-sitter)" build --wasm -o "$2" .)
}
