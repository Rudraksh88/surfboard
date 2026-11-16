#!/bin/sh
# Fails when a library imports private Qt symbols (symbol version
# Qt_6_PRIVATE_API). Those hold only for the exact Qt a library was built
# with, and the dock runs the native module on any Qt at least that new
# (check_qt in src/stack_runtime.rs). qmlcachegen's compiled QML imports some,
# hence NO_CACHEGEN in CMakeLists.txt.
#
# Usage: check_private_qt.sh LIBRARY...
status=0
for library in "$@"; do
    symbols=$(objdump -T "$library") || exit 1
    # Guard against a silent pass: every Qt library imports public Qt 6 symbols.
    case $symbols in
        *"(Qt_6)"*) ;;
        *) echo "$library: no Qt symbol versions found"; exit 1 ;;
    esac
    private=$(printf '%s\n' "$symbols" | grep -F Qt_6_PRIVATE_API)
    if [ -n "$private" ]; then
        echo "$library imports private Qt symbols:"
        printf '%s\n' "$private"
        status=1
    fi
done
exit $status
