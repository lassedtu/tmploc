#!/usr/bin/env bash
# The tmploc provider for GitHub.
#
# Empty query: unread notifications, then the open pull requests that
# wait for your review, then your own open pull requests.
# "OWNER/REPO": that repository.
# Other text: repositories that match.
set -uo pipefail

query=$(jq -r '.query // ""')

message() {
  jq -n --arg m "$1" '{message: $m, items: []}'
  exit 0
}

command -v gh >/dev/null || message "Install the GitHub CLI (gh) to use this extension."
command -v jq >/dev/null || message "Install jq to use this extension."
gh auth token >/dev/null 2>&1 || message "Run \"gh auth login\" in a terminal first."

# A JSON item with one "open" action and a "copy URL" action.
# Input: objects with title, subtitle, url, id, icon.
to_items='map({
  id: .id,
  title: .title,
  subtitle: .subtitle,
  icon: .icon,
  actions: [
    {type: "open", title: "Open in Browser", target: .url},
    {type: "copy", title: "Copy URL", text: .url}
  ]
})'

# Prints the text if it is a JSON array, or else an empty array.
json_list() {
  if jq -e 'type == "array"' >/dev/null 2>&1 <<<"$1"; then
    printf '%s' "$1"
  else
    printf '[]'
  fi
}

if [[ -z $query ]]; then
  # The API URL of a notification subject becomes a web URL.
  notifications=$(gh api 'notifications?per_page=10' --jq '[.[] | {
      id: ("n" + .id),
      title: .subject.title,
      subtitle: ("Notification · " + .repository.full_name + " · " + (.reason | gsub("_"; " "))),
      icon: "mail-unread",
      url: ((.subject.url // .repository.html_url)
        | sub("^https://api.github.com/repos/"; "https://github.com/")
        | sub("/pulls/"; "/pull/"))
    }]' 2>/dev/null)
  reviews=$(gh search prs --review-requested=@me --state=open --limit 10 \
      --json number,title,url,repository \
      --jq '[.[] | {id: ("r" + .url), title: .title,
        subtitle: ("Review requested · " + .repository.nameWithOwner + " #" + (.number | tostring)),
        icon: "mail-mark-important", url: .url}]' 2>/dev/null)
  mine=$(gh search prs --author=@me --state=open --limit 10 \
      --json number,title,url,repository \
      --jq '[.[] | {id: ("p" + .url), title: .title,
        subtitle: ("Your pull request · " + .repository.nameWithOwner + " #" + (.number | tostring)),
        icon: "vcs-pull-request", url: .url}]' 2>/dev/null)
  jq -n --argjson a "$(json_list "$notifications")" --argjson b "$(json_list "$reviews")" \
    --argjson c "$(json_list "$mine")" \
    "{items: ((\$a + \$b + \$c) | $to_items)}
     | if (.items | length) == 0 then .message = \"Nothing waits for you on GitHub.\" else . end"
  exit 0
fi

# "owner/repo" opens the repository.
direct='[]'
if [[ $query =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]]; then
  direct=$(jq -n --arg q "$query" '[{id: ("d" + $q), title: $q,
    subtitle: "Open the repository", icon: "folder-remote",
    url: ("https://github.com/" + $q)}]')
fi
repos=$(gh search repos --limit 8 \
    --json fullName,description,url,stargazersCount \
    --jq '[.[] | {id: .fullName, title: .fullName,
      subtitle: ([(.description // "" | select(. != "")), ("★ " + (.stargazersCount | tostring))] | join(" · ")),
      icon: "folder-remote", url: .url}]' -- "$query" 2>/dev/null)
web=$(jq -n --arg q "$query" '[{id: "web", title: ("Search GitHub for \"" + $q + "\""),
  subtitle: "Open the search in the browser", icon: "system-search",
  url: ("https://github.com/search?q=" + ($q | @uri))}]')
jq -n --argjson a "$direct" --argjson b "$(json_list "$repos")" --argjson c "$web" \
  "{items: ((\$a + \$b + \$c) | $to_items)}"
