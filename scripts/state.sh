#!/bin/sh
# Prints the factory's state in the current project: settings, unfinished jobs, backlog, active watches and new tickets.
# Read-only: it changes nothing in the project, and only lists issues on GitHub.
set -eu

root=$(git worktree list --porcelain 2>/dev/null | sed -n '1s/^worktree //p') # the main checkout, even from a worktree
[ -n "$root" ] || { echo "Not a git repository." >&2; exit 1; }
command -v jq >/dev/null || { echo "jq is missing, install it first." >&2; exit 1; }
cd "$root"

config=.claude/factory.md
board=.factory/board.json
backlog=.factory/backlog.md

# Titles, notes and errors are untrusted. Without control characters, line breaks and characters
# that reorder text, they can't fake a line or send codes to the terminal.
clean='
  def clean: explode
    | map(if . < 32 or (. >= 127 and . < 160) or (. >= 8232 and . <= 8238) or (. >= 8294 and . <= 8297) then 32 else . end)
    | implode;
  def trim_ends: sub("^\\s+"; "") | sub("\\s+$"; "");
'

printf 'ROOT: %s\n\n## Settings\n\n' "$root"

settings=
if [ ! -e "$config" ]; then
  echo "Missing, run /factory:init"
elif ! settings=$(jq -Rs "$clean"'
  def without_comments: split("<!--") | (.[0] // "") + (.[1:] | map(split("-->") | .[1:] | join("-->")) | join(""));

  ["intake", "planner", "builder", "review-ui-ux", "review-security", "review-code", "approver"] as $agents
  | (reduce (without_comments | split("\n")[] | clean | trim_ends) as $line ({ at: "", got: { Settings: {}, Models: {}, Tickets: {} } };
      if $line | test("^##? ") then .at = ($line | sub("^##\\s+"; ""))
      elif .got[.at] then
        ($line | capture("^-\\s+(?<key>[^:]+):(?<value>.*)$") // null) as $entry
        | if $entry then .got[.at][$entry.key | trim_ends] = ($entry.value | trim_ends) else . end
      else . end)
    | .got) as $got
  | [
      ["Settings", "merge", "ask", "^(ask|auto)$"],
      ["Settings", "base", "main", "^[^-\\s]\\S*$"],
      ["Settings", "parallel", "3", "^[1-3]$"],
      ["Settings", "watch", "ask", "^(ask|auto)$"],
      ($agents[] | ["Models", ., "default", "^(default|opus|sonnet|haiku|fable)$"]),
      ["Tickets", "source", "none", "."],
      ["Tickets", "project", "", "."],
      ["Tickets", "label", "software-factory", "."],
      ["Tickets", "intake", "1h", "^([1-9][0-9]*[mhd]|off)$"],
      ["Tickets", "update", "no", "^(yes|no)$"]
    ]
  | map(. as [$section, $key, $default, $valid]
      | ($got[$section][$key] // "") as $value
      | { section: $section, key: $key, value: (if $value | test($valid) then $value else $default end) }
      | if .key == "source" and (.value | test("^(none|github)$"; "i")) then .value |= ascii_downcase else . end
      | if $value != "" and ($value | test($valid) | not) then .ignored = $value else . end) as $rows
  | ($rows | map(select(.section == "Tickets") | { key, value }) | from_entries) as $tickets
  | {
      source: $tickets.source, project: $tickets.project, label: $tickets.label,
      text: ([
        ("Settings", "Models", "Tickets") as $section
        | (if $section == "Settings" then empty else "\n\($section):" end),
          ($rows[] | select(.section == $section) | "- \(.key): \(.value)" | trim_ends),
          ($rows[] | select(.section == $section and .ignored) | "- Ignored, not a valid value: `\(.key): \(.ignored)`"),
          (if $section == "Models" then
            $got.Models | to_entries[] | select(.key as $key | $agents | index([$key]) | not)
            | "- Ignored, not an agent: `\(.key): \(.value)`"
          else empty end)
      ] | join("\n"))
    }
' "$config" 2>/dev/null); then
  settings=
  echo "Could not read $config."
else
  printf '%s\n' "$settings" | jq -r .text
fi

printf '\n## Unfinished jobs\n\n'
board_ok=yes
if [ ! -e "$board" ]; then
  echo "Missing: there is no $board."
  board=/dev/null # counts as empty for the tickets below
elif ! cat "$board" >/dev/null 2>&1; then
  board_ok=
  echo "Could not read $board."
elif ! jobs=$(jq -rs "$clean"'
  def text: if type == "string" then clean else tojson | clean end;
  def quoted: if type == "string" then clean | tojson else text end;

  if length == 1 and (.[0] | type == "object" and (.jobs | type == "array" and all(.[]; type == "object"))) then .[0].jobs
  else error("not a board") end
  | map(select(.stage | IN("merged", "reviewed", "watched") | not)
      | "- \(.id | text): \(.stage | text), title \(.title | quoted)" + ([
          ["ticket", (.ticket | if type == "object" then .id else . end)],
          (("reason", "note", "pr", "waitsFor", "slot", "auto", "external") as $key | [$key, .[$key]])
          | select(.[1] | IN(null, false, "") | not)
          | ", \(.[0]) \(.[1] | quoted)"
        ] | join("")))
  | if length == 0 then "None." else .[] end
' "$board" 2>/dev/null); then
  board_ok=
  echo "Could not read $board: it isn't valid JSON with a list of jobs in \`jobs\`."
else
  printf '%s\n' "$jobs"
fi

printf '\n## Backlog\n\n'
backlog_ok=yes
if [ ! -e "$backlog" ]; then
  echo "Missing: there is no $backlog."
  backlog=/dev/null
elif ! lines=$(jq -Rrs "$clean"'
  split("\n") | map(select(startswith("- [ ] ")) | rtrimstr("\r") | clean)
  | if length == 0 then "None." else "Unchecked lines: \(length)", .[] end
' "$backlog" 2>/dev/null); then
  backlog_ok=
  echo "Could not read $backlog."
else
  printf '%s\n' "$lines"
fi

# A watch runs on a schedule of the session, which this script can't see.
printf '\n## Active watches\n\n'
watches=
for file in .factory/jobs/*/watch.md; do
  [ -e "$file" ] || continue
  id=${file%/watch.md}
  watch=$(jq -Rrs --arg id "${id##*/}" "$clean"'
    ("\n" + . | split("\n## ")[0] | split("\n") | map(clean | trim_ends)) as $lines
    | def field($name): first($lines[] | select(startswith("- \($name): ")) | ltrimstr("- \($name): ")) // "not given";
    if $lines | index(["- Status: watching"]) then
      "- \($id | clean): PR \(field("PR")), until \(field("Until")) (UTC)"
    else empty end
  ' "$file" 2>/dev/null) || watch=$(jq -nr --arg file "$file" "$clean"'"- Could not read \($file | clean)."')
  [ -n "$watch" ] || continue
  [ -n "$watches" ] || echo "Marked as watching. This doesn't show if their checks are still scheduled."
  watches=yes
  printf '%s\n' "$watch"
done
[ -n "$watches" ] || echo "None."

printf '\n## New tickets\n\n'
if [ -z "$settings" ]; then
  echo "Not checked: the settings couldn't be read."
  exit 0
fi
source=$(printf '%s\n' "$settings" | jq -r .source)
repo=$(printf '%s\n' "$settings" | jq -r .project)
label=$(printf '%s\n' "$settings" | jq -r .label)

unknown() {
  printf 'Could not check GitHub: %s. There may be new tickets.\n' "$1"
  exit 0
}

case $source in
  none) echo "Not checked: no ticket tool is set."; exit 0 ;;
  github) ;;
  *) printf 'Not checked here: the tickets are in %s.\n' "$source"; exit 0 ;;
esac
if [ -z "$board_ok" ] || [ -z "$backlog_ok" ]; then
  echo "Not checked: without the board and the backlog, new tickets can't be told apart. There may be new tickets."
  exit 0
fi

if [ -z "$repo" ]; then
  url=$(git remote get-url origin 2>/dev/null) || unknown "there is no remote \`origin\`, and \`project\` is empty"
  case $url in
    *://*) rest=${url#*://}; rest=${rest#*@}; host=${rest%%/*}; host=${host%%:*}; repo=${rest#*/} ;;
    *:*) host=${url%%:*}; host=${host#*@}; repo=${url#*:}; repo=${repo#/} ;;
    *) host= ;;
  esac
  # The same owner/repo on another host would be someone else's.
  case $host in
    [Gg][Ii][Tt][Hh][Uu][Bb].[Cc][Oo][Mm] | www.github.com | ssh.github.com) ;;
    *) unknown "\`origin\` isn't on github.com, so set \`project\` to owner/repo" ;;
  esac
  repo=${repo%/}
  repo=${repo%.git}
