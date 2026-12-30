#!/usr/bin/env bash
# Install libheif (>= 1.17) with the codecs ScribbleCap uses: libde265 to read
# HEIC and aom to read and write AVIF. No HEVC encoder is installed where we
# choose the codec set (see docs/raster-formats.md).
#
# Linux: Ubuntu packages, found through pkg-config. macOS: Homebrew, found
# through pkg-config (Homebrew's libheif also brings x265; ScribbleCap never
# encodes HEIC). Windows: vcpkg static libraries with the dynamic CRT, found by
# the `vcpkg` crate through VCPKG_ROOT and VCPKGRS_TRIPLET.
set -euo pipefail

case "${RUNNER_OS:-$(uname -s)}" in
  Linux)
    sudo apt-get install --yes --no-install-recommends \
      libheif-dev libheif-plugin-libde265 libheif-plugin-aomdec libheif-plugin-aomenc
    ;;
  macOS | Darwin)
    brew install libheif pkg-config
    ;;
  Windows)
    root="${VCPKG_INSTALLATION_ROOT:?vcpkg is preinstalled on hosted Windows runners}"
    triplet=x64-windows-static-md
    "$root/vcpkg" install "libheif[core,libde265,aom]:$triplet"
    {
      echo "VCPKG_ROOT=$root"
      echo "VCPKGRS_TRIPLET=$triplet"
    } >> "$GITHUB_ENV"
    ;;
  *)
    echo "Unsupported runner OS: ${RUNNER_OS:-unknown}" >&2
    exit 1
    ;;
esac
