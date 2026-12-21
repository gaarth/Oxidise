#!/bin/sh
set -eu
test "$(id -u)" = 65534
test "$(awk '$1 == "CapEff:" {print $2}' /proc/self/status)" = 0000000000000000
test "$(awk '$1 == "NoNewPrivs:" {print $2}' /proc/self/status)" = 1
test "$(cat /sys/fs/cgroup/memory.max)" = 134217728
test "$(cat /sys/fs/cgroup/memory.swap.max)" = 0
test "$(cat /sys/fs/cgroup/pids.max)" = 32
test "$(cat /sys/fs/cgroup/cpu.max)" = "100000 100000"
test "$(ls /sys/class/net)" = lo
if env | grep -Eiq '^(http|https|all|ftp|no)_proxy=.+'; then exit 83; fi
if (echo test >/probe) 2>/dev/null; then exit 80; fi
if (echo test >/write-check) 2>/dev/null; then exit 81; fi
IFS= read -r test_case
case "$test_case" in
  timeout) sleep 10 ;;
  excess) head -c 100000 /dev/zero ;;
  failed) echo "fixture exited" >&2; exit 19 ;;
  clean) cat ;;
  *) exit 82 ;;
esac
