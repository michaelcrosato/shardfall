#!/usr/bin/env bash
# Puts the package scripts/hub-package.sh made on 52in1, the wall and the Lab: the new build in the old one's
# place, with its date in Newest, its covers and a line in the patch notes. It runs the hub's tests, and pushes
# one commit only if that holds the whole change.
#
#   scripts/hub-publish.sh "What a player would notice, in a sentence or two."
#   (TRAILER="Co-Authored-By: ..." ends the commit's message with that line)
#
# The hub comes from $HUB or ~/dev/52in1, on a clean main. Look at the covers, carry the translations over
# (scripts/carry_translations.py) and run scripts/hub-check.sh on the page first (docs/AI_HUB.md).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
pkg=$root/target/hub/package
hub=${HUB:-$HOME/dev/52in1}
game=shardfall
fail() { echo "hub-publish: $*" >&2; exit 1; }
(($# == 1)) && [[ ${#1} -gt 40 ]] || fail "say what a player would notice, in one argument"
note=$1
pages=("$pkg"/games/*.html)
[[ ${#pages[@]} == 1 && -f ${pages[0]} ]] || fail "expected one page in $pkg/games (scripts/hub-package.sh)"
new=$(basename "${pages[0]}")
cd "$hub"
[[ $(git branch --show-current) == main ]] || fail "$hub is not on main"
[[ -z $(git status --porcelain) ]] || fail "$hub has changes of its own"
git pull -q --ff-only
old=$(basename "$(ls games/$game-v*.html)")
[[ $old != "$new" ]] || fail "$new is on the hub already: name the build (--build v13)"
since=$(python3 -I -c 'import json,sys; print(json.load(open("data/added.json"))[sys.argv[1]])' "$old")
export NODE_PATH=${NODE_PATH:-$HOME/.cache/ai-hub-hubcheck/node_modules}
# (The importer keeps one page of a game: with the old one there it would rename the new.)
git rm -q "games/$old" covers/$game/{0,1,2}.jpg
sed -i "/\"$old\"/d" data/added.json data/source-dates.json
rm -rf "$pkg/covers/$game/more"
pnpm ingest "$pkg" | tail -3
[[ -f games/$new ]] || fail "the import put the page somewhere else: git -C $hub status"
python3 -I - "$new" "$since" "$game" "$note" <<'PY'
import datetime, json, pathlib, re, sys
new, since, game, note = sys.argv[1:]
p = pathlib.Path("data/added.json")
text = p.read_text()
now = json.loads(text)[new]
p.write_text(text.replace(f'"{new}": "{now}"', f'"{new}": "{since}"'))
p = pathlib.Path("data/overrides.json")
text, n = re.subn(rf'("{game}": {{\n    "updated": ")[^"]+"', rf'\g<1>{now}"', p.read_text())
assert n == 1, "data/overrides.json has no entry for the game"
p.write_text(text)
p = pathlib.Path("PATCH-NOTES.md")
text, day = p.read_text(), f"## {datetime.date.today()}\n\n"
if day not in text:
    first = text.index("\n## ") + 1
    text = text[:first] + day + "\n" + text[first:]
p.write_text(text.replace(day, f"{day}- **New games:** {note}\n", 1))
PY
pnpm test >"$root/target/hub/hub-tests.log" 2>&1 || { tail -30 "$root/target/hub/hub-tests.log"; fail "the hub's tests fail (nothing is committed)"; }
git add -A games covers/$game data PATCH-NOTES.md
git commit -q -m "New build of Shardfall (${new#"$game-"}) replaces ${old#"$game-"}" \
	-m "$(grep -m1 -o 'pass [0-9]*' "$root/target/hub/hub-tests.log" | sed 's/^pass \(.*\)/pnpm test: \1 pass./')" \
	${TRAILER:+-m "$TRAILER"}
for f in "games/$new" covers/$game/0.jpg; do git cat-file -e "HEAD:$f" || fail "$f is not in the commit: not pushed"; done
[[ -z $(git status --porcelain) ]] || fail "something was left out of the commit: not pushed"
git push -q origin main
echo "pushed $(git rev-parse --short HEAD): live when https://52in1.com/data/release.json names it (8-15 minutes)"
