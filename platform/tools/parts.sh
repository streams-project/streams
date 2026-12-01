# The loop ./check runs its parts with. Sourced, not run.
#
# The caller sets PARTS to the names in order, defines part_<name> for each, and calls
# `parts_main "$@"`. Each part runs in a shell of its own with `set -e`, so it stops at its first
# failing command, and the next part runs whatever the one before it did.
#
# No part is ever called from an `if`, `||`, `&&` or `!`: a shell ignores `set -e` inside anything
# called that way, and a command failing in the middle of a part would be passed over.
# tools/test_check_parts.py fails if that happens.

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
    trap 'echo "check: stopped" >&2; exit 130' INT TERM
    for parts_name in "$@"; do
        echo
        echo "== $parts_name"
        parts_from=$(date +%s)
        set +e
        (
            set -eu
            "part_$parts_name"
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
    return "$parts_failed"
}
