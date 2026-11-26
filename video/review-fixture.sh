#!/usr/bin/env bash
# Builds the screenshot fixture, then turns the working copy into a described five-file change with one agent-marked file under a fresh empty @.
# Usage: review-fixture.sh <root> <app>
set -euo pipefail

root="$1"
cli="$2/Contents/MacOS/jayjay-cli"
bash scripts/screenshot-fixture.sh "$root" >/dev/null 2>&1
cd "$root/flightdeck"
export JJ_CONFIG="$root/jj-config.toml" JAYJAY_REVIEW_STORE_PATH="$root/review-store.json"
jj describe -m "feat: validate stations and document routing" >/dev/null 2>&1
"$cli" review mark --expected-commit "$(jj log --no-graph -r @ -T commit_id)" --file src/stations.rs >/dev/null
change=$(jj log --no-graph -r @ -T change_id)
jj new >/dev/null 2>&1
# A pending README edit in @ for the take to squash into the reviewed change.
sed -i '' 's/planned routes are cached\./planned routes are cached for an hour./' README.md
jj st >/dev/null
# The agent mark would open the change in review mode; store it off so the take can turn it on.
python3 - "$root/review-store.json" "$change" <<'PY'
import json, sys
path, change = sys.argv[1:]
store = json.load(open(path))
store.setdefault("review_modes", {})[change] = False
json.dump(store, open(path, "w"))
PY
jj log --no-graph -r 'all() ~ root()' \
  -T 'if(divergent, commit_id.short(12), change_id.short(12)) ++ "\t" ++ description.first_line() ++ "\n"' > "$root/rows.tsv"
