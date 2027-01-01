#!/usr/bin/env bash
# Plays 52in1's own check around Shardfall's page (the hub's scripts/hub-check.mjs in its
# harness: rounds of every online mode the page names, on a poor network, with a player or the
# host leaving, every challenge, and the game on its own; docs/AI_HUB.md):
#
#   scripts/hub-check.sh [PAGE] [--soft] [hub-check's own options]
#
# PAGE is target/hub/pages/shardfall.html by default (scripts/build-hub.sh). The hub's options
# pick runs: --runs standard,host-leave,server,host,kind,every --players 2,3 --no-solo. --soft
# draws with SwiftShader where there is no GPU: right, but too slow for the smoothness test,
# which needs 20 frames a second. The hub comes from $HUB, ~/dev/52in1 or a clone in .cache;
# Playwright for Node from .cache/setup/devtools (npm install playwright there).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
page=$root/target/hub/pages/shardfall.html
flags="--enable-unsafe-webgpu --ignore-gpu-blocklist --enable-features=Vulkan --use-angle=vulkan"
options=()
while (($#)); do
	case $1 in
	--soft) flags="--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=swiftshader --use-webgpu-adapter=swiftshader --use-angle=swiftshader" ;;
	*.html) page=$(realpath "$1") ;;
	*) options+=("$1") ;;
	esac
	shift
done
hub=${HUB:-$HOME/dev/52in1}
if [[ ! -d $hub/lib/hub ]]; then
	hub=$root/.cache/52in1
	[[ -d $hub ]] || git clone -q --filter=blob:none --depth 1 https://github.com/michaelcrosato/52in1.git "$hub"
fi
site=$root/.cache/hub-check
mkdir -p "$site/games"
ln -sfn "$hub/lib" "$site/lib"
ln -sfn "$page" "$site/games/shardfall.html"
port=$((20000 + RANDOM % 20000))
python3 -m http.server $port --bind 127.0.0.1 -d "$site" >/dev/null 2>&1 &
trap 'kill $!' EXIT
sleep 0.5
log=$site/last.log
cd "$hub"
NODE_PATH=$root/.cache/setup/devtools/node_modules node scripts/hub-check.mjs /games/shardfall.html \
	--base "http://127.0.0.1:$port" "${options[@]}" --browser-args "$flags" | tee "$log"
# The hub passes a round in which nobody was seen to move. Here it is a failure: the players'
# keys did not reach their copies, or their characters were stuck.
if grep -q 'was not measured' "$log"; then
	echo "FAIL  nobody moved in $(grep -c 'was not measured' "$log") of the rounds above: how smoothly was not measured"
	exit 1
fi
