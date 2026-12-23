#!/bin/sh
# Changes one job in .factory/board.json, and sets its `updated`. Needs jq.
# A bad value or a broken board is refused, and the board then stays as it was.
#
#   board.sh add <id> title=<title> [field=value ...]     add a job at the end, as `queued`
#   board.sh reopen <id> title=<title> [field=value ...]  queue a finished external job again, at the end
#   board.sh start <id> <stage> [field=value ...]         go to an active stage with a slot, and print the slot
#   board.sh stop <id> <stage> [field=value ...]          go to a waiting or final stage, and give the slot back
#   board.sh set <id> field=value ...                     set fields, all in one write
#   board.sh round <id>                                   add a round, with every reviewer `running`
#   board.sh verdict <id> <reviewer>=<verdict> ...        set verdicts in the last round
#   board.sh take <id> [field=value ...]                  take the lowest free slot, and print it
#   board.sh free <id> [field=value ...]                  give the slot back
#
# `start` and `stop` clear `reason`, `note` and `waitsFor`, and `stop` also `watch`.
# `start <id> reviewing` adds the round too. `stop <id> reviewed` tidies one that was cut off.
#
# Text from people must not be in a shell command. Put it in .factory/jobs/<id>/board.txt, one
# name=value per line, and add the argument +text where a pair can be. It is for title, note,
# backlog, ticket and pr. The file is deleted once the board is written.
#
# There is no lock, so run one command at a time.
set -eu
export LC_ALL=C # so that a-z means only those letters

fail() { printf '%s\n' "$1" >&2; exit 1; }

command=${1-}
case $command in
  add|reopen) [ $# -ge 3 ] || fail "Usage: board.sh $command <id> title=<title> [field=value ...]" ;;
  start|stop) [ $# -ge 3 ] || fail "Usage: board.sh $command <id> <stage> [field=value ...]" ;;
  set) [ $# -ge 3 ] || fail "Usage: board.sh set <id> field=value ..." ;;
  verdict) [ $# -ge 3 ] || fail "Usage: board.sh verdict <id> <reviewer>=<verdict> ..." ;;
  take|free) [ $# -ge 2 ] || fail "Usage: board.sh $command <id> [field=value ...]" ;;
  round) [ $# -eq 2 ] || fail "Usage: board.sh round <id>" ;;
  *) fail "Unknown command. Use add, reopen, start, stop, set, round, verdict, take or free." ;;
esac
id=$2
shift 2

stage=
case $command in
  start|stop) stage=$1; shift ;;
esac

# Take +text out, so that only pairs are left. One that starts with a hyphen could be read by jq as an option.
text=/dev/null
left=$#
while [ "$left" -gt 0 ]; do
  pair=$1
  shift
  left=$((left - 1))
  case $pair in
    +text)
      [ "$command" != verdict ] || fail "The command verdict takes no +text."
      [ "$text" = /dev/null ] || fail "Use +text only once."
      text=.factory/jobs/$id/board.txt
      ;;
    [a-z]*=*) set -- "$@" "$pair" ;;
    *) fail "Every change must look like name=value, or be +text." ;;
  esac
done

if [ "$command" = add ] || [ "$text" != /dev/null ]; then
  case $id in
    ''|-*|*-|*--*|*[!a-z0-9-]*) fail "The id must be kebab-case: a-z, 0-9 and single hyphens." ;;
  esac
fi

root=$(git worktree list --porcelain 2>/dev/null | sed -n '1s/^worktree //p') # the main checkout, even from a worktree
[ -n "$root" ] || fail "Not a git repository."
cd "$root"

board=.factory/board.json
jq --version >/dev/null 2>&1 || fail "jq is missing. Install it first."
[ -f "$board" ] || fail "There is no $board. Run start.sh first."
[ "$text" = /dev/null ] || [ -f "$text" ] || fail "There is no $text for +text."

# With -s, an empty file and a second document both show in the length.
valid() {
  jq -es 'length == 1 and (.[0] | type == "object" and (.jobs | type == "array" and all(.[]; type == "object")))' "$1" >/dev/null 2>&1
}
valid "$board" || fail "$board is broken: it must be one JSON object with a list of jobs."

# Values reach this program only as data, in $id, $stage, $text and $ARGS.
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
def pair: split("=") | { name: .[0], value: (.[1:] | join("=")) };
def text_pairs:
  $text | split("\n")[] | select(test("^\\s*$") | not)
  | if contains("=") then pair else "Every line of board.txt must look like name=value." | fail end
  | if .name | in_list(["title", "note", "backlog", "ticket", "pr"]) then .
    else "The field \(.name | shown) cannot be in board.txt." | fail end;
