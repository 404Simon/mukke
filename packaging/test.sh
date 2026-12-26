#!/bin/bash
set -euo pipefail

older=$1 newer=$2 version=$3
export HOME=/root XDG_RUNTIME_DIR=/tmp

serve() {
    rm -rf /repo
    mkdir /repo
    cp -R "$1/." /repo
    sed -i 's|https://404simon.github.io/mukke|file:///repo|' /repo/mukke.{sources,repo}
}

if command -v apt-get > /dev/null; then
    export DEBIAN_FRONTEND=noninteractive
    refresh() { apt-get update; }
    install() { apt-get install -y "$@"; }
    upgrade() { apt-get upgrade -y; }
    remove() { apt-get purge -y mukke; }
    package_version() { dpkg-query -W -f '${Version}' mukke; }
    add_repo() {
        cp /repo/mukke-archive-keyring.gpg /usr/share/keyrings/
        cp /repo/mukke.sources /etc/apt/sources.list.d/
    }
    extras=(xvfb xauth)
else
    refresh() { dnf makecache -y --refresh; }
    install() { dnf install -y "$@"; }
    upgrade() { dnf upgrade -y mukke; }
    remove() { dnf remove -y mukke; }
    package_version() { rpm -q --qf '%{VERSION}-%{RELEASE}' mukke; }
    add_repo() { cp /repo/mukke.repo /etc/yum.repos.d/; }
    extras=(xorg-x11-server-Xvfb xorg-x11-xauth)
fi

serve "$older"
add_repo
refresh
install mukke
test "$(package_version)" = 0.0.1-1

serve "$newer"
refresh
upgrade
test "$(package_version)" = "$version-1"
mukke --version

install "${extras[@]}"
status=0
timeout 10 xvfb-run -a mukke-desktop || status=$?
test "$status" = 124
mukke status

remove
test ! -e /usr/bin/mukke
test ! -e /usr/lib/systemd/user/mukke.service
