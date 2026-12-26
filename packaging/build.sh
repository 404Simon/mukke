#!/bin/bash
set -euo pipefail

site=$1
GNUPGHOME=$(mktemp -d)
export GNUPGHOME

gpg --batch --quiet --import "$SIGNING_KEY"
sign() { gpg --batch --yes --digest-algo SHA512 "$@"; }

mkdir -p "$site"/{deb/{pool,dists/stable/main/binary-amd64/by-hash/SHA256},rpm}
cp packaging/mukke.{sources,repo} "$site"
gpg --export > "$site/mukke-archive-keyring.gpg"
gpg --armor --export > "$site/mukke.asc"

key_date=$(gpg --list-keys --with-colons | awk -F: '$1 == "sub" && $6 > date { date = $6 } END { print date }')
SOURCE_DATE_EPOCH=$key_date \
    VERSION=$(date --utc --date="@$key_date" +%Y.%m.%d) \
    KEYRING=$site/mukke-archive-keyring.gpg \
    nfpm package --config packaging/keyring.yaml --packager deb --target "$site/deb/pool"
nfpm package --config packaging/mukke.yaml --packager deb --target "$site/deb/pool"
nfpm package --config packaging/mukke.yaml --packager rpm --target "$site/rpm"
find previous -name '*.deb' -exec cp -t "$site/deb/pool" {} +
find previous -name '*.rpm' -exec cp -t "$site/rpm" {} +

createrepo_c --quiet "$site/rpm"
sign --armor --detach-sign "$site/rpm/repodata/repomd.xml"

cd "$site/deb"
packages=dists/stable/main/binary-amd64
apt-ftparchive packages pool > $packages/Packages
gzip --keep --no-name $packages/Packages
for index in $packages/Packages{,.gz}; do
    cp "$index" "$packages/by-hash/SHA256/$(sha256sum < "$index" | cut -d ' ' -f 1)"
done
apt-ftparchive \
    -o APT::FTPArchive::Release::Origin=mukke \
    -o APT::FTPArchive::Release::Label=mukke \
    -o APT::FTPArchive::Release::Suite=stable \
    -o APT::FTPArchive::Release::Codename=stable \
    -o APT::FTPArchive::Release::Architectures=amd64 \
    -o APT::FTPArchive::Release::Components=main \
    -o APT::FTPArchive::Release::Acquire-By-Hash=yes \
    release dists/stable > "$GNUPGHOME/Release"
mv "$GNUPGHOME/Release" dists/stable/Release
sign --clearsign --output dists/stable/InRelease dists/stable/Release
sign --armor --detach-sign --output dists/stable/Release.gpg dists/stable/Release
