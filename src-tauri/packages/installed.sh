#!/bin/sh
# Lets users ping right away instead of after the next start, but only if nobody has decided anything else:
# "1 0" is what the kernel begins with.
range=/proc/sys/net/ipv4/ping_group_range
if [ "$(tr -s '[:blank:]' ' ' < $range 2>/dev/null)" = "1 0" ]; then
  echo "0 2147483647" > $range 2>/dev/null || true
fi
exit 0
