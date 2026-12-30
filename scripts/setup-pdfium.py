#!/usr/bin/env python3
"""Install the pinned PDFium runtime and its licence notices. Python stdlib only."""
import argparse
import hashlib
import io
from pathlib import Path
import platform
import tarfile
import urllib.request

RELEASE = 'chromium/8206'
CHECKSUMS = {
    'mac-arm64': 'ff8b91a67548f723170700a4b6ca68d4facf40c12996b503f33b7a8b440fbc45',
    'mac-x64': 'db2e919b147fb3135ee7a8c4ee6266facf0639c29c15f4b057b13d57a0101122',
    'linux-x64': 'd9a0530e58ba813240eb699ad47c1c699e4dd6f967941b4a76ca1e9e61f38d89',
    'win-x64': '6b24b1d1247e2471ef90042546ec8500bffc3d6948b03c367bc148e87dd45489',
}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    native = {'Darwin':'mac','Linux':'linux','Windows':'win'}.get(platform.system(), 'unsupported')
    arch = 'arm64' if platform.machine().lower() in ('arm64','aarch64') else 'x64'
    parser.add_argument('--target', choices=CHECKSUMS, default=f'{native}-{arch}')
    parser.add_argument('--output', type=Path, default=Path(__file__).resolve().parents[1] / 'app/pdfium')
    args = parser.parse_args()
    expected = CHECKSUMS.get(args.target)
    if not expected:
        parser.error('Unsupported architecture; build PDFium from source and set SCRIBBLECAP_PDFIUM_PATH.')
    url = f'https://github.com/bblanchon/pdfium-binaries/releases/download/{RELEASE}/pdfium-{args.target}.tgz'
    with urllib.request.urlopen(url, timeout=60) as response:
        archive = response.read(64 * 1024 * 1024 + 1)
    if len(archive) > 64 * 1024 * 1024 or hashlib.sha256(archive).hexdigest() != expected:
        raise SystemExit('PDFium archive checksum/size verification failed; nothing installed.')
    with tarfile.open(fileobj=io.BytesIO(archive), mode='r:gz') as tar:
        for item in tar.getmembers():
            path = Path(item.name)
            if path.is_absolute() or '..' in path.parts or not item.isfile():
                continue
            if path.parts[0] not in ('lib','bin','licenses') and path.name != 'LICENSE':
                continue
            if item.size > 128 * 1024 * 1024:
                raise SystemExit('Unexpectedly large PDFium archive entry.')
            destination = args.output / path
            destination.parent.mkdir(parents=True, exist_ok=True)
            with tar.extractfile(item) as source:
                destination.write_bytes(source.read())
    print(f'Installed PDFium {RELEASE} ({args.target}) to {args.output}')

if __name__ == '__main__':
    main()
