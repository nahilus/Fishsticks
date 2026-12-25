#!/bin/bash
# After a shader test has crashed: say on which processor, and where.
# Runs each shader test under a debugger until it crashes again.
lscpu | grep -E "Model name|Flags"
for name in sound gas kernel; do
    test=$(cargo test -p fs-compute --test "$name" --no-run 2>&1 | grep -oE 'target/[^)]*')
    for _ in $(seq 15); do
        timeout 120 gdb -batch -ex run -ex "info sharedlibrary" -ex "thread apply all backtrace 40" "$test" > crash.txt 2>&1
        if grep -q "received signal" crash.txt; then
            echo "$name crashed:"
            grep -v "^\[New Thread\|^\[Thread .* exited" crash.txt
            exit 0
        fi
    done
    echo "$name did not crash in 15 runs"
done