fi
case $repo in
  */*/* | /* | */ | -* | *[!A-Za-z0-9._/-]*) plain= ;;
  */*) plain=yes ;;
  *) plain= ;;
esac
[ -n "$plain" ] || unknown "the repo in \`project\` or \`origin\` isn't a plain owner/repo"
command -v gh >/dev/null || unknown "\`gh\` is missing"

gh=
watchdog=
tmp=$(mktemp -d 2>/dev/null) || unknown "no temporary folder could be made"
trap '[ -z "$gh$watchdog" ] || kill $gh $watchdog 2>/dev/null || true; rm -rf "$tmp"' EXIT
trap 'exit 1' HUP INT TERM

# macOS has no `timeout` command, so a second process stops `gh` after 15 seconds.
GH_PROMPT_DISABLED=1 gh issue list --repo "$repo" --state open --label "$label" --search 'sort:created-asc' --limit 100 \
  --json number,title,url >"$tmp/tickets" 2>"$tmp/error" </dev/null &
gh=$!
(sleep 15; : > "$tmp/late"; kill "$gh"; sleep 1; kill -9 "$gh") >/dev/null 2>&1 &
watchdog=$!
code=0
wait "$gh" 2>/dev/null || code=$?
gh=
kill "$watchdog" 2>/dev/null || true
wait "$watchdog" 2>/dev/null || true # keeps "Terminated" off stderr
watchdog=

if [ "$code" -ne 0 ]; then
  [ ! -e "$tmp/late" ] || unknown "no answer within 15 seconds"
  reason=$(jq -Rrs "$clean"'first(split("\n")[] | clean | trim_ends | select(. != "")) // "" | sub("\\.$"; "")' "$tmp/error" 2>/dev/null) || reason=
  unknown "${reason:-\`gh\` failed with exit code $code}"
fi

tickets=$(jq -rs --arg repo "$repo" --arg label "$label" --slurpfile board "$board" --rawfile backlog "$backlog" "$clean"'
  if length == 1 and (.[0] | type == "array" and all(.[]; type == "object" and (.number | type == "number") and (.title, .url | type == "string"))) then .[0]
  else error("not a list of tickets") end
  | length as $count
  | ([$board[0].jobs[]?.ticket | objects | .id | strings | ascii_downcase]
      + [$backlog | ascii_downcase | scan("[a-z0-9._-]+/[a-z0-9._-]+#[0-9]+")]) as $known
  | map("\($repo)#\(.number)" as $id | select($known | index([$id | ascii_downcase]) | not) | "- [\($id)](\(.url | clean)) \(.title | clean)")
  | (if length == 0 then "None." else empty end),
    "Looked for open tickets in \($repo) with the label `\($label)`.",
    (if $count >= 100 then "Only the 100 oldest were looked at, so there may be more." else empty end),
    .[]
' "$tmp/tickets" 2>/dev/null) || unknown "the answer of \`gh\` isn't a list of tickets"
printf '%s\n' "$tickets"
