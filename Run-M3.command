#!/bin/zsh
set -eu
cd -- "${0:A:h}"
app="$PWD/target/m3/Glint.app"
if [[ ! -x "$app/Contents/MacOS/Glint" ]]; then
    ./tools/build-local
fi
exec open "$app"
