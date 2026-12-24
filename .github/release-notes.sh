#!/bin/sh
# Prints a version's section of CHANGELOG.md: its title on the first line, then its text. Fails if there is none.
# Usage: release-notes.sh <version>
set -eu
awk -v version="$1" '
  index($0, "## ") == 1 {
    if (found) exit
    if (index($0, "## " version ": ") == 1) {
      found = 1
      sub(/^## /, "v"); sub(/ \([0-9-]+\)$/, "")
      print
    }
    next
  }
  found { sub(/^###/, "##"); print }
  END { if (!found) { print "CHANGELOG.md has no section for " version "." > "/dev/stderr"; exit 1 } }
' "$(dirname "$0")/../CHANGELOG.md"
