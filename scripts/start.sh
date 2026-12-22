#!/bin/sh
# Prepares .factory/ in the current project and makes sure its dashboard is running.
# Safe to run again: it never overwrites the board, the backlog or any job.
set -eu

plugin=$(cd "$(dirname "$0")/.." && pwd)
root=$(git worktree list --porcelain | sed -n '1s/^worktree //p') # the main checkout, even from a worktree
[ -n "$root" ] || { echo "Not a git repository." >&2; exit 1; }
cd "$root"

mkdir -p .factory/jobs
[ -e .factory/board.json ] || echo '{ "jobs": [] }' > .factory/board.json
[ -e .factory/backlog.md ] || printf '# Backlog\n\nOne job per line, such as `- [ ] Snooze reminders`. The first unchecked line goes first.\n' > .factory/backlog.md
[ -s .factory/id ] || python3 -c 'import uuid; print(uuid.uuid4())' > .factory/id
printf '%s\n' "${root##*/}" > .factory/name # the dashboard shows it
cp "$plugin/reference/dashboard.html" .factory/dashboard.html

exclude=$(git rev-parse --git-path info/exclude)
mkdir -p "$(dirname "$exclude")"
for path in .factory/ .claude/worktrees/; do
  git check-ignore -q "$path" || printf '\n%s\n' "$path" >> "$exclude"
done

echo "ROOT: $root"
[ -e .claude/factory.md ] && echo "CONFIG: $root/.claude/factory.md" || echo "CONFIG: missing, run /factory:init"

# Other projects may have a dashboard running, so look for the one with our id.
id=$(cat .factory/id)
free=
port=8420
while [ "$port" -le 8429 ]; do
  code=0
  answer=$(curl -s -m 2 "http://127.0.0.1:$port/id") || code=$?
  if [ "$answer" = "$id" ]; then
    echo "DASHBOARD: http://127.0.0.1:$port/dashboard.html"
    exit 0
  fi
  [ "$code" -eq 7 ] && [ -z "$free" ] && free=$port # 7: nothing is listening
  port=$((port + 1))
done
[ -n "$free" ] || { echo "DASHBOARD: not started, ports 8420 to 8429 are all in use"; exit 0; }

(cd .factory && exec nohup python3 -m http.server "$free" --bind 127.0.0.1 >/dev/null 2>&1 </dev/null) &
echo "$!" > .factory/server.pid
for _ in 1 2 3 4 5 6 7 8 9 10; do
  [ "$(curl -s -m 1 "http://127.0.0.1:$free/id" || true)" = "$id" ] && { echo "DASHBOARD: http://127.0.0.1:$free/dashboard.html"; exit 0; }
  sleep 0.3
done
echo "DASHBOARD: did not start on port $free"
