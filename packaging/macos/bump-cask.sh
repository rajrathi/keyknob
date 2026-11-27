#!/bin/bash
# Points the Homebrew cask at a published release:
#
#   ./packaging/macos/bump-cask.sh 0.1.0
#
# Downloads Keyknob_<version>_universal.dmg from the GitHub release, computes
# its SHA-256, and pushes the new version and checksum to the tap repository.
# Needs `gh` signed in to an account that can push to the tap (set GH_TOKEN
# to use another account for just this command).
set -euo pipefail

version="${1:?usage: $0 <version, e.g. 0.1.0>}"
version="${version#v}"
src="${KEYKNOB_REPO:-rajrathi/keyknob}"
tap="${KEYKNOB_TAP:-rajrathi/homebrew-keyknob}"
dmg="Keyknob_${version}_universal.dmg"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
name="${GIT_AUTHOR_NAME:-$(git -C "$repo" config user.name || echo keyknob)}"
email="${GIT_AUTHOR_EMAIL:-$(git -C "$repo" config user.email || echo keyknob@users.noreply.github.com)}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

gh release download "v${version}" -R "$src" -p "$dmg" -D "$work"
sha="$(sha256sum "$work/$dmg" 2>/dev/null || shasum -a 256 "$work/$dmg")"
sha="${sha%% *}"
echo "$dmg sha256 $sha"

token="${GH_TOKEN:-$(gh auth token)}"
git clone -q "https://x-access-token:${token}@github.com/${tap}.git" "$work/tap"
cask="$work/tap/Casks/keyknob.rb"
sed -i.bak -e "s/^  version \".*\"/  version \"${version}\"/" -e "s/^  sha256 .*/  sha256 \"${sha}\"/" "$cask"
rm -f "$cask.bak"
cd "$work/tap"
if git diff --quiet; then
  echo "The cask already points at ${version}."
  exit 0
fi
git -c user.name="$name" -c user.email="$email" commit -qam "keyknob ${version}"
git push -q origin HEAD
echo "Pushed: brew upgrade --cask keyknob now installs ${version}."
