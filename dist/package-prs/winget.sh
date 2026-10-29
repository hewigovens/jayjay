#!/usr/bin/env bash
# Moves the open hewig.JayJay pull request to the released manifests; without one, tells the job to open a new pull request.
set -euo pipefail
source "$(dirname "$0")/common.sh"

version=$1 manifests=$2
upstream=microsoft/winget-pkgs package=manifests/h/hewig/JayJay

pr=$(open_package_pr "$upstream" "$package")
if [[ -z $pr ]]; then
  echo 'submit=true' >>"$GITHUB_OUTPUT"
  exit
fi
read -r number fork branch <<<"$pr"
details=$(gh pr view "$number" --repo "$upstream" --json title,files --jq '"\(.files[0].path | split("/")[4]) \(.title)"')
submitted=${details%% *} title=${details#* }

checkout=$(mktemp -d)
trap 'rm -rf "$checkout"' EXIT
clone_pr_branch "$fork" "$branch" "$package" "$checkout"
rm -rf "${checkout:?}/$package/$submitted"
cp -R "$manifests/$package/$version" "$checkout/$package/$version"
update_pr "$checkout" "Update hewig.JayJay to $version" "$upstream" "$number" "title=${title//$submitted/$version}"
echo 'submit=false' >>"$GITHUB_OUTPUT"
