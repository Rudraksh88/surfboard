#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p build
stack_native_library=build/stacks-native/libstacks-native.so
stack_native_stamp=build/stacks-native/.source-stamp
stack_needs_build=0
if [[ ! -f "$stack_native_library" || ! -f "$stack_native_stamp" || ! -f build/stacks-native/Surfboard/Stacks/Native/libstacks-nativeplugin.so ]]; then
    stack_needs_build=1
fi
for stack_source in stacks/native/*; do
    if [[ "$stack_source" -nt "$stack_native_stamp" ]]; then stack_needs_build=1; fi
done
if (( stack_needs_build )); then
    cmake -S stacks/native -B build/stacks-native -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=ON > build/stacks-native-configure.log
    cmake --build build/stacks-native --parallel 2 > build/stacks-native-build.log
    touch "$stack_native_stamp"
fi
# The runtime and its launcher are part of the dock binary (surfboard --stacks).
cargo build --quiet
exec target/debug/surfboard --stacks "$@"
