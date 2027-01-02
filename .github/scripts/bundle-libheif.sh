#!/usr/bin/env bash
# Release builds only: build libheif with only the aom codec (AVIF read and
# write) as shared libraries, stage them for the installer, and point the Rust
# build at them. No HEVC code ships: HEIC is decoded by the operating system
# (HEVC patents; docs/raster-formats.md).
#
# Shared libraries keep the LGPL-3.0 libheif replaceable by users
# (docs/raster-formats.md). CI builds and tests use install-libheif.sh instead.
#
# Usage: bundle-libheif.sh <rust target triple>
# Writes to $GITHUB_ENV:
#   SCRIBBLECAP_LIBHEIF_CONFIG  Tauri config overlay that ships the libraries
#   SCRIBBLECAP_NATIVE          vcpkg folder with the libraries' licences
#   SCRIBBLECAP_LIBHEIF_PORT    the libheif build recipe, for its source archive
#   PKG_CONFIG_PATH / VCPKG_*   so libheif-sys links these libraries
#   CARGO_TARGET_<T>_RUSTFLAGS  run-time search path for the bundled libraries
#                               (target-only: the UI's WebAssembly build must not get it)
set -euo pipefail

target="${1:?usage: bundle-libheif.sh <rust target triple>}"

# vcpkg release 2026.10.16. The commit is checked so a moved tag cannot change
# what we build.
vcpkg_tag=2026.10.16
# This is the peeled commit, not the annotated tag object.
vcpkg_commit=9eec002df1cd109f8f104cd966a763daf9751489

case "$target" in
  x86_64-unknown-linux-gnu) triplet=scribblecap-x64-linux ;;
  aarch64-apple-darwin) triplet=scribblecap-arm64-osx ;;
  x86_64-apple-darwin) triplet=scribblecap-x64-osx ;;
  x86_64-pc-windows-msvc) triplet=scribblecap-x64-windows ;;
  *)
    echo "No libheif bundling for target $target" >&2
    exit 1
    ;;
esac

rustflags_var="CARGO_TARGET_$(echo "$target" | tr 'a-z-' 'A-Z_')_RUSTFLAGS"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
work="${RUNNER_TEMP:?run in GitHub Actions}/libheif-release"
vcpkg="$work/vcpkg"
stage="$work/stage"
config="$work/tauri.libheif.json"
env_file="${GITHUB_ENV:?run in GitHub Actions}"
rm -rf "$stage"
mkdir -p "$work" "$stage"

if [ ! -d "$vcpkg/.git" ]; then
  git clone --quiet --filter=blob:none https://github.com/microsoft/vcpkg "$vcpkg"
fi
git -C "$vcpkg" fetch --quiet --tags origin
actual="$(git -C "$vcpkg" rev-parse "refs/tags/$vcpkg_tag^{commit}")"
if [ "$actual" != "$vcpkg_commit" ]; then
  echo "vcpkg tag $vcpkg_tag is $actual, expected $vcpkg_commit" >&2
  exit 1
fi
git -C "$vcpkg" -c advice.detachedHead=false checkout --quiet "$vcpkg_commit"

if [ "$RUNNER_OS" = Windows ]; then
  cmd //c "$(cygpath -w "$vcpkg/bootstrap-vcpkg.bat")" -disableMetrics
  vcpkg_exe="$vcpkg/vcpkg.exe"
else
  "$vcpkg/bootstrap-vcpkg.sh" -disableMetrics
  vcpkg_exe="$vcpkg/vcpkg"
fi

# The pinned upstream core port always depends on libde265. Derive a release-only
# overlay that removes it and explicitly disables the decoder; development/CI
# still use the normal port. Keep the upstream source and patch files unchanged.
overlays="$work/ports"
rm -rf "$overlays"
mkdir -p "$overlays"
python3 "$repo/.github/scripts/make-libheif-overlay.py" "$vcpkg/ports/libheif" "$overlays/libheif"

# Classic mode, run outside the repository so no manifest is picked up. Refuse a
# HEVC install plan before spending time compiling it, as well as checking outputs.
(
  cd "$work"
  install_args=(install --disable-metrics
    --overlay-triplets="$repo/.github/vcpkg-triplets"
    --overlay-ports="$overlays"
    --triplet="$triplet" "libheif[core,aom]")
  "$vcpkg_exe" "${install_args[@]}" --dry-run > "$work/install-plan.txt"
  cat "$work/install-plan.txt"
  if grep -Eiq '(^|[[:space:]])(libde265|x265|kvazaar)(\[|:)' "$work/install-plan.txt"; then
    echo "HEVC codec found in the release dependency plan" >&2
    exit 1
  fi
  "$vcpkg_exe" "${install_args[@]}"
)
installed="$vcpkg/installed/$triplet"

