#!/bin/sh
# Changes one job in .factory/board.json, and sets its `updated`. Needs jq.
# A bad value or a broken board is refused, and the board then stays as it was.
#
#   board.sh add <id> <title> [field=value ...]     add a job at the end
#   board.sh set <id> field=value ...               set fields, all in one write
#   board.sh round <id>                             add a round, with every reviewer `running`
#   board.sh verdict <id> <reviewer>=<verdict> ...  set verdicts in the last round
#   board.sh take <id>                              take the lowest free slot, and print it
#   board.sh free <id>                              give the slot back
#
# There is no lock, so run one command at a time.
set -eu
export LC_ALL=C # so that a-z means only those letters

fail() { printf '%s\n' "$1" >&2; exit 1; }

command=${1-}
case $command in
  add) [ $# -ge 3 ] || fail "Usage: board.sh add <id> <title> [field=value ...]" ;;
  set) [ $# -ge 3 ] || fail "Usage: board.sh set <id> field=value ..." ;;
  verdict) [ $# -ge 3 ] || fail "Usage: board.sh verdict <id> <reviewer>=<verdict> ..." ;;
  round|take|free) [ $# -eq 2 ] || fail "Usage: board.sh $command <id>" ;;
  *) fail "Unknown command. Use add, set, round, verdict, take or free." ;;
esac
id=$2
shift 2

title=
if [ "$command" = add ]; then
  case $id in
    ''|-*|*-|*--*|*[!a-z0-9-]*) fail "The id must be kebab-case: a-z, 0-9 and single hyphens." ;;
  esac
  title=$1
  shift
fi

# Only pairs are left. One that starts with a hyphen could be read by jq as an option.
for pair; do
  case $pair in
    [a-z]*=*) ;;
    *) fail "Every change must look like name=value." ;;
  esac
done

root=$(git worktree list --porcelain 2>/dev/null | sed -n '1s/^worktree //p') # the main checkout, even from a worktree
[ -n "$root" ] || fail "Not a git repository."
cd "$root"

board=.factory/board.json
jq --version >/dev/null 2>&1 || fail "jq is missing. Install it first."
[ -f "$board" ] || fail "There is no $board. Run start.sh first."

# With -s, an empty file and a second document both show in the length.
valid() {
  jq -es 'length == 1 and (.[0] | type == "object" and (.jobs | type == "array" and all(.[]; type == "object")))' "$1" >/dev/null 2>&1
}
valid "$board" || fail "$board is broken: it must be one JSON object with a list of jobs."

# Values reach this program only as data, in $id, $title and $ARGS.
program='
def fail: . + "\n" | halt_error(1);
def shown: explode | map(if . < 32 or (. >= 127 and . < 160) then 63 else . end) | implode | .[:60];
def in_list($list): . as $value | any($list[]; . == $value);

def field($name):
  if $name == "title" then
    if . == "" then "The title is empty." | fail else . end
  elif $name == "stage" then
    if in_list(["queued", "intake", "ready", "planning", "building", "reviewing", "approving", "needs-human", "merged", "reviewed", "watching", "watched"])
    then . else "Unknown stage: \(shown)." | fail end
  elif $name | in_list(["branch", "builder", "backlog", "waitsFor", "note", "pr"]) then
    if . == "" then "The \($name) is empty. Use null to clear it." | fail elif . == "null" then null else . end
  elif $name == "reason" then
    if . == "null" then null elif in_list(["input", "review", "pr", "problem"]) then . else "Unknown reason: \(shown)." | fail end
  elif $name | in_list(["auto", "external"]) then
    if . == "true" then true elif . == "false" then false else "The field \($name) must be true or false." | fail end
  elif $name == "ticket" then
    if . == "null" then null
    else (try fromjson catch null)
      | if type == "object" and keys == ["id", "url"] and all(.[]; type == "string" and . != "") then { id, url }
        else "The ticket must be null or a JSON object with only an id and a url." | fail end
    end
  elif $name == "watch" then
    "%Y-%m-%dT%H:%M:%SZ" as $format
    | if . == "null" then null
      elif . == (try (strptime($format) | mktime | strftime($format)) catch null) then .
      else "The field watch must be null or a time such as 2026-01-01T12:00:00Z." | fail end
  elif $name == "rounds" then
    if . == "[]" then [] else "The field rounds can only be set to []. Use round or verdict for the rest." | fail end
  elif $name == "slot" then "Use take or free to change the slot." | fail
  elif $name | in_list(["id", "updated"]) then "The field \($name) cannot be set." | fail
  else "Unknown field: \($name | shown)." | fail end;

def verdict($reviewer):
  if $reviewer | in_list(["ui-ux", "security", "code"]) | not then "Unknown reviewer: \($reviewer | shown)." | fail
  elif . == "null" then null
  elif in_list(["running", "pass", "changes"]) then .
  else "Unknown verdict: \(shown)." | fail end;

# Each pair is split at its first "=", as the value can have more of them.
def pairs: $ARGS.positional[] | split("=") | { name: .[0], value: (.[1:] | join("=")) };
def set_fields: reduce pairs as $pair (.; .[$pair.name] = ($pair.value | field($pair.name)));
def check_rounds:
  if (.rounds // []) | type == "array" and all(.[]; type == "object") then .
  else "The rounds of this job are broken." | fail end;

.[0]
| if $command == "add" then
    if any(.jobs[]; .id == $id) then "The job \($id) is already on the board." | fail else . end
    | .jobs += [
        {
          id: $id, title: ($title | field("title")), stage: "queued", branch: "factory/\($id)", slot: null,
          builder: null, backlog: null, auto: false, external: false, ticket: null, waitsFor: null,
          rounds: [], reason: null, note: null, pr: null, watch: null, updated: $now
        } | set_fields
      ]
  else
    ([.jobs[] | select(.id == $id)] | length) as $found
    | if $found == 0 then "No job has the id \($id | shown)." | fail
      elif $found > 1 then "More than one job has the id \($id | shown)." | fail
      else . end
    | ([1, 2, 3] - [.jobs[].slot]) as $free
    | .jobs |= map(
        if .id != $id then .
        else
          if $command == "set" then set_fields
          elif $command == "round" then
            check_rounds | .rounds += [{ "ui-ux": "running", security: "running", code: "running" }]
          elif $command == "verdict" then
            check_rounds
            | if (.rounds // []) == [] then "This job has no round yet. Use round first." | fail else . end
            | reduce pairs as $pair (.; .rounds[-1][$pair.name] = ($pair.value | verdict($pair.name)))
          elif $command == "take" then
            if .slot | in_list([1, 2, 3]) then .
            elif $free == [] then "All three slots are taken." | fail
            else .slot = $free[0] end
          else .slot = null end
          | .updated = $now
        end
      )
  end
'

# Write next to the board, so that the move replaces it in one step.
new=$board.$$
trap 'rm -f "$new"' EXIT
trap 'exit 1' HUP INT TERM

jq -s --arg command "$command" --arg id "$id" --arg title "$title" --arg now "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --args "$program" "$@" < "$board" > "$new" || exit 1
valid "$new" || fail "The new board is not valid, so nothing was changed."

slot=
[ "$command" != take ] || slot=$(jq -r --arg id "$id" '.jobs[] | select(.id == $id).slot' "$new")
mv -f "$new" "$board"
[ -z "$slot" ] || echo "$slot"
