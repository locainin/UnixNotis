#!/usr/bin/env bash
set -euo pipefail

# Check all modules in one pass so a workspace split across many files stays inexpensive
shopt -s globstar nullglob
sources=(crates/*/src/**/*.rs)
if (( $# != 0 || ${#sources[@]} == 0 )); then
    printf 'run tests/check-test-placement.sh from the repository root\n' >&2
    exit 1
fi

awk '
    function report(file, line, message) {
        printf "%s:%d: %s\n", file, line, message
        failed = 1
    }

    function follow(file, i) {
        if (!(file in sources) || reached[file]) return
        reached[file] = 1
        for (i = 1; i <= count[file]; ++i)
            follow(child[file, i])
    }

    # Match relative #[path] components against the filenames collected by the shell
    function normalize(path, parts, i, n, depth, result) {
        if (path ~ /^\//) return path
        n = split(path, parts, "/")
        depth = 0
        for (i = 1; i <= n; ++i) {
            if (parts[i] == "" || parts[i] == ".") continue
            if (parts[i] == ".." && depth && parts[depth] != "..")
                --depth
            else
                parts[++depth] = parts[i]
        }
        result = parts[1]
        for (i = 2; i <= depth; ++i) result = result "/" parts[i]
        return depth ? result : "."
    }

    function link_module(file) {
        if (file in sources)
            child[FILENAME, ++count[FILENAME]] = file
    }

    function check_pending() {
        if (cfg_line)
            report(current, cfg_line, "test module declaration is incomplete")
        cfg_line = 0
    }

    # Include empty modules, which never trigger the first-record rule
    BEGIN {
        for (i = 1; i < ARGC; ++i) sources[ARGV[i]] = 1
    }

    FNR == 1 {
        check_pending()
        current = FILENAME
        in_tests = current ~ /\/tests\//
        explicit_path = ""
        directory = current
        sub(/[^/]+$/, "", directory)
        module_dir = current
        sub(/\.rs$/, "/", module_dir)
        if (current ~ /\/(lib|main|mod)\.rs$/) module_dir = directory
    }

    !in_tests && /#\[cfg\(test\)\]/ { cfg_line = FNR; next }

    /^[[:space:]]*#\[path[[:space:]]*=[[:space:]]*"/ {
        split($0, quoted, "\"")
        explicit_path = normalize(quoted[2])
        if (explicit_path ~ /^(\.\.\/)+tests\//)
            report(current, FNR, "test module must use its source directory tests tree")
        next
    }

    /^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?mod[[:space:]]+(r#)?[[:alnum:]_]+[[:space:]]*;/ {
        if (explicit_path != "") {
            link_module(normalize(directory explicit_path))
        } else {
            name = $0
            sub(/^.*mod[[:space:]]+(r#)?/, "", name)
            sub(/[[:space:]]*;.*/, "", name)
            link_module(module_dir name ".rs")
            link_module(module_dir name "/mod.rs")
        }
        cfg_line = 0
        explicit_path = ""
        next
    }

    in_tests { next }
    /#\[(tokio::|gtk::)?test\]/ {
        report(current, FNR, "test body must live under a /tests directory")
    }
    /#\[cfg\(all\(test|#\[cfg_attr\([^]]*test|cfg!\(test\)/ {
        report(current, FNR, "test-only condition must live under a /tests directory")
    }
    /(^|[^A-Za-z0-9_])([A-Za-z0-9_]+_for_test|test_override)([^A-Za-z0-9_]|$)/ {
        report(current, FNR, "test-only helper must live under a /tests directory")
    }
    cfg_line && !/^[[:space:]]*($|\/\/|#\[)/ {
        report(current, cfg_line, "test-only code must live under a /tests directory")
        cfg_line = 0
    }

    END {
        check_pending()
        # A reference inside an abandoned module cannot make a test reachable
        for (file in sources)
            if (file ~ /\/src\/(lib|main|bin\/[^/]+|bin\/[^/]+\/main)\.rs$/)
                follow(file)
        for (file in sources) {
            if (file ~ /\/tests\// && !reached[file])
                report(file, 1, "test source is not wired into the Rust module graph")
            if (file ~ /\/src\/test_support/)
                report(file, 1, "test support must live under a /tests directory")
        }
        exit failed
    }
' "${sources[@]}"

printf 'all test code is contained under mirrored /tests directories\n'
