#!/bin/bash
# Build a .deb package for PowerSauce (CLI + TUI + GUI)

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"

cd "$ROOT_DIR"

VERSION="$(awk -F'\"' '/^version/ {print $2; exit}' Cargo.toml)"
if [ -z "$VERSION" ]; then
  echo "Error: failed to read version from Cargo.toml"
  exit 1
fi
MAINTAINER_NAME="$(git config user.name || true)"
MAINTAINER_EMAIL="$(git config user.email || true)"
if [ -z "$MAINTAINER_NAME" ]; then
  MAINTAINER_NAME="$(id -un)"
fi
if [ -z "$MAINTAINER_EMAIL" ]; then
  HOSTNAME="$(hostname -f 2>/dev/null || hostname)"
  MAINTAINER_EMAIL="$(id -un)@${HOSTNAME}"
fi
MAINTAINER="${MAINTAINER_NAME} <${MAINTAINER_EMAIL}>"
ARCH="$(dpkg --print-architecture)"
PKGNAME="powersauce"
PKGDIR="$DIST_DIR/${PKGNAME}_${VERSION}_${ARCH}"

mkdir -p "$DIST_DIR"
rm -rf "$PKGDIR"

echo "Building release binaries..."
cargo build --release --all-features

echo "Staging package files..."
mkdir -p "$PKGDIR/DEBIAN"
mkdir -p "$PKGDIR/usr/bin"
mkdir -p "$PKGDIR/usr/share/applications"
mkdir -p "$PKGDIR/usr/share/icons/hicolor/scalable/apps"

install -m 755 "$ROOT_DIR/target/release/powersauce" "$PKGDIR/usr/bin/"
install -m 755 "$ROOT_DIR/target/release/powersauce-tui" "$PKGDIR/usr/bin/"
install -m 755 "$ROOT_DIR/target/release/powersauce-gui" "$PKGDIR/usr/bin/"

install -m 644 "$ROOT_DIR/assets/powersauce.desktop" "$PKGDIR/usr/share/applications/"
install -m 644 "$ROOT_DIR/assets/powersauce.svg" "$PKGDIR/usr/share/icons/hicolor/scalable/apps/"

echo "Computing shared library dependencies..."
TEMP_DEBIAN_DIR_CREATED=0
TEMP_CONTROL_CREATED=0
if [ ! -d "$ROOT_DIR/debian" ]; then
  mkdir -p "$ROOT_DIR/debian"
  TEMP_DEBIAN_DIR_CREATED=1
fi
if [ ! -f "$ROOT_DIR/debian/control" ]; then
  cat > "$ROOT_DIR/debian/control" <<EOF
Source: ${PKGNAME}
Section: utils
Priority: optional
Maintainer: ${MAINTAINER}
Standards-Version: 4.6.2

Package: ${PKGNAME}
Architecture: ${ARCH}
Description: Linux power management (CLI/TUI/GUI) for power profiles
EOF
  TEMP_CONTROL_CREATED=1
fi
cleanup_debian() {
  if [ "$TEMP_CONTROL_CREATED" = "1" ]; then
    rm -f "$ROOT_DIR/debian/control"
  fi
  if [ "$TEMP_DEBIAN_DIR_CREATED" = "1" ]; then
    rmdir "$ROOT_DIR/debian" 2>/dev/null || true
  fi
}
trap cleanup_debian EXIT
DEPS=""
for bin in "$PKGDIR/usr/bin/powersauce" "$PKGDIR/usr/bin/powersauce-tui" "$PKGDIR/usr/bin/powersauce-gui"; do
  SHLIBS="$(dpkg-shlibdeps --ignore-missing-info -O "$bin" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
  if [ -n "$SHLIBS" ]; then
    if [ -z "$DEPS" ]; then
      DEPS="$SHLIBS"
    else
      DEPS="$DEPS,$SHLIBS"
    fi
  fi
done

if [ -n "$DEPS" ]; then
  # Deduplicate by package name, keeping the highest version constraint if present.
  mapfile -t DEPS_LIST < <(echo "$DEPS" | tr ',' '\n' | sed '/^$/d')
  declare -A DEP_VERSION
  declare -A DEP_RAW
  for dep in "${DEPS_LIST[@]}"; do
    dep="$(echo "$dep" | xargs)"
    if [[ "$dep" == *" | "* ]]; then
      DEP_RAW["$dep"]="$dep"
      continue
    fi
    name="${dep%% *}"
    ver="$(echo "$dep" | sed -n 's/.*(>= \([^)]*\)).*/\1/p')"
    if [[ -z "${DEP_VERSION[$name]+x}" ]]; then
      DEP_VERSION["$name"]="$ver"
      DEP_RAW["$name"]="$dep"
    else
      cur_ver="${DEP_VERSION[$name]}"
      if [[ -z "$cur_ver" && -n "$ver" ]]; then
        DEP_VERSION["$name"]="$ver"
        DEP_RAW["$name"]="$dep"
      elif [[ -n "$ver" && -n "$cur_ver" ]]; then
        if dpkg --compare-versions "$ver" gt "$cur_ver"; then
          DEP_VERSION["$name"]="$ver"
          DEP_RAW["$name"]="$dep"
        fi
      fi
    fi
  done
  DEPS="$(printf "%s\n" "${DEP_RAW[@]}" | sort -u | paste -sd, -)"
else
  DEPS="libc6"
fi

cat > "$PKGDIR/DEBIAN/control" <<EOF
Package: ${PKGNAME}
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Maintainer: ${MAINTAINER}
Depends: ${DEPS}
Description: Linux power management (CLI/TUI/GUI) for power profiles
 PowerSauce provides a CLI, TUI, and GTK4 GUI to inspect CPU/battery status
 and request power profile changes via power-profiles-daemon.
EOF

cat > "$PKGDIR/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor || true
fi
EOF

cat > "$PKGDIR/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t /usr/share/icons/hicolor || true
fi
EOF

chmod 755 "$PKGDIR/DEBIAN/postinst" "$PKGDIR/DEBIAN/postrm"

echo "Building .deb..."
DEB_PATH="$DIST_DIR/${PKGNAME}_${VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$PKGDIR" "$DEB_PATH" >/dev/null

echo "Created: $DEB_PATH"
