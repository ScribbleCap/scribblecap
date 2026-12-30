#!/usr/bin/env python3
"""Derive an AVIF-only release port from the checksum-pinned vcpkg checkout."""
import argparse
import json
from pathlib import Path
import shutil


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    manifest = json.loads((args.source / 'vcpkg.json').read_text())
    dependencies = manifest['dependencies']
    name = lambda dependency: dependency if isinstance(dependency, str) else dependency['name']
    if sum(name(dependency) == 'libde265' for dependency in dependencies) != 1:
        parser.error('Pinned libheif port changed: review its HEVC dependencies before updating.')
    portfile = (args.source / 'portfile.cmake').read_text()
    marker = '        -DWITH_DAV1D=OFF\n'
    if portfile.count(marker) != 1:
        parser.error('Pinned libheif port changed: review its decoder options before updating.')
    manifest['dependencies'] = [dependency for dependency in dependencies if name(dependency) != 'libde265']
    manifest['default-features'] = []
    portfile = portfile.replace(marker, marker + '        -DWITH_LIBDE265=OFF\n        -DWITH_LIBDE265_PLUGIN=OFF\n')
    shutil.copytree(args.source, args.output)
    (args.output / 'vcpkg.json').write_text(json.dumps(manifest, indent=2) + '\n')
    (args.output / 'portfile.cmake').write_text(portfile)


if __name__ == '__main__':
    main()
