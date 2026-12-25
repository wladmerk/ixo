#!/usr/bin/env bash
# Replays our patches onto the newest upstream release, tests, and builds the .deb.
#   mine/update.sh            newest release tag
#   mine/update.sh <ref>      a given tag or branch, e.g. upstream/main
#   mine/update.sh --build    just test and package the current tree
set -euo pipefail
cd "$(dirname "$0")/.."

if [[ "${1:-}" != "--build" ]]; then
    [[ -z "$(git status --porcelain)" ]] || { echo "Commit or stash your changes first." >&2; exit 1; }
    git fetch --tags upstream
    target="${1:-$(git tag --list 'v*' --sort=-v:refname | grep -v -- - | head -n1)}"
    # Only our own commits are replayed: those after the upstream commit we are based on.
    base="$(git merge-base HEAD upstream/main)"
    git branch -f "backup/$(git branch --show-current)" HEAD
    echo "Rebasing onto $target"
    git rebase --onto "$target" "$base" || {
        echo "Conflict: fix the files, then 'git add' them and 'git rebase --continue'," >&2
        echo "and finish with: mine/update.sh --build   (undo: git rebase --abort)" >&2
        exit 1
    }
fi

# Downloads the matching Chromium engine if upstream moved to a newer one.
python3 scripts/fetch-cef-codecs.py
export IXO_PERSONAL_BUILD=1 IXO_RELEASE_BUILD=1
LD_LIBRARY_PATH="$(find "$PWD/.cef-sdk" -name libcef.so -printf '%T@ %h\n' | sort -rn | head -n1 | cut -d' ' -f2-)"
export LD_LIBRARY_PATH
cargo build --release --locked
cargo test --release --locked || echo "WARNING: some tests failed, see above." >&2
version="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)"
bash packaging/linux/build-linux-packages.sh "$version+wlad$(git rev-list --count upstream/main..HEAD)"
echo
echo "Install with:  sudo apt install $PWD/$(ls dist/linux/*.deb)"
