#!/usr/bin/env bash
set -euo pipefail

# Exercise the same checker as CI against a miniature Rust module tree
checker="$(realpath -- "$(dirname -- "$0")/check-test-placement.sh")"
fixture="$(mktemp -d)"
trap 'rm -rf -- "$fixture"' EXIT
cd "$fixture"
src=crates/demo/src
mkdir -p "$src/tests" "$src/feature/tests" "$src/bin/tests"
printf 'mod feature;\n#[cfg(test)]\nmod tests;\n' > "$src/lib.rs"
printf 'mod nested;\n' > "$src/tests/mod.rs"
printf '#[test]\nfn runs() {}\n' > "$src/tests/nested.rs"
printf '#[cfg(test)]\n#[path = "./tests/check.rs"]\nmod tests;\n' > "$src/feature/mod.rs"
cp "$src/tests/nested.rs" "$src/feature/tests/check.rs"
printf '#[cfg(test)]\n#[path = "tests/..//tests/./check.rs"]\nmod tests;\n' > "$src/bin/tool.rs"
cp "$src/tests/nested.rs" "$src/bin/tests/check.rs"
"$checker" >/dev/null

expect_rejection() {
    if "$checker" > report 2>&1 || ! grep -Fq -- "$1" report; then
        cat report >&2
        printf 'expected placement error for %s\n' "$1" >&2
        exit 1
    fi
}

printf '#[path = "./../tests/nested.rs"]\nmod misplaced;\n' > "$src/feature/misplaced.rs"
expect_rejection "source directory tests tree"
rm "$src/feature/misplaced.rs"

# An isolated source module can reference a test that Cargo will never run
printf '#[cfg(test)]\n#[path = "tests/lost.rs"]\nmod tests;\n' > "$src/orphan.rs"
cp "$src/tests/nested.rs" "$src/tests/lost.rs"
expect_rejection "tests/lost.rs"
printf 'mod orphan;\n' >> "$src/lib.rs"
"$checker" >/dev/null

printf '#[tokio::test]\nasync fn wrong_place() {}\n' >> "$src/lib.rs"
expect_rejection "test body"
printf 'test placement cases passed\n'
