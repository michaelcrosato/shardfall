#!/usr/bin/env bash
# The full checks before a merge (AGENTS.md, "Testing budget"): formatting, lints natively and for the
# browser, every test. Stops at the first that fails, and says so in its exit code: chain the merge with &&.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f .env.sh ] && source .env.sh
quiet='^ *(Compiling|Checking|Fresh|Running|Doc-tests|Finished|test .*\.\.\. ok|running [0-9]+ tests?|test result: ok|.*ignored|all doctests)|^$|cargo/config'
step() {
	echo "== $*"
	# (The command's own exit code, not grep's. Anything after the pipe, a `|| true` too, loses it.)
	set +e
	"$@" 2>&1 | grep -vE "$quiet"
	local code=${PIPESTATUS[0]}
	set -e
	return "$code"
}
step cargo fmt --all --check
step cargo clippy --workspace --all-targets -- -D warnings
step cargo clippy -p pav_app --target wasm32-unknown-unknown -- -D warnings
step cargo test --workspace
echo "== all checks pass"
