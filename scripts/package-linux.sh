#!/usr/bin/env bash
# Make the Linux downloads (.deb, .rpm and AppImage) from the release build for this machine's processor.
# Needs: dpkg-dev, rpm, desktop-file-utils, curl.
#
# Usage: scripts/package-linux.sh <version> <output-dir>
set -euo pipefail
cd "$(dirname "$0")/.."

version=${1:?usage: $0 <version> <output-dir>}
out=$(mkdir -p "${2:?usage: $0 <version> <output-dir>}" && cd "$2" && pwd)

case "$(uname -m)" in
x86_64)
    arch=x86_64 deb_arch=amd64 triple=x86_64-unknown-linux-gnu
    tool_sha=46fdd785094c7f6e545b61afcfb0f3d98d8eab243f644b4b17698c01d06083d1
    runtime_sha=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
aarch64)
    arch=aarch64 deb_arch=arm64 triple=aarch64-unknown-linux-gnu
    tool_sha=04f45ea45b5aa07bb2b071aed9dbf7a5185d3953b11b47358c1311f11ea94a96
    runtime_sha=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
*)
    echo "unsupported processor: $(uname -m)" >&2
    exit 1
    ;;
esac
name=rustomnia-$version-linux-$arch
bin=target/$triple/release/rustomnia

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The files as they are installed, shared by all three formats.
root=$work/root
install -Dm755 "$bin" "$root/usr/bin/rustomnia"
install -Dm644 packaging/linux/rustomnia.desktop "$root/usr/share/applications/rustomnia.desktop"
install -Dm644 assets/icon/rustomnia.svg "$root/usr/share/icons/hicolor/scalable/apps/rustomnia.svg"
for f in LICENSE-APACHE LICENSE-MIT NOTICE THIRD_PARTY_LICENSES.md; do
    install -Dm644 "$f" "$root/usr/share/doc/rustomnia/$f"
done

# .deb: the linked libraries come from dpkg-shlibdeps; the ones gpui loads at run time are added by name.
mkdir -p "$work/shlibs/debian"
echo 'Source: rustomnia' >"$work/shlibs/debian/control"
linked=$(cd "$work/shlibs" && dpkg-shlibdeps -O "$root/usr/bin/rustomnia" 2>/dev/null | sed 's/^shlibs:Depends=//')
[[ -n $linked ]]
deb=$work/deb
cp -a "$root" "$deb"
mkdir "$deb/DEBIAN"
cat >"$deb/DEBIAN/control" <<CONTROL
Package: rustomnia
Version: $version
Architecture: $deb_arch
Maintainer: rustomnia contributors <darthgoldstein@users.noreply.github.com>
Section: devel
Priority: optional
Depends: $linked, fonts-dejavu-core, libvulkan1, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0
Recommends: mesa-vulkan-drivers, git, xdg-utils
Homepage: https://github.com/darthgoldstein/insomnia-rs
Description: Desktop API client for HTTP, GraphQL, WebSocket and gRPC
CONTROL
dpkg-deb --root-owner-group -Zxz --build "$deb" "$out/$name.deb"

# .rpm: rpmbuild finds the linked libraries itself.
cat >"$work/rustomnia.spec" <<SPEC
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
Name: rustomnia
Version: $version
Release: 1
Summary: Desktop API client for HTTP, GraphQL, WebSocket and gRPC
License: MIT OR Apache-2.0
URL: https://github.com/darthgoldstein/insomnia-rs
# The app stops at startup on a system with none of the fonts it looks for.
Requires: dejavu-sans-fonts, dejavu-sans-mono-fonts, vulkan-loader, libwayland-client, libxkbcommon, libxkbcommon-x11
Recommends: mesa-vulkan-drivers, git, xdg-utils

%description
Desktop API client for HTTP, GraphQL, WebSocket and gRPC.

%install
cp -a $root/. %{buildroot}/

%files
/usr/bin/rustomnia
/usr/share/applications/rustomnia.desktop
/usr/share/icons/hicolor/scalable/apps/rustomnia.svg
/usr/share/doc/rustomnia
SPEC
rpmbuild -bb --target "$arch" \
    --define "_topdir $work/rpm" --define "_rpmdir $out" \
    --define "_rpmfilename $name.rpm" --define "_binary_payload w9.gzdio" \
    "$work/rustomnia.spec"

# AppImage: the same files in one runnable file. It uses the system's graphics and keyboard libraries.
fetch() {
    curl -sSfL -o "$2" "$1"
    echo "$3  $2" | sha256sum -c -
}
fetch "https://github.com/AppImage/appimagetool/releases/download/1.9.0/appimagetool-$arch.AppImage" \
    "$work/appimagetool" "$tool_sha"
fetch "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$arch" \
    "$work/runtime" "$runtime_sha"
chmod +x "$work/appimagetool"
appdir=$work/AppDir
cp -a "$root" "$appdir"
cp packaging/linux/rustomnia.desktop assets/icon/rustomnia.svg "$appdir/"
ln -s rustomnia.svg "$appdir/.DirIcon"
ln -s usr/bin/rustomnia "$appdir/AppRun"
ARCH=$arch APPIMAGE_EXTRACT_AND_RUN=1 "$work/appimagetool" --no-appstream \
    --runtime-file "$work/runtime" "$appdir" "$out/$name.AppImage"

ls -l "$out"
