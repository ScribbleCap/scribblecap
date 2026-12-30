#!/usr/bin/env bash
# Opens every installer built for a target and checks that it contains the exact
# notices generated for this build. On Linux, also checks that the AppImage has the
# copyright file of every system library it carries.
#
# Usage: check-installer-notices.sh <rust target triple>
set -euo pipefail

target="${1:?usage: check-installer-notices.sh <rust target triple>}"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
notices="$repo/app/notices/THIRD-PARTY-NOTICES.txt"
bundle="$repo/target/$target/release/bundle"
work="$(mktemp -d "${TMPDIR:-/tmp}/notices.XXXXXX")"

fail() { echo "$1" >&2; exit 1; }

[ -s "$notices" ] || fail "Notices were not generated"
grep -q '^libheif ' "$notices" || fail "These notices are for development: they leave out libheif"

# check <installer> <folder with its contents>
check() {
  local found
  found="$(find "$2" -name THIRD-PARTY-NOTICES.txt -print -quit)"
  [ -n "$found" ] || fail "$1 has no third-party notices"
  cmp "$found" "$notices" || fail "$1 has different third-party notices"
  echo "$(basename "$1"): notices present"
}

one() {
  local files=("$@")
  [ "${#files[@]}" = 1 ] && [ -f "${files[0]}" ] || fail "Expected one installer, found: ${files[*]}"
  echo "${files[0]}"
}

case "$target" in
  *-apple-darwin)
    dmg="$(one "$bundle"/dmg/*.dmg)"
    hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/dmg" "$dmg"
    trap 'hdiutil detach -quiet "$work/dmg"' EXIT
    check "$dmg" "$work/dmg/ScribbleCap.app"
    ;;
  *-windows-msvc)
    msi="$(one "$bundle"/msi/*.msi)"
    mkdir "$work/msi"
    # An administrative install only unpacks the files.
    MSYS2_ARG_CONV_EXCL='*' msiexec /a "$(cygpath -w "$msi")" /qn "TARGETDIR=$(cygpath -w "$work/msi")"
    check "$msi" "$work/msi"
    ;;
  *-linux-gnu)
    deb="$(one "$bundle"/deb/*.deb)"
    dpkg-deb --extract "$deb" "$work/deb"
    check "$deb" "$work/deb"
    appimage="$(one "$bundle"/appimage/*.AppImage)"
    chmod +x "$appimage"
    (cd "$work" && "$appimage" --appimage-extract > /dev/null)
    check "$appimage" "$work/squashfs-root"
    missing=0
    while read -r library; do
      name="$(basename "$library")"
      # Our own libheif and aom, and PDFium (skipped below), are in the notices.
      [ -e "$work/deb/usr/lib/scribblecap/$name" ] && continue
      package="$(dpkg-query --search "*/$name" 2> /dev/null | head -n 1 | cut -d: -f1 || true)"
      if [ -z "$package" ] || [ ! -s "$work/squashfs-root/usr/share/doc/$package/copyright" ]; then
        echo "No copyright file for $name (package: ${package:-unknown})" >&2
        missing=1
      fi
    done < <(find "$work/squashfs-root/usr/lib" -type f -name '*.so*' -not -path '*/pdfium/*')
    [ "$missing" = 0 ] || fail "The AppImage carries system libraries without their copyright files"
    ;;
  *) fail "No installer check for $target" ;;
esac
