#!/usr/bin/env bash
# Build an RPM package for the OpenPencil Rust desktop shell + `op` CLI.
#
# The payload is the same usr/ tree as the .deb (package-linux-common.sh).
# Binaries are packaged as built: no strip, no debuginfo subpackage.
#
# Usage:
#   package-rpm.sh --desktop-bin PATH --cli-bin PATH --icon PATH \
#                  --version X.Y.Z --arch x86_64|aarch64 --out-dir DIR \
#                  [--layout-only]
#
#   --layout-only  stage and print the tree and spec without invoking rpmbuild,
#                  so the layout logic can be smoke-tested on machines without
#                  it (e.g. macOS dev boxes). CI always does the full build.
#
# Output: <out-dir>/OpenPencil-<version>-<x64|arm64>-linux.rpm

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=package-linux-common.sh
source "$SCRIPT_DIR/package-linux-common.sh"

DESKTOP_BIN="" CLI_BIN="" ICON_PNG="" VERSION="" RPM_ARCH="" OUT_DIR=""
LAYOUT_ONLY=0

usage() {
  sed -n '2,16p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
  exit "${1:-1}"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --desktop-bin) DESKTOP_BIN="$2"; shift 2 ;;
    --cli-bin)     CLI_BIN="$2"; shift 2 ;;
    --icon)        ICON_PNG="$2"; shift 2 ;;
    --version)     VERSION="$2"; shift 2 ;;
    --arch)        RPM_ARCH="$2"; shift 2 ;;
    --out-dir)     OUT_DIR="$2"; shift 2 ;;
    --layout-only) LAYOUT_ONLY=1; shift ;;
    -h|--help)     usage 0 ;;
    *) echo "error: unknown argument '$1'" >&2; usage ;;
  esac
done

for req in DESKTOP_BIN CLI_BIN ICON_PNG VERSION RPM_ARCH OUT_DIR; do
  if [ -z "${!req}" ]; then
    echo "error: --$(echo "$req" | tr '[:upper:]_' '[:lower:]-') is required" >&2
    usage
  fi
done
for f in "$DESKTOP_BIN" "$CLI_BIN" "$ICON_PNG"; do
  [ -f "$f" ] || { echo "error: input file not found: $f" >&2; exit 1; }
done
case "$RPM_ARCH" in
  x86_64 | aarch64) ;;
  *) echo "error: --arch must be x86_64 or aarch64 (got '$RPM_ARCH')" >&2; exit 1 ;;
esac

ARTIFACT_ARCH="$(op_artifact_arch "$RPM_ARCH")"
# '-' is illegal in an RPM version; '~' sorts a prerelease before its release.
RPM_VERSION="${VERSION//-/\~}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

echo "==> staging payload tree"
op_install_usr_tree "$STAGE/payload" "$DESKTOP_BIN" "$CLI_BIN" "$ICON_PNG"

# The libraries below are not linked, so rpmbuild cannot detect them.
# Sonames (not package names) resolve on Fedora and openSUSE alike.
# The editor falls back to OpenGL without Vulkan, and only needs the X11
# libraries in an Xorg session, so both are weak dependencies (installed by
# default).
cat > "$STAGE/openpencil.spec" <<EOF
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none
%global _binary_payload w9.zstdio
%global source_date_epoch_from_changelog 0

Name:           openpencil
Version:        $RPM_VERSION
Release:        1
Summary:        Open-source AI-native vector design tool
License:        MIT
URL:            https://github.com/ZSeven-W/op-studio
Requires:       libEGL.so.1()(64bit)
Requires:       libGLESv2.so.2()(64bit)
Requires:       libgbm.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libwayland-egl.so.1()(64bit)
Requires:       hicolor-icon-theme
Recommends:     libvulkan.so.1()(64bit)
Recommends:     libX11.so.6()(64bit)
Recommends:     libX11-xcb.so.1()(64bit)
Recommends:     libXcursor.so.1()(64bit)
Recommends:     libXi.so.6()(64bit)
Recommends:     libxkbcommon-x11.so.0()(64bit)
Recommends:     shared-mime-info
Recommends:     desktop-file-utils

%description
Native desktop editor (openpencil-desktop) built on the Rust shell, plus
the op command-line client that drives the editor over MCP.
Registers the application/x-openpencil MIME type for .op and .pen files.

%install
mkdir -p %{buildroot}
cp -a "$STAGE/payload/." %{buildroot}/

%files
%attr(0755,root,root) /usr/bin/openpencil-desktop
%attr(0755,root,root) /usr/bin/op
%attr(0644,root,root) /usr/share/applications/openpencil.desktop
%attr(0644,root,root) /usr/share/mime/packages/openpencil.xml
%attr(0644,root,root) /usr/share/icons/hicolor/1024x1024/apps/openpencil.png
%attr(0644,root,root) /usr/share/pixmaps/openpencil.png
%dir %attr(0755,root,root) /usr/share/doc/openpencil
%dir %attr(0755,root,root) /usr/share/doc/openpencil/font-notices
%doc %attr(0644,root,root) /usr/share/doc/openpencil/font-notices/*
EOF

if [ "$LAYOUT_ONLY" = 1 ]; then
  echo "==> layout-only mode: staged tree"
  (cd "$STAGE/payload" && find . \( -type f -o -type l \) | sort)
  echo "==> openpencil.spec"
  cat "$STAGE/openpencil.spec"
  exit 0
fi

command -v rpmbuild >/dev/null 2>&1 || {
  echo "error: rpmbuild not found — install rpm-build or pass --layout-only" >&2
  exit 1
}

echo "==> rpmbuild"
rpmbuild -bb --quiet --target "$RPM_ARCH" \
  --define "_topdir $STAGE/rpmbuild" \
  --define "_rpmdir $STAGE/out" \
  --define "_build_name_fmt openpencil.rpm" \
  "$STAGE/openpencil.spec"

mkdir -p "$OUT_DIR"
RPM_PATH="$OUT_DIR/OpenPencil-$VERSION-$ARTIFACT_ARCH-linux.rpm"
cp "$STAGE/out/openpencil.rpm" "$RPM_PATH"
echo "Package ready: $RPM_PATH"
