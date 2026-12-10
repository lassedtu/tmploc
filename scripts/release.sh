#!/usr/bin/env bash
# Makes a signed tmploc release and publishes it on GitHub.
#
# Usage: scripts/release.sh VERSION
#
# The version must be the version in Cargo.toml. The script builds the
# binary for this computer. To add binaries for other architectures, put
# them in dist/ as tmploc-VERSION-ARCH-linux before you run the script.
#
# Settings (environment):
#   TMPLOC_REPO          GitHub repository (default: lassedtu/tmploc)
#   TMPLOC_SIGNING_KEY   minisign secret key
#                        (default: ~/.local/share/tmploc-release/minisign.key)
#   TMPLOC_NO_PUBLISH=1  Make the files in dist/, but do not publish them.
set -euo pipefail

version=${1:?Usage: scripts/release.sh VERSION}
repo=${TMPLOC_REPO:-lassedtu/tmploc}
key=${TMPLOC_SIGNING_KEY:-$HOME/.local/share/tmploc-release/minisign.key}
cd "$(dirname "$0")/.."

crate_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
if [[ $crate_version != "$version" ]]; then
  echo "Cargo.toml has version $crate_version, not $version" >&2
  exit 1
fi
if [[ -n $(git status --porcelain) ]]; then
  echo "The working tree has changes. Commit them first." >&2
  exit 1
fi
if [[ ! -f $key ]]; then
  echo "The signing key $key does not exist." >&2
  exit 1
fi
if command -v minisign >/dev/null; then
  sign=(minisign -S -s "$key" -m)
elif command -v rsign >/dev/null; then
  # -W: the key has no password.
  sign=(rsign sign -W -s "$key" -x dist/latest.json.minisig)
else
  echo "Install minisign or rsign2 to sign the release." >&2
  exit 1
fi

cargo test --quiet
cargo clippy --all-targets --quiet -- -D warnings
cargo build --release --locked

mkdir -p dist
rm -f dist/latest.json dist/latest.json.minisig
host="tmploc-$version-$(uname -m)-linux"
cp target/release/tmploc "dist/$host"

# latest.json lists each binary with its SHA-256 checksum. The
# signature of latest.json covers the checksums.
base="https://github.com/$repo/releases/download/v$version"
{
  printf '{\n  "version": "%s",\n' "$version"
  printf '  "notes": "https://github.com/%s/releases/tag/v%s",\n' "$repo" "$version"
  printf '  "assets": {'
  separator=""
  for file in dist/tmploc-"$version"-*-linux; do
    name=$(basename "$file")
    target=${name#tmploc-"$version"-}
    sum=$(sha256sum "$file" | cut -d' ' -f1)
    printf '%s\n    "%s": { "url": "%s/%s", "sha256": "%s" }' \
      "$separator" "$target" "$base" "$name" "$sum"
    separator=","
  done
  printf '\n  }\n}\n'
} > dist/latest.json
"${sign[@]}" dist/latest.json
echo "Made the release files in dist/:"
ls -l dist/

if [[ ${TMPLOC_NO_PUBLISH:-} == 1 ]]; then
  exit 0
fi
git tag -a "v$version" -m "tmploc $version"
git push origin "v$version"
gh release create "v$version" --repo "$repo" --title "tmploc $version" \
  --generate-notes dist/latest.json dist/latest.json.minisig dist/tmploc-"$version"-*-linux
