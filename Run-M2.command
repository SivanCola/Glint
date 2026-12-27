#!/bin/zsh
set -eu
cd -- "${0:A:h}"
app="$PWD/dist/history/m2/Rune Monitor.app"
if [[ ! -x "$app/Contents/MacOS/rune-monitor" ]]; then
    printf '%s\n' "未找到本机 M2 归档。当前源码请使用 Run.command。" >&2
    exit 1
fi
exec open "$app"
