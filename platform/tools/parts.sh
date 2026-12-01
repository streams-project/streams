# The loop ./check runs its parts with. Sourced, not run.
#
# The caller sets PARTS to the names in order, defines part_<name> for each, and calls
# `parts_main "$@"`. Each part runs in a shell of its own with `set -e`, so it stops at its first
# failing command, and the next part runs whatever the one before it did.
#
# No part is ever called from an `if`, `||`, `&&` or `!`: a shell ignores `set -e` inside anything
# called that way, and a command failing in the middle of a part would be passed over.
# tools/test_check_parts.py fails if that happens.

# `run <command>` runs one command of a part and carries on when it fails, so one run reports every
# failing command and not only the first. The part still fails at its end, and the summary names
# each failed command. A command whose meaning depends on one before it, such as a `cd`, is
# written plainly instead, and stops the part at once.
#
# Only a program may be run this way, never a shell function: inside the test that `run` makes, a
# shell ignores `set -e` in a function, and a failure in its middle would be passed over.
run() {
    case "$(type "$1" 2>/dev/null)" in
        *function*)
            echo "check: run takes a program, and $1 is a shell function" >&2
            printf '%s\t%s\n' "$parts_name" "run $1 (a shell function)" >> "$parts_failures"
            return 0
            ;;
    esac
    run_from=$(date +%s)
    if "$@"; then
        :
    else
        echo "check: this command failed: $*" >&2
        printf '%s\t%s\n' "$parts_name" "$*" >> "$parts_failures"
    fi
    echo "  took $(($(date +%s) - run_from)) s: $*"
}

# Record a failure that is a judgement and not a command's exit, and carry on.
parts_fail() {
    echo "check: $*" >&2
    printf '%s\t%s\n' "$parts_name" "$*" >> "$parts_failures"
}

# One checksum over every file under the folders given, names included, so a changed, added or
# removed file changes it. Read from this disk: staged and unstaged files count the same.
parts_sum() {
    find "$@" -type f | LC_ALL=C sort | while IFS= read -r parts_file; do
        cksum "$parts_file"
    done | cksum
}

parts_main() {
    if [ "${1:-}" = "--list" ]; then
        for parts_name in $PARTS; do echo "$parts_name"; done
        return 0
    fi
    if [ "$#" -eq 0 ]; then
        # shellcheck disable=SC2086 # the names are meant to split
        set -- $PARTS
    fi
    # Every name is read before any part runs, so a typing mistake costs a second and not an hour.
    for parts_name in "$@"; do
        case " $PARTS " in
            *" $parts_name "*) ;;
            *)
                echo "check: no part called '$parts_name'. The parts are: $PARTS" >&2
                return 2
                ;;
        esac
    done

    parts_failed=0
    parts_summary=""
    parts_failures=$(mktemp "${TMPDIR:-/tmp}/check-failures.XXXXXX")
    trap 'rm -f "$parts_failures"; echo "check: stopped" >&2; exit 130' INT TERM
    for parts_name in "$@"; do
        echo
        echo "== $parts_name"
        parts_from=$(date +%s)
        set +e
        (
            set -eu
            "part_$parts_name"
            # The commands that carried on: any of them failing fails the part.
            ! grep -q "^$parts_name	" "$parts_failures"
        )
        parts_code=$?
        set -e
        parts_took=$(($(date +%s) - parts_from))
        parts_word=ok
        if [ "$parts_code" -ne 0 ]; then
            parts_word=FAILED
            parts_failed=1
        fi
        parts_summary="$parts_summary$(printf '  %-6s %-9s %5d s' "$parts_word" "$parts_name" "$parts_took")
"
    done
    echo
    echo "check summary"
    printf '%s' "$parts_summary"
    if [ -s "$parts_failures" ]; then
        echo
        echo "failed commands"
        sed 's/	/: /; s/^/  /' "$parts_failures"
    fi
    rm -f "$parts_failures"
    return "$parts_failed"
}
