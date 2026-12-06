#!/usr/bin/env bash
# Sourced by the release scripts that move JayJay's open pull request in another package repository to the released version.

# Prints "<number> <fork> <branch>" for the token account's open pull request that changes the package path, or nothing.
open_package_pr() {
  gh pr list --repo "$1" --author @me --state open \
    --json number,files,headRefName,headRepository,headRepositoryOwner \
    --jq "first(.[] | select(any(.files[]; .path | startswith(\"$2/\"))) | \"\(.number) \(.headRepositoryOwner.login)/\(.headRepository.name) \(.headRefName)\")"
}

# The package repositories are large, so only the package's own path is checked out.
clone_pr_branch() {
  local fork=$1 branch=$2 path=$3 checkout=$4
  git clone --quiet --depth 1 --filter=blob:none --sparse --branch "$branch" "https://github.com/$fork.git" "$checkout"
  git -C "$checkout" sparse-checkout set "$path"
}

# Pushes the checkout's changes to the pull request branch, then sets one field of the pull request; DRY_RUN=1 prints both instead.
update_pr() {
  local checkout=$1 message=$2 upstream=$3 number=$4 field=$5 account login id
  git -C "$checkout" add --all
  if [[ -n ${DRY_RUN:-} ]]; then
    git -C "$checkout" diff --cached
    echo "PATCH $upstream#$number $field"
    return
  fi
  if ! git -C "$checkout" diff --cached --quiet; then
    account=$(gh api user --jq '"\(.login) \(.id)"')
    read -r login id <<<"$account"
    git -C "$checkout" -c user.name="$login" -c user.email="$id+$login@users.noreply.github.com" commit --quiet -m "$message"
    gh auth setup-git
    git -C "$checkout" push --quiet
  fi
  # `gh pr edit` also queries reviewer metadata, which a public_repo token may not read.
  gh api --method PATCH "repos/$upstream/pulls/$number" --silent --raw-field "$field"
}
