"""Tests for third-party-notices.py. Run: python3 -m unittest discover -s scripts"""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('notices', HERE / 'third-party-notices.py')
notices = importlib.util.module_from_spec(spec)
spec.loader.exec_module(notices)

MIT = 'MIT License\n\nCopyright (c) 2020 Someone\n\n' + 'Permission is hereby granted, free of charge. ' * 12


class Workspace(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def write(self, path, text):
        path = self.root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')
        return path


class Reading(Workspace):
    def test_windows_line_endings_do_not_change_what_is_read(self):
        path = self.root / 'file'
        path.write_bytes(b"first\r\nRELEASE = 'x'\r\n")
        self.assertEqual(notices.read(path), "first\nRELEASE = 'x'\n")


class RustPackages(Workspace):
    def metadata(self, crates, edges, features=None):
        """crates: names; edges: (from, to, kind)."""
        packages = [{
            'id': name, 'name': name, 'version': '1.0.0', 'license': 'MIT', 'license_file': None,
            'repository': None, 'source': None if name == 'app' else 'registry',
            'manifest_path': str(self.root / name / 'Cargo.toml'),
        } for name in crates]
        nodes = [{
            'id': name, 'features': (features or {}).get(name, []),
            'deps': [{'pkg': to, 'dep_kinds': [{'kind': kind}]} for source, to, kind in edges if source == name],
        } for name in crates]
        return {'packages': packages, 'resolve': {'nodes': nodes}}

    def test_lists_shipped_packages_but_not_build_or_test_ones(self):
        for name in ('direct', 'indirect', 'builder', 'tester'):
            self.write(f'{name}/LICENSE', MIT)
        data = self.metadata(
            ['app', 'direct', 'indirect', 'builder', 'tester'],
            [('app', 'direct', None), ('direct', 'indirect', None),
             ('app', 'builder', 'build'), ('app', 'tester', 'dev')])
        found = notices.rust_components(data, 'app', {})
        self.assertEqual([c.name for c in found], ['direct', 'indirect'])

    def test_a_package_without_licence_text_is_an_error(self):
        data = self.metadata(['app', 'bare'], [('app', 'bare', None)])
        (self.root / 'bare').mkdir()
        with self.assertRaisesRegex(notices.MissingNotice, 'bare 1.0.0'):
            notices.rust_components(data, 'app', {})

    def test_a_recorded_text_fills_the_gap_only_for_the_same_licence(self):
        data = self.metadata(['app', 'bare'], [('app', 'bare', None)])
        (self.root / 'bare').mkdir()
        recorded = {'bare': notices.Recorded('MIT', [MIT])}
        self.assertEqual(notices.rust_components(data, 'app', recorded)[0].texts, [MIT])
        with self.assertRaisesRegex(notices.MissingNotice, 'bare 1.0.0.*Apache-2.0'):
            notices.rust_components(data, 'app', {'bare': notices.Recorded('Apache-2.0', [MIT])})

    def test_a_placeholder_file_is_not_a_licence_text(self):
        self.write('stub/LICENSE', '../LICENSE')
        data = self.metadata(['app', 'stub'], [('app', 'stub', None)])
        with self.assertRaisesRegex(notices.MissingNotice, 'stub'):
            notices.rust_components(data, 'app', {})

    def test_licences_of_embedded_code_are_included_and_test_data_is_not(self):
        self.write('mixed/LICENSE', MIT)
        self.write('mixed/protocols/COPYING', MIT + 'protocols')
        self.write('mixed/tests/fonts/LICENSE.txt', MIT + 'fonts')
        data = self.metadata(['app', 'mixed'], [('app', 'mixed', None)])
        texts = notices.rust_components(data, 'app', {})[0].texts
        self.assertEqual(len(texts), 2)
        self.assertFalse(any('fonts' in text for text in texts))

    def test_vendored_native_code_must_be_reviewed(self):
        self.write('native/LICENSE', MIT)
        self.write('native/vendor/lib/COPYING', MIT + 'vendored')
        data = self.metadata(['app', 'native'], [('app', 'native', None)])
        with self.assertRaisesRegex(notices.MissingNotice, 'native.*vendor'):
            notices.rust_components(data, 'app', {})

    def test_vendored_code_counts_only_when_its_feature_is_on(self):
        self.write('libheif-sys/LICENSE', MIT)
        self.write('libheif-sys/vendor/libheif/COPYING', MIT + 'vendored')
        edges = [('app', 'libheif-sys', None)]
        off = self.metadata(['app', 'libheif-sys'], edges)
        self.assertEqual(len(notices.rust_components(off, 'app', {})[0].texts), 1)
        on = self.metadata(['app', 'libheif-sys'], edges, {'libheif-sys': ['embedded-libheif']})
        self.assertEqual(len(notices.rust_components(on, 'app', {})[0].texts), 2)


class OtherSources(Workspace):
    def test_npm_follows_runtime_dependencies(self):
        self.write('package.json', json.dumps({'dependencies': {'a': '1'}, 'devDependencies': {'dev': '1'}}))
        self.write('node_modules/a/package.json', json.dumps(
            {'name': 'a', 'version': '1.2.3', 'license': 'MIT', 'dependencies': {'@s/b': '1'}}))
        self.write('node_modules/a/LICENSE', MIT)
        self.write('node_modules/@s/b/package.json', json.dumps({'name': '@s/b', 'version': '2.0.0', 'license': 'MIT'}))
        self.write('node_modules/@s/b/license', MIT)
        found = notices.npm_components(self.root)
        self.assertEqual([(c.name, c.version) for c in found], [('@s/b', '2.0.0'), ('a', '1.2.3')])

    def test_npm_package_without_licence_text_is_an_error(self):
        self.write('package.json', json.dumps({'dependencies': {'a': '1'}}))
        self.write('node_modules/a/package.json', json.dumps({'name': 'a', 'version': '1.2.3', 'license': 'MIT'}))
        with self.assertRaisesRegex(notices.MissingNotice, 'a 1.2.3'):
            notices.npm_components(self.root)

    def test_npm_skips_only_the_reviewed_compiler_packages(self):
        self.write('package.json', json.dumps({'dependencies': {'is-reference': '1'}}))
        self.write('node_modules/is-reference/package.json', json.dumps(
            {'name': 'is-reference', 'version': '3.0.3', 'license': 'MIT'}))
        self.assertEqual(notices.npm_components(self.root), [])

    def test_pdfium_needs_its_own_and_its_bundled_licences(self):
        self.write('LICENSE', MIT)
        with self.assertRaisesRegex(notices.MissingNotice, 'PDFium'):
            notices.pdfium_component(self.root)
        self.write('licenses/zlib.txt', MIT + 'zlib')
        self.assertEqual(len(notices.pdfium_component(self.root).texts), 2)

    def port(self, name, version, text=MIT):
        self.write(f'share/{name}/vcpkg.spdx.json', json.dumps(
            {'packages': [{'SPDXID': 'SPDXRef-port', 'versionInfo': version, 'licenseConcluded': 'X'}]}))
        if text:
            self.write(f'share/{name}/copyright', text)

    def test_native_libraries_include_libheif_source_information(self):
        self.port('libheif', '1.23.5#1')
        self.port('aom', '3.15.2')
        found = {c.name: c for c in notices.vcpkg_components(self.root)}
        self.assertEqual(sorted(found), ['aom', 'libheif'])
        self.assertEqual(found['libheif'].version, '1.23.5')
        self.assertIn('libheif-1.23.5-source.tar.gz', found['libheif'].note)
        self.assertIn('replace', found['libheif'].note)

    def test_every_bundled_native_library_needs_a_notice(self):
        self.port('libheif', '1.23.5')
        with self.assertRaisesRegex(notices.MissingNotice, 'aom'):
            notices.vcpkg_components(self.root)
        self.port('aom', '3.15.2')
        self.port('surprise', '1.0', text=None)
        with self.assertRaisesRegex(notices.MissingNotice, 'surprise'):
            notices.vcpkg_components(self.root)

    def test_rust_standard_library_keeps_copyrights_and_texts(self):
        page = ('<h1>Copyright notices</h1><h2>In-tree files</h2><p><b>License:</b> Unicode-3.0</p>'
                '<p><b>Copyright:</b> 1991-2024 Unicode, Inc</p>'
                '<h2>Out-of-tree dependencies</h2><h3>📦 libc-0.2.1</h3><p><b>License:</b> MIT</p><details><summary>'
                f'LICENSE</summary><pre>{MIT}A &#34;quote&#34;</pre></details>')
        self.write('COPYRIGHT-library.html', page)
        self.write('licenses/Unicode-3.0.txt', MIT + 'unicode')
        component = notices.rust_std_component(self.root, '1.99.1')
        self.assertIn('1991-2024 Unicode, Inc', component.note)
        self.assertIn('libc-0.2.1', component.note)
        self.assertTrue(any('A "quote"' in text for text in component.texts))
        self.assertTrue(any('unicode' in text for text in component.texts))


class Rendering(unittest.TestCase):
    def test_shared_texts_appear_once_and_name_every_user(self):
        a = notices.Component('a', '1.0', 'MIT', 'https://a.example', [MIT])
        b = notices.Component('b', '2.0', 'MIT', 'https://b.example', [MIT.replace('\n', '\r\n')])
        page = notices.render([b, a], 'test-target')
        self.assertEqual(page.count('Copyright (c) 2020 Someone'), 1)
        self.assertIn('a 1.0, b 2.0', page)
        self.assertLess(page.index('a 1.0 — MIT — https://a.example'), page.index('b 2.0 — MIT'))
        self.assertNotIn('\r', page)


class RecordedTexts(unittest.TestCase):
    def test_every_recorded_text_exists_and_says_where_it_came_from(self):
        entries = json.loads((HERE / 'notices/recorded.json').read_text(encoding='utf-8'))
        self.assertTrue(entries)
        for entry in entries:
            self.assertTrue(entry['source'].startswith('https://'), entry)
        for name, recorded in notices.recorded_texts().items():
            self.assertTrue(all(len(text) > 400 for text in recorded.texts), name)


if __name__ == '__main__':
    unittest.main()
