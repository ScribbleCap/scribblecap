#!/usr/bin/env python3
"""Write the third-party notices that ship in every installer. Python stdlib only.

Collects the licence texts of everything in a build for one target: Rust packages,
the Rust standard library, the UI's npm packages, PDFium, libheif, aom and the
bundled font. Fails if anything has no licence text. See docs/third-party-notices.md.
"""
import argparse
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import sys
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[1]
RECORDED = Path(__file__).resolve().parent / 'notices'
OUTPUT = 'THIRD-PARTY-NOTICES.txt'
REPOSITORY = 'https://github.com/ScribbleCap/scribblecap'

LICENCE_NAME = re.compile(r'(un)?licen[cs]e|copying|copyright|notice|patents', re.I)
NOT_TEXT = {'.rs', '.html', '.json', '.toml', '.py', '.spdx', '.js', '.ts'}
# Files that are in a package but not compiled into the app.
NOT_SHIPPED = {'tests', 'test', 'scripts', 'assets', 'data', 'examples', 'benches', 'cmake', 'node_modules'}
# Packages that carry a C library, and the feature that compiles it in. Without the
# feature they use the system's or our own copy, which is listed separately.
VENDORED = {'libheif-sys': 'embedded-libheif', 'libdbus-sys': 'vendored'}
# Used by Svelte's compiler only and published without a licence text. A source map of
# the built editor shows no code from them (docs/third-party-notices.md).
NOT_BUNDLED = {'is-reference', 'locate-character'}
# Shorter files only point at a licence kept somewhere else.
SHORTEST_LICENCE = 400


class MissingNotice(Exception):
    pass


class Component(NamedTuple):
    name: str
    version: str
    license: str
    source: str
    texts: list
    note: str = ''


class Recorded(NamedTuple):
    license: str
    texts: list


def unix_lines(data):
    """Decoded text with \\n line endings: Git and some packages use \\r\\n on Windows."""
    return data.decode('utf-8', errors='replace').lstrip('\ufeff').replace('\r\n', '\n')


def read(path):
    return unix_lines(path.read_bytes())


def licence_files(folder):
    """Licence files in a package, nearest first, skipping tests and samples."""
    found = []
    for path in folder.rglob('*'):
        parts = path.relative_to(folder).parts
        if NOT_SHIPPED & {part.lower() for part in parts[:-1]} or path.suffix.lower() in NOT_TEXT:
            continue
        in_licence_folder = any(re.fullmatch(r'licen[cs]es', part, re.I) for part in parts[:-1])
        if (LICENCE_NAME.match(path.name) or in_licence_folder) and path.is_file():
            found.append(path)
    return sorted(found, key=lambda path: (len(path.parts), str(path)))


def require_text(label, texts):
    if not any(len(text.strip()) >= SHORTEST_LICENCE for text in texts):
        raise MissingNotice(f'{label}: no licence text found')
    return texts


def recorded_texts():
    """Texts for packages published without one, copied from their own projects."""
    return {
        crate: Recorded(entry['license'], [read(RECORDED / name) for name in entry['files']])
        for entry in json.loads(read(RECORDED / 'recorded.json')) for crate in entry['crates']
    }


def rust_components(metadata, root, recorded):
    packages = {package['id']: package for package in metadata['packages']}
    nodes = {node['id']: node for node in metadata['resolve']['nodes']}
    pending = [key for key, package in packages.items() if package['name'] == root]
    if not pending:
        raise MissingNotice(f'{root}: not in the Rust workspace')
    shipped = set()
    while pending:
        key = pending.pop()
        if key not in shipped:
            shipped.add(key)
            pending += [dep['pkg'] for dep in nodes[key]['deps']
                        if any(kind['kind'] is None for kind in dep['dep_kinds'])]
    result = []
    for key in shipped:
        package = packages[key]
        if package['source'] is None:
            continue  # ScribbleCap's own crates
        name, version, licence = package['name'], package['version'], package['license'] or 'see text'
        folder = Path(package['manifest_path']).parent
        files = licence_files(folder)
        if package['license_file'] and folder / package['license_file'] not in files:
            files.append(folder / package['license_file'])
        vendored = [path for path in files if 'vendor' in path.relative_to(folder).parts]
        if vendored:
            if name not in VENDORED:
                raise MissingNotice(f'{name} {version}: contains a vendor folder; add it to VENDORED after review')
            if VENDORED[name] not in nodes[key]['features']:
                files = [path for path in files if path not in vendored]
        texts = [read(path) for path in files]
        if name in recorded:
            if recorded[name].license != licence:
                raise MissingNotice(
                    f'{name} {version}: licence is now {licence}, the recorded text is for {recorded[name].license}')
            texts += recorded[name].texts
        require_text(f'{name} {version}', texts)
        source = package['repository'] or f'https://crates.io/crates/{name}/{version}'
        result.append(Component(name, version, licence, source, texts))
    return sorted(result)