def twice: group_by(.)[] | select(length > 1) | .[0];

([$ARGS.positional[] | pair] + [text_pairs]) as $pairs
| [$pairs[].name] as $names |

def set_fields: reduce $pairs[] as $pair (.; .[$pair.name] = ($pair.value | field($pair.name)));
def new_round: { "ui-ux": "running", security: "running", code: "running" };
def check_rounds:
  if (.rounds // []) | type == "array" and all(.[]; type == "object") then .
  else "The rounds of this job are broken." | fail end;
def give_slot($free):
  if .slot | in_list([1, 2, 3]) then .
  elif $free == [] then "All three slots are taken." | fail
  else .slot = $free[0] end;
# A review that ends early leaves chips that say `running`, or a round without any verdict.
def tidy_round:
  check_rounds
  | if (.rounds // []) == [] or (.rounds[-1] | any(.[]; . == "running") | not) then .
    elif .rounds[-1] | any(.[]; in_list(["pass", "changes"])) then
      .rounds[-1] |= map_values(if . == "running" then null else . end)
    else .rounds |= .[:-1] end;
def check_stage($stages):
  if $stage | in_list($stages) | not then "The command \($command) needs one of these stages: \($stages | join(", "))." | fail
  elif "stage" | in_list($names) then "Give the stage of \($command) only once, without stage=." | fail
  else . end;

.[0]
| if [$names | twice] != [] then "The field \([$names | twice][0] | shown) is given twice." | fail
  elif $text_file != "/dev/null" and [text_pairs] == [] then "There is nothing in board.txt." | fail
  elif ($command | in_list(["add", "reopen"])) and ("title" | in_list($names) | not) then
    "The command \($command) needs a title." | fail
  elif $command == "start" then check_stage(["intake", "planning", "building", "reviewing", "approving"])
  elif $command == "stop" then check_stage(["queued", "ready", "needs-human", "merged", "reviewed", "watched"])
  else . end
| if $command == "add" then
    if any(.jobs[]; .id == $id) then "The job \($id) is already on the board." | fail else . end
    | .jobs += [
        {
          id: $id, title: null, stage: "queued", branch: "factory/\($id)", slot: null,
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
    # A reopened job goes to the end.
    | if $command == "reopen" then .jobs |= map(select(.id != $id)) + map(select(.id == $id)) else . end
    | .jobs |= map(
        if .id != $id then .
        else
          if $command == "set" then set_fields
          elif $command == "reopen" then
            if .external == true and (.stage | in_list(["reviewed", "watched"])) then .
            else "Only an external job in reviewed or watched can be reopened." | fail end
            | .stage = "queued" | .reason = null | .note = null | .waitsFor = null | .watch = null
            | set_fields
          elif $command == "start" then
            give_slot($free)
            | .stage = $stage | .reason = null | .note = null | .waitsFor = null
            | set_fields
            | if $stage == "reviewing" then check_rounds | .rounds += [new_round] else . end
          elif $command == "stop" then
            .slot = null | .stage = $stage | .reason = null | .note = null | .waitsFor = null | .watch = null
            | set_fields
            | if $stage == "needs-human" and .reason == null then "The stage needs-human needs a reason." | fail
              elif $stage == "reviewed" then tidy_round
              else . end
          elif $command == "round" then
            check_rounds | .rounds += [new_round]
          elif $command == "verdict" then
            check_rounds
            | if (.rounds // []) == [] then "This job has no round yet. Use round first." | fail else . end
            | reduce $pairs[] as $pair (.; .rounds[-1][$pair.name] = ($pair.value | verdict($pair.name)))
          elif $command == "take" then give_slot($free) | set_fields
          else .slot = null | set_fields end
          | .updated = $now
        end
      )
  end
'

# Write next to the board, so that the move replaces it in one step.
new=$board.$$
trap 'rm -f "$new"' EXIT
trap 'exit 1' HUP INT TERM

jq -s --arg command "$command" --arg id "$id" --arg stage "$stage" --arg now "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  --arg text_file "$text" --rawfile text "$text" \
  --args "$program" "$@" < "$board" > "$new" || exit 1
valid "$new" || fail "The new board is not valid, so nothing was changed."

slot=
case $command in
  start|take) slot=$(jq -r --arg id "$id" '.jobs[] | select(.id == $id).slot' "$new") ;;
esac
mv -f "$new" "$board"
[ "$text" = /dev/null ] || rm -f "$text" || : # the board is written, so this is no failure
[ -z "$slot" ] || echo "$slot"
