#!/usr/bin/env bash
# Builds the browser version (WebAssembly + WebGPU). Output: target/web/{index.html,manifest.webmanifest,shardfall.js,shardfall_bg.wasm}
# Serve that folder over HTTP (e.g. `python3 -m http.server -d target/web`) and open it in Chrome or Edge.
# --single-file writes only target/web/<title>.html (shardfall.html): one page with the glue and gzipped wasm inside
#   that runs from file:// or any host (scripts/pack_single_html.py; also --title, --description, --theme-color,
#   --scene NAME for the start scene when the address names none, --out PATH). The page carries
#   the game's line book (`pav lines`) and fonts (assets/fonts) for its languages; --hub FILE,
#   --model NAME and --effort LEVEL make the AI Hub's page (docs/AI_HUB.md).
#   --quick is for trying things: about 15 seconds after an edit (a minute or two the first time), twice the size.
# Installs by itself what it lacks: the browser target (rust-toolchain.toml) and the wasm-bindgen that
# Cargo.lock asks for (into .cache/wasm-bindgen, a minute, once).
set -euo pipefail
caller=$PWD
cd "$(dirname "$0")/.."
single=false
profile=web
pack=()
while (($#)); do
	case $1 in
	--single-file) single=true ;;
	--quick) profile=page pack+=(--quick) ;;
	--title | --description | --theme-color | --scene | --out | --hub | --model | --effort)
		(($# > 1)) || { echo "build-web.sh: $1 needs a value" >&2; exit 2; }
		value=$2
		[[ ($1 == --out || $1 == --hub) && $value != /* ]] && value=$caller/$value
		pack+=("$1" "$value")
		shift
		;;
	*) echo "build-web.sh: unknown option $1 (options are listed at the top of $0)" >&2; exit 2 ;;
	esac
	shift
done
if ((${#pack[@]})) && ! $single; then
	echo "build-web.sh: ${pack[*]} needs --single-file" >&2
	exit 2
fi
# The glue's tool must be the library's own version, or it refuses the wasm after all the compiling.
need=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
own=$PWD/.cache/wasm-bindgen
[[ $(wasm-bindgen --version 2>/dev/null) == "wasm-bindgen $need" ]] || PATH=$own/bin:$PATH
if [[ $(wasm-bindgen --version 2>/dev/null) != "wasm-bindgen $need" ]]; then
	echo "build-web.sh: installing wasm-bindgen $need into .cache/wasm-bindgen (once)" >&2
	env -u CARGO_TARGET_DIR cargo install -q --locked --force --root "$own" wasm-bindgen-cli --version "$need"
fi
cargo build --locked --profile $profile --target wasm32-unknown-unknown -p pav_app
wasm=${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/$profile/shardfall.wasm
out=target/web
if $single; then
	bindgen=$(mktemp -d)
	trap 'rm -rf "$bindgen"' EXIT
	wasm-bindgen --target web --no-typescript --out-dir "$bindgen" --out-name shardfall "$wasm"
	# The line book as the page's game-lines block (AI Hub Languages v1), from game/lines.toml as it is now.
	# (For a page to try something in, whatever pav there is will do.)
	pav=${CARGO_TARGET_DIR:-target}/debug/pav
	[[ $profile == page && -x $pav ]] || cargo build -q -p pav_tools --bin pav
	"$pav" lines out="$bindgen/game-lines.json" >/dev/null
	python3 -I scripts/pack_single_html.py "$bindgen" --lines "$bindgen/game-lines.json" --fonts assets/fonts "${pack[@]}"
	exit
fi
rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name shardfall "$wasm"
cp web/index.html web/manifest.webmanifest "$out/"
ls -la "$out"