def npm_components(ui):
    """Packages the UI needs at run time. pnpm keeps a package's dependencies beside it."""
    found, pending = {}, [(ui, name) for name in json.loads(read(ui / 'package.json')).get('dependencies', {})]
    while pending:
        origin, name = pending.pop()
        if name in NOT_BUNDLED:
            continue
        folder = next((parent / 'node_modules' / name for parent in (origin, *origin.parents)
                       if (parent / 'node_modules' / name / 'package.json').is_file()), None)
        if folder is None:
            raise MissingNotice(f'{name}: npm package is not installed')
        folder = folder.resolve()
        if folder in found:
            continue
        package = json.loads(read(folder / 'package.json'))
        texts = require_text(f"{name} {package['version']}", [read(path) for path in licence_files(folder)])
        found[folder] = Component(name, package['version'], package.get('license', 'see text'),
                                  f"https://www.npmjs.com/package/{name}/v/{package['version']}", texts)
        pending += [(folder, dependency) for dependency in package.get('dependencies', {})]
    return sorted(found.values())


def pdfium_component(folder):
    own, bundled = folder / 'LICENSE', sorted((folder / 'licenses').glob('*'))
    if not own.is_file() or not bundled:
        raise MissingNotice('PDFium: licences are missing; run scripts/setup-pdfium.py')
    release = re.search(r"^RELEASE = '(.+)'$", read(ROOT / 'scripts/setup-pdfium.py'), re.M).group(1)
    return Component('PDFium', release, 'BSD-3-Clause and others', 'https://github.com/bblanchon/pdfium-binaries',
                     [read(path) for path in (own, *bundled)])


def vcpkg_components(installed):
    """Every library built by bundle-libheif.sh, from vcpkg's own records."""
    result = []
    for record in sorted((installed / 'share').glob('*/vcpkg.spdx.json')):
        name = record.parent.name
        port = next(p for p in json.loads(read(record))['packages'] if p['SPDXID'] == 'SPDXRef-port')
        version = port['versionInfo'].split('#')[0]
        copyright_file = record.parent / 'copyright'
        if name.startswith('vcpkg-'):
            continue  # build helpers
        texts = require_text(f'{name} {version}', [read(copyright_file)] if copyright_file.is_file() else [])
        note = ''
        if name == 'libheif':
            note = (
                'ScribbleCap uses libheif under the GNU LGPL, version 3. It is a separate shared library, so you\n'
                f'can replace it with your own build: {REPOSITORY}/blob/main/docs/third-party-notices.md\n'
                f'The source, our changes and the build scripts are in libheif-{version}-source.tar.gz, beside the\n'
                f'installers at {REPOSITORY}/releases. You may modify libheif and reverse engineer\n'
                'ScribbleCap to debug those changes.')
        result.append(Component(name, version, port.get('licenseConcluded', 'see text'),
                                port.get('homepage', 'https://github.com/strukturag/libheif' if name == 'libheif'
                                         else 'https://aomedia.googlesource.com/aom' if name == 'aom'
                                         else 'https://vcpkg.io/en/package/' + name), texts, note))
    missing = {'libheif', 'aom'} - {component.name for component in result}
    if missing:
        raise MissingNotice(f"{', '.join(sorted(missing))}: not in {installed}")
    return result


class RustCopyrightPage(HTMLParser):
    """Splits COPYRIGHT-library.html into its prose and the licence texts in <pre>."""

    def __init__(self):
        super().__init__()
        self.prose, self.texts, self.skip, self.pre = [], [], False, False

    def handle_starttag(self, tag, attrs):
        if tag == 'pre':
            self.pre = True
            self.texts.append('')
        elif tag == 'title':
            self.skip = True
        elif tag in ('p', 'h1', 'h2', 'h3', 'li'):
            self.prose.append('\n')

    def handle_endtag(self, tag):
        if tag == 'pre':
            self.pre = False
        elif tag == 'title':
            self.skip = False

    def handle_data(self, data):
        if self.pre:
            self.texts[-1] += data
        elif not self.skip:
            self.prose.append(data)


