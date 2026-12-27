#!/bin/zsh
set -eu
cd -- "${0:A:h}"
if ! command -v cargo >/dev/null && [[ -f "$HOME/.cargo/env" ]]; then
    . "$HOME/.cargo/env"
fi
exec cargo run --release --locked --bin glint-m0 -- "$@"