# Fails the release if any HEVC codec slipped in through a port's defaults.
if find "$installed" \( -iname '*x265*' -o -iname '*de265*' -o -iname '*kvazaar*' \) | grep -q .; then
  echo "HEVC codec found in $installed; releases must not ship one" >&2
  exit 1
fi

case "$RUNNER_OS" in
  Linux)
    # Copy each shared library under its SONAME; it finds the others beside it.
    find "$installed/lib" -maxdepth 1 -type f -name '*.so*' | while read -r lib; do
      soname="$(patchelf --print-soname "$lib")"
      cp "$lib" "$stage/$soname"
      patchelf --set-rpath '$ORIGIN' "$stage/$soname"
    done
    {
      echo "PKG_CONFIG_PATH=$installed/lib/pkgconfig"
      # linuxdeploy (AppImage) resolves the libraries from here as well.
      echo "LD_LIBRARY_PATH=$stage"
      # shellcheck disable=SC2016 # $ORIGIN is for the dynamic linker
      echo "$rustflags_var="'-C link-arg=-Wl,-rpath,$ORIGIN/../lib/scribblecap'
    } >> "$env_file"
python3 - "$stage" "$config" <<'PY'
import json, os, sys
stage, config = sys.argv[1:]
files = {f"/usr/lib/scribblecap/{name}": os.path.join(stage, name)
         for name in sorted(os.listdir(stage))}
# linuxdeploy bundles these Ubuntu 22.04 system libraries in the AppImage.
# Its automatic copy omits their copyright files. Keep this list aligned with
# check-installer-notices.sh, which fails if a newly bundled library is missed.
copyright_packages = """
  dconf-gsettings-backend glib-networking libbz2-1.0 libcap2
  libdbus-1-3 libgdk-pixbuf-2.0-dev libglib2.0-dev libkeyutils1
  liblzma5 libpango1.0-dev libpcre3 librsvg2-common librsvg2-dev
  libselinux1
""".split()
copyrights = {}
for package in copyright_packages:
    path = f"/usr/share/doc/{package}/copyright"
    if not os.path.isfile(path):
        raise SystemExit(f"Missing copyright file for AppImage library: {path}")
    copyrights[path] = path
json.dump({"bundle": {"linux": {"deb": {"files": files},
                                "appimage": {"files": copyrights}}}},
          open(config, "w"), indent=2)
PY
    ;;
  macOS)
    # Every library is found through the app's rpath (Contents/Frameworks).
    # Install names are fixed in place before Rust links against them.
    for lib in "$installed"/lib/*.dylib; do
      [ -L "$lib" ] && continue
      name="$(basename "$(otool -D "$lib" | sed -n 2p)")"
      install_name_tool -id "@rpath/$name" "$lib"
      otool -L "$lib" | tail -n +2 | awk '{print $1}' | while read -r dep; do
        case "$dep" in
          "$installed"/* | @rpath/*)
            install_name_tool -change "$dep" "@rpath/$(basename "$dep")" "$lib" ;;
        esac
      done
      codesign --force --sign - "$lib"
      cp "$lib" "$stage/$name"
    done
    {
      echo "PKG_CONFIG_PATH=$installed/lib/pkgconfig"
      echo "$rustflags_var=-C link-arg=-Wl,-rpath,@executable_path/../Frameworks"
    } >> "$env_file"
    python3 - "$stage" "$config" <<'PY'
import json, os, sys
stage, config = sys.argv[1:]
frameworks = [os.path.join(stage, name) for name in sorted(os.listdir(stage))]
json.dump({"bundle": {"macOS": {"frameworks": frameworks}}}, open(config, "w"), indent=2)
PY
    ;;
  Windows)
    # DLLs go beside ScribbleCap.exe (the resource directory on Windows).
    cp "$installed"/bin/*.dll "$stage/"
    {
      echo "VCPKG_ROOT=$(cygpath -m "$vcpkg")"
      echo "VCPKGRS_TRIPLET=$triplet"
      echo "VCPKGRS_DYNAMIC=1"
    } >> "$env_file"
    python3 - "$(cygpath -m "$stage")" "$config" <<'PY'
import json, os, sys
stage, config = sys.argv[1:]
resources = {f"{stage}/{name}": name for name in sorted(os.listdir(stage))}
json.dump({"bundle": {"resources": resources}}, open(config, "w"), indent=2)
PY
    ;;
esac

echo "Bundling: $(ls "$stage" | tr '\n' ' ')"
port="$overlays/libheif"
if [ "$RUNNER_OS" = Windows ]; then
  config="$(cygpath -m "$config")"
  installed="$(cygpath -m "$installed")"
  port="$(cygpath -m "$port")"
fi
{
  echo "SCRIBBLECAP_LIBHEIF_CONFIG=$config"
  echo "SCRIBBLECAP_NATIVE=$installed"
  echo "SCRIBBLECAP_LIBHEIF_PORT=$port"
} >> "$env_file"