def rust_std_component(folder, version):
    page, licences = folder / 'COPYRIGHT-library.html', folder / 'licenses'
    if not page.is_file() or not licences.is_dir():
        raise MissingNotice(f'Rust standard library: no copyright page in {folder}')
    parser = RustCopyrightPage()
    parser.feed(read(page))
    prose = '\n'.join(line for line in (re.sub(r'\s+', ' ', line).strip()
                                        for line in ''.join(parser.prose).splitlines()) if line)
    # The page names the licences of Rust's own files by identifier only.
    texts = [read(path) for path in sorted(licences.glob('*.txt')) if path.stem in prose]
    return Component('Rust standard library', version, 'Apache-2.0 OR MIT and others', 'https://www.rust-lang.org',
                     require_text('Rust standard library', texts + parser.texts), prose)


def font_component():
    path = ROOT / 'crates/core/assets/fonts/OFL.txt'
    return Component('Noto Sans Regular', '', 'OFL-1.1', 'https://notofonts.github.io',
                     require_text('Noto Sans', [read(path)] if path.is_file() else []))


def render(components, target):
    components = sorted(components, key=lambda c: (c.name.lower(), c.version))
    label = lambda c: f'{c.name} {c.version}'.strip()
    rule = '=' * 80
    lines = ['ScribbleCap third-party notices', '',
             'ScribbleCap itself is licensed under MIT OR Apache-2.0. It includes the software below.',
             f'Build: {target}', '', rule, 'INCLUDED SOFTWARE', rule, '']
    lines += [f'{label(c)} — {c.license} — {c.source}' for c in components]
    for component in components:
        if component.note:
            lines += ['', rule, f'ABOUT {label(component)}', rule, '', component.note]
    users, texts = {}, {}
    for component in components:
        for text in component.texts:
            text = '\n'.join(line.rstrip() for line in text.replace('\f', '\n').splitlines()).strip('\n')
            key = ' '.join(text.split())
            if key:
                texts.setdefault(key, text)
                names = users.setdefault(key, [])
                if label(component) not in names:
                    names.append(label(component))
    for key, text in texts.items():
        lines += ['', rule, f"LICENCE TEXT FOR: {', '.join(users[key])}", rule, '', text]
    return '\n'.join(lines) + '\n'


def run(*command):
    return unix_lines(subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)


def cargo_metadata(target):
    return json.loads(run('cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', target))


def collect(target, native):
    recorded = recorded_texts()
    # The editor contains the core library as WebAssembly, built for its own target.
    rust = set()
    for platform, root in ((target, 'scribblecap-app'), ('wasm32-unknown-unknown', 'scribblecap-core-wasm')):
        for component in rust_components(cargo_metadata(platform), root, recorded):
            rust.add(component._replace(texts=tuple(component.texts)))
    release = re.search(r'^release: (.+)$', run('rustc', '-vV'), re.M).group(1)
    docs = Path(run('rustc', '--print', 'sysroot').strip()) / 'share/doc/rust'
    components = [*rust, rust_std_component(docs, release), *npm_components(ROOT / 'ui'),
                  pdfium_component(ROOT / 'app/pdfium'), font_component()]
    return components + (vcpkg_components(native) if native else [])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--target', help='Rust target of the build (default: this computer)')
    libheif = parser.add_mutually_exclusive_group(required=True)
    libheif.add_argument('--native', type=Path, help='vcpkg installed folder from bundle-libheif.sh')
    libheif.add_argument('--without-libheif', action='store_true',
                         help='for development and CI, which use the system libheif; never for an installer')
    parser.add_argument('--output', type=Path, default=ROOT / 'app/notices' / OUTPUT)
    args = parser.parse_args()
    target = args.target or re.search(r'^host: (.+)$', run('rustc', '-vV'), re.M).group(1)
    try:
        components = collect(target, args.native)
    except MissingNotice as error:
        sys.exit(f'Third-party notice missing. {error}')
    page = render(components, target if args.native else f'{target} (development, without libheif)')
    args.output.write_text(page, encoding='utf-8', newline='\n')
    print(f'Wrote notices for {len(components)} components to {args.output}')


if __name__ == '__main__':
    main()
