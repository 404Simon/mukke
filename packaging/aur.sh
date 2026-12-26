#!/bin/bash
set -euo pipefail

package=$1 version=$2 output=$3
build=$(mktemp -d)

pacman -Syu --noconfirm namcap vulkan-swrast xorg-server-xvfb xorg-xauth

cp "$package" "$build"
sum=$(sha256sum "$package" | cut -d ' ' -f 1)
sed "s/@VERSION@/$version/; s/@SHA256@/$sum/" packaging/PKGBUILD > "$build/PKGBUILD"

useradd builder
echo 'builder ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/builder
chown -R builder "$build"
cd "$build"
runuser -u builder -- makepkg --syncdeps --noconfirm
runuser -u builder -- makepkg --printsrcinfo > .SRCINFO
namcap PKGBUILD mukke-bin-*.pkg.tar.zst

pacman -U --noconfirm mukke-bin-*.pkg.tar.zst
"$OLDPWD/packaging/smoke.sh" "$version"
pacman -Rns --noconfirm mukke-bin
test ! -e /usr/bin/mukke

install -Dm644 -t "$output" PKGBUILD .SRCINFO
