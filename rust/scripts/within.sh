#!/usr/bin/env bash
# Runs a program, and when it takes longer than this, says where it hangs and ends it. For GitHub's Linux and Mac machines.
#
#   scripts/within.sh <seconds> <program> [arguments]
set -u
most=$1
shift
"$@" &
first=$!
for ((second = 0; second < most; second++)); do
    kill -0 $first 2>/dev/null || { wait $first; exit; }
    sleep 1
done
# cargo starts the program that hangs.
last=$first
all=$first
while next=$(pgrep -P "$last" | head -1) && [ -n "$next" ]; do
    last=$next
    all="$next $all"
done
echo "FAIL It still runs after $most seconds: $*"
if [ "$(uname)" = Darwin ]; then
    sample "$last" 2 -mayDie 2>/dev/null | sed -n '/Call graph/,/Total number/p' | head -150
else
    sudo gdb -p "$last" -batch -ex 'thread apply all backtrace 40' 2>/dev/null | grep -v '^\[New' | head -150
fi
kill -9 $all 2>/dev/null
exit 124
