#!/usr/bin/env python3
"""Pack the source of the libheif in our installers, as the LGPL requires.

Holds the upstream source, the build recipe with its patches, and our build scripts.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import tarfile
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
README = '''Source of the libheif {version} shared library in ScribbleCap's installers.

libheif-{version}.tar.gz  the upstream source, unchanged
port/                   the vcpkg recipe and patches applied to it, as we built it
build/                  the scripts and settings ScribbleCap's release used

To build and install your own version, see
https://github.com/ScribbleCap/scribblecap/blob/main/docs/third-party-notices.md
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('port', type=Path, help='the libheif port used for the build')
    parser.add_argument('output', type=Path)
    parser.add_argument('--upstream', type=Path, help='use this archive instead of downloading it')
    args = parser.parse_args()
    version = json.loads((args.port / 'vcpkg.json').read_text(encoding='utf-8'))['version']
    expected = re.search(r'SHA512 ([0-9a-f]{128})\b', (args.port / 'portfile.cmake').read_text(encoding='utf-8'))
    if not expected:
        sys.exit('The libheif port has no SHA512 checksum; review it.')
    if args.upstream:
        source = args.upstream.read_bytes()
    else:
        # The address vcpkg downloads from, so the checksum matches.
        url = f'https://github.com/strukturag/libheif/archive/v{version}.tar.gz'
        with urllib.request.urlopen(url, timeout=120) as response:
            source = response.read()
    if hashlib.sha512(source).hexdigest() != expected.group(1):
        sys.exit('The libheif source does not match the checksum of the one we built.')

    args.output.mkdir(parents=True, exist_ok=True)
    name = f'libheif-{version}-source'
    with tempfile.TemporaryDirectory() as folder, tarfile.open(args.output / f'{name}.tar.gz', 'w:gz') as archive:
        upstream, readme = Path(folder) / 'upstream', Path(folder) / 'readme'
        upstream.write_bytes(source)
        readme.write_text(README.format(version=version), encoding='utf-8')
        archive.add(readme, f'{name}/README.txt')
        archive.add(upstream, f'{name}/libheif-{version}.tar.gz')
        archive.add(args.port, f'{name}/port')
        for item in ('scripts/bundle-libheif.sh', 'scripts/make-libheif-overlay.py', 'vcpkg-triplets'):
            archive.add(ROOT / '.github' / item, f'{name}/build/{Path(item).name}')
    print(f'Wrote {args.output / name}.tar.gz')


if __name__ == '__main__':
    main()
