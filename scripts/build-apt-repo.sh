#!/usr/bin/env bash
# Builds and signs the static APT repository served by GitHub Pages.
#
# Downloads every published release's .deb assets (or uses
# SASHIMI_APT_SOURCE_DIR for local tests), lays out pool/ and dists/ under
# site/apt, and signs the repository with the key in the APT_GPG_* secrets.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APT_DIR="${SASHIMI_APT_DIR:-$REPO_ROOT/site/apt}"
SOURCE_DIR="${SASHIMI_APT_SOURCE_DIR:-}"
ARCH="${SASHIMI_APT_ARCH:-amd64}"
DIST="stable"
COMPONENT="main"

: "${APT_GPG_PRIVATE_KEY:?APT_GPG_PRIVATE_KEY is required}"
: "${APT_GPG_PASSPHRASE:?APT_GPG_PASSPHRASE is required}"

workdir="$(mktemp -d)"
gnupghome="$workdir/gnupg"
debdir="$workdir/debs"
mkdir -p "$gnupghome" "$debdir"
chmod 700 "$gnupghome"
trap 'rm -rf "$workdir"' EXIT
export GNUPGHOME="$gnupghome"

if [[ -n "$SOURCE_DIR" ]]; then
  shopt -s nullglob
  debs=("$SOURCE_DIR"/*.deb)
  shopt -u nullglob
  if (( ${#debs[@]} == 0 )); then
    echo "No .deb files found in $SOURCE_DIR" >&2
    exit 1
  fi
  cp "${debs[@]}" "$debdir/"
else
  : "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required when SASHIMI_APT_SOURCE_DIR is not set}"
  mapfile -t tags < <(
    gh release list --repo "$GITHUB_REPOSITORY" --limit 100 \
      --exclude-drafts --exclude-pre-releases \
      --json tagName --jq '.[].tagName' | sort -V
  )
  if (( ${#tags[@]} == 0 )); then
    echo "No published releases found in $GITHUB_REPOSITORY" >&2
    exit 1
  fi
  for tag in "${tags[@]}"; do
    gh release download "$tag" --repo "$GITHUB_REPOSITORY" \
      --pattern '*.deb' --dir "$debdir" --clobber || \
      echo "warning: release $tag has no .deb asset" >&2
  done
fi

if ! find "$debdir" -type f -name '*.deb' | grep -q .; then
  echo "No .deb package available to publish" >&2
  exit 1
fi

rm -rf "$APT_DIR/dists" "$APT_DIR/pool"
mkdir -p \
  "$APT_DIR/dists/$DIST/$COMPONENT/binary-$ARCH" \
  "$APT_DIR/pool/$COMPONENT"

for deb in "$debdir"/*.deb; do
  pkg="$(dpkg-deb -f "$deb" Package)"
  arch="$(dpkg-deb -f "$deb" Architecture)"
  version="$(dpkg-deb -f "$deb" Version)"
  if [[ -z "$pkg" || -z "$version" ]]; then
    echo "Invalid .deb package metadata in $deb" >&2
    exit 1
  fi
  if [[ "$arch" != "$ARCH" ]]; then
    echo "Skipping $(basename "$deb") (architecture $arch != $ARCH)" >&2
    continue
  fi
  dest="$APT_DIR/pool/$COMPONENT/${pkg:0:1}/$pkg"
  mkdir -p "$dest"
  cp "$deb" "$dest/$(basename "$deb")"
done

if ! find "$APT_DIR/pool" -type f -name '*.deb' | grep -q .; then
  echo "No $ARCH packages found to publish" >&2
  exit 1
fi

packages_rel="dists/$DIST/$COMPONENT/binary-$ARCH/Packages"
(
  cd "$APT_DIR"
  apt-ftparchive packages pool > "$packages_rel"
  gzip -9 -c "$packages_rel" > "$packages_rel.gz"
  apt-ftparchive \
    -o APT::FTPArchive::Release::Origin="Sashimi" \
    -o APT::FTPArchive::Release::Label="Sashimi" \
    -o APT::FTPArchive::Release::Suite="$DIST" \
    -o APT::FTPArchive::Release::Codename="$DIST" \
    -o APT::FTPArchive::Release::Architectures="$ARCH" \
    -o APT::FTPArchive::Release::Components="$COMPONENT" \
    -o APT::FTPArchive::Release::Description="Sashimi APT repository" \
    release "dists/$DIST" > "dists/$DIST/Release"
)

printf '%s' "$APT_GPG_PRIVATE_KEY" | gpg --batch --quiet --import
fpr="$(gpg --batch --with-colons --list-secret-keys | \
  awk -F: '$1 == "fpr" { print $10; exit }')"
if [[ -z "$fpr" ]]; then
  echo "Failed to import the APT signing key" >&2
  exit 1
fi

gpg --batch --yes --pinentry-mode loopback --passphrase-fd 3 \
  --digest-algo SHA256 --clearsign \
  --output "$APT_DIR/dists/$DIST/InRelease" \
  "$APT_DIR/dists/$DIST/Release" 3<<<"$APT_GPG_PASSPHRASE"
gpg --batch --yes --pinentry-mode loopback --passphrase-fd 3 \
  --digest-algo SHA256 --armor --detach-sign \
  --output "$APT_DIR/dists/$DIST/Release.gpg" \
  "$APT_DIR/dists/$DIST/Release" 3<<<"$APT_GPG_PASSPHRASE"
gpg --batch --export "$fpr" > "$APT_DIR/sashimi-archive-keyring.gpg"
chmod 644 "$APT_DIR/sashimi-archive-keyring.gpg"
gpg --batch --verify "$APT_DIR/dists/$DIST/InRelease" >/dev/null 2>&1

echo "APT repository built in $APT_DIR (fingerprint $fpr)"
