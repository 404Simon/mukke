#!/bin/bash
set -euo pipefail

export HOME=/root XDG_RUNTIME_DIR=/tmp

test "$(mukke --version)" = "mukke $1"
status=0
timeout 10 xvfb-run -a mukke-desktop || status=$?
test "$status" = 124
mukke status
