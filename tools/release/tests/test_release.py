import importlib.util
import io
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

SPEC = importlib.util.spec_from_file_location('release', Path(__file__).parents[1] / 'release.py')
release = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'incoming'
        self.source.mkdir()
        self.ver = '2.1.0'
        self.revision = 'a' * 40
        revision = patch.object(release, 'commit', return_value=self.revision)
        revision.start()
        self.addCleanup(revision.stop)

    def archive(self, name, entries):
        """A ZIP or gzipped tarball holding these files, each its own name as content."""
        path = self.source / name
        if name.endswith('.zip'):
            with zipfile.ZipFile(path, 'w') as archive:
                for entry in entries:
                    archive.writestr(entry, 'fixture:' + entry)
        else:
            with tarfile.open(path, 'w:gz') as archive:
                for entry in entries:
                    data = ('fixture:' + entry).encode()
                    info = tarfile.TarInfo(entry)
                    info.size = len(data)
                    archive.addfile(info, io.BytesIO(data))

    def manifest(self, target):
        payloads, manifest, _ = release.names(self.ver, target)
        (self.source / manifest).write_text(''.join(
            f'{release.digest(self.source / name)}  {name}\n' for name in payloads), encoding='ascii')

    def fixtures(self):
        for target in release.TARGETS:
            payloads, _, _ = release.names(self.ver, target)
            archives = release.program_entries(self.ver, target)
            for name in payloads:
                if name in archives:
                    self.archive(name, archives[name] + ['README.txt'])
                else:
                    (self.source / name).write_bytes(('fixture:' + name).encode())
            self.manifest(target)
            release.record(self.source, self.ver, target, self.revision)

    def test_assembly_requires_all_six_matching_targets_and_preserves_x64_legacy_update(self):
        self.fixtures()
        output = self.root / 'publish'
        names = release.assemble(self.source, output, self.ver, self.revision)
        self.assertEqual(len(release.TARGETS), 6)
        self.assertEqual(len(names), 34)  # 20 packages, 6 manifests, 6 records, alias, global sums
        self.assertEqual((output / 'TA-Reborn-2.1.0-setup.exe').read_bytes(),
                         (output / 'TA-Reborn-2.1.0-windows-x64-setup.exe').read_bytes())
        self.assertNotEqual((output / 'TA-Reborn-2.1.0-setup.exe').read_bytes(),
                            (output / 'TA-Reborn-2.1.0-windows-arm64-setup.exe').read_bytes())
        for line in (output / 'TA-Reborn-2.1.0-SHA256SUMS.txt').read_text().splitlines():
            sha, name = line.split('  ', 1)
            self.assertEqual(sha, release.digest(output / name))

    def test_missing_or_changed_payload_prevents_any_publication_output(self):
        self.fixtures()
        payload = self.source / 'TA-Reborn-2.1.0-linux-arm64-ubuntu.deb'
        payload.write_bytes(b'changed after the build')
        with self.assertRaisesRegex(ValueError, 'Checksum mismatch'):
            release.assemble(self.source, self.root / 'publish', self.ver, self.revision)
        self.assertFalse((self.root / 'publish').exists())
        payload.unlink()
        with self.assertRaisesRegex(ValueError, 'Missing'):
            release.assemble(self.source, self.root / 'publish', self.ver, self.revision)

    def test_stale_revision_and_unexpected_assets_are_rejected(self):
        self.fixtures()
        with self.assertRaisesRegex(ValueError, 'revision'):
            release.assemble(self.source, self.root / 'publish', self.ver, 'b' * 40)
        (self.source / 'TA-Reborn-old-setup.exe').write_bytes(b'stale')
        with self.assertRaisesRegex(ValueError, 'unexpected'):
            release.assemble(self.source, self.root / 'publish', self.ver, self.revision)

    def test_every_package_holds_the_modders_tools_and_their_symbols(self):
        self.assertIn('ta-tools', release.PROGRAMS)
        entries = release.program_entries(self.ver, 'aarch64-pc-windows-msvc')
        self.assertIn('TA Reborn/ta-tools.exe', entries['TA-Reborn-2.1.0-windows-arm64.zip'])
        self.assertIn('ta_tools.pdb', entries['TA-Reborn-2.1.0-windows-arm64-symbols.zip'])
        entries = release.program_entries(self.ver, 'x86_64-apple-darwin')
        self.assertIn('TA Reborn.app/Contents/MacOS/ta-tools', entries['TA-Reborn-2.1.0-macos-x64.zip'])
        entries = release.program_entries(self.ver, 'aarch64-unknown-linux-gnu')
        self.assertIn('TA-Reborn-2.1.0-linux-arm64/ta-tools', entries['TA-Reborn-2.1.0-linux-arm64.tar.gz'])
        self.assertIn('TA-Reborn-2.1.0-linux-arm64-symbols/ta-tools.debug', entries['TA-Reborn-2.1.0-linux-arm64-symbols.tar.gz'])

    def test_a_package_without_one_of_the_programs_is_refused(self):
        self.fixtures()
        target = 'x86_64-unknown-linux-gnu'
        name = 'TA-Reborn-2.1.0-linux-x64.tar.gz'
        self.archive(name, [e for e in release.program_entries(self.ver, target)[name] if not e.endswith('/ta-tools')])
        self.manifest(target)
        with self.assertRaisesRegex(ValueError, 'lacks TA-Reborn-2.1.0-linux-x64/ta-tools'):
            release.record(self.source, self.ver, target, self.revision)
        # Nor does a release set made of it pass, even with a build record made without the check.
        with patch.object(release, 'check_programs'):
            release.record(self.source, self.ver, target, self.revision)
        with self.assertRaisesRegex(ValueError, 'lacks'):
            release.assemble(self.source, self.root / 'publish', self.ver, self.revision)
        self.assertFalse((self.root / 'publish').exists())
        name = 'TA-Reborn-2.1.0-windows-x64-symbols.zip'
        (self.source / name).write_bytes(b'not a zip')
        with self.assertRaisesRegex(ValueError, 'cannot be read'):
            release.check_programs(self.source, self.ver, 'x86_64-pc-windows-msvc')

    def test_checksum_manifest_cannot_omit_symbols_or_repeat_an_entry(self):
        self.fixtures()
        target = 'x86_64-pc-windows-msvc'
        _, name, _ = release.names(self.ver, target)
        manifest = self.source / name
        lines = manifest.read_text().splitlines()
        manifest.write_text('\n'.join(lines[:-1]) + '\n')
        with self.assertRaisesRegex(ValueError, 'exactly'):
            release.record(self.source, self.ver, target, self.revision)
        manifest.write_text('\n'.join(lines + [lines[0]]) + '\n')
        with self.assertRaisesRegex(ValueError, 'duplicate'):
            release.record(self.source, self.ver, target, self.revision)

    def test_release_tag_must_match_workspace_version_but_manual_branch_build_is_allowed(self):
        release.validate_event(self.ver, 'workflow_dispatch', {}, 'refs/heads/test')
        event = {'action': 'published', 'release': {'tag_name': 'v2.1.0', 'draft': False}}
        release.validate_event(self.ver, 'release', event, 'refs/tags/v2.1.0')
        for bad in ['v2.0.0', 'latest', 'v2.1.0\nmalicious']:
            event['release']['tag_name'] = bad
            with self.assertRaises(ValueError):
                release.validate_event(self.ver, 'release', event, '')

    def test_assembly_never_overwrites_a_previous_output(self):
        output = self.root / 'publish'
        output.mkdir()
        with self.assertRaisesRegex(ValueError, 'already exists'):
            release.assemble(self.source, output, self.ver, self.revision)

    def test_publisher_does_not_clobber_existing_or_immutable_assets(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        for state in [dict(isDraft=False, isImmutable=True, assets=[]),
                      dict(isDraft=False, isImmutable=False, assets=[]),
                      dict(isDraft=True, isImmutable=False, assets=[{'name': 'TA-Reborn-2.1.0-setup.exe'}]),
                      dict(isDraft=True, isImmutable=False, assets=[{'name': 'another-setup.exe'}]),
                      dict(isDraft=True, isImmutable=False, assets=[{'name': 'another-SHA256SUMS.txt'}])]:
            with patch.object(release.subprocess, 'check_output', return_value=json.dumps(state)), \
                 patch.object(release.subprocess, 'run') as upload:
                with self.assertRaises(ValueError):
                    release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
                upload.assert_not_called()

    def test_legacy_checksums_and_x64_setup_are_uploaded_before_concurrent_archives(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        for draft in (True,):
            state = dict(isDraft=draft, isImmutable=False, assets=[])
            with patch.object(release.subprocess, 'check_output', return_value=json.dumps(state)), \
                 patch.object(release.subprocess, 'run') as upload:
                release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
                calls = [call.args[0] for call in upload.call_args_list]
                self.assertEqual(len(calls), 3)
                self.assertEqual(calls[0][-1], str(folder / 'TA-Reborn-2.1.0-SHA256SUMS.txt'))
                self.assertEqual(calls[1][-1], str(folder / 'TA-Reborn-2.1.0-setup.exe'))
                self.assertEqual(len(calls[0]), 7)
                self.assertEqual(len(calls[1]), 7)
                self.assertIn(str(folder / 'TA-Reborn-2.1.0-windows-arm64-setup.exe'), calls[2])
                self.assertTrue(all('--clobber' not in call for call in calls))

    def test_publisher_rechecks_payloads_before_uploading(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        (folder / 'TA-Reborn-2.1.0-windows-arm64-setup.exe').write_bytes(b'changed after assembly')
        with patch.object(release.subprocess, 'run') as upload:
            with self.assertRaisesRegex(ValueError, 'Checksum mismatch'):
                release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
            upload.assert_not_called()

    def test_publisher_requires_build_records_from_current_checkout(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        with patch.object(release, 'commit', return_value='b' * 40), \
             patch.object(release.subprocess, 'run') as upload:
            with self.assertRaisesRegex(ValueError, 'revision'):
                release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
            upload.assert_not_called()

    def test_publisher_rechecks_every_target_record(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        _, _, name = release.names(self.ver, 'aarch64-unknown-linux-gnu')
        record = folder / name
        original = record.read_text()
        data = json.loads(original)
        data['target'] = 'x86_64-unknown-linux-gnu'
        record.write_text(json.dumps(data))
        with patch.object(release.subprocess, 'run') as upload:
            with self.assertRaisesRegex(ValueError, 'Build record'):
                release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
            upload.assert_not_called()

    def test_publisher_requires_complete_valid_global_checksums(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        manifest = folder / 'TA-Reborn-2.1.0-SHA256SUMS.txt'
        lines = manifest.read_text().splitlines()
        changes = [
            (lines[:-1], 'exactly'),
            (lines + [lines[0]], 'duplicate'),
            (['0' * 64 + lines[0][64:]] + lines[1:], 'Global checksum mismatch'),
        ]
        for changed, error in changes:
            with self.subTest(error=error), patch.object(release.subprocess, 'run') as upload:
                manifest.write_text('\n'.join(changed) + '\n')
                with self.assertRaisesRegex(ValueError, error):
                    release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
                upload.assert_not_called()

    def test_publisher_rejects_arm64_legacy_alias_even_with_matching_global_checksum(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        alias = folder / 'TA-Reborn-2.1.0-setup.exe'
        original_hash = release.digest(alias)
        alias.write_bytes((folder / 'TA-Reborn-2.1.0-windows-arm64-setup.exe').read_bytes())
        manifest = folder / 'TA-Reborn-2.1.0-SHA256SUMS.txt'
        manifest.write_text(manifest.read_text().replace(
            f'{original_hash}  {alias.name}', f'{release.digest(alias)}  {alias.name}'))
        with patch.object(release.subprocess, 'run') as upload:
            with self.assertRaisesRegex(ValueError, 'Legacy setup must be identical'):
                release.publish(folder, self.ver, 'owner/repo', 'v2.1.0')
            upload.assert_not_called()

    def uploaded(self, folder, **changes):
        assets = [dict(name=p.name, size=p.stat().st_size, state='uploaded') for p in sorted(folder.iterdir())]
        for asset in assets:
            asset.update(changes.get(asset['name'], {}))
        return assets

    def test_the_build_needs_an_empty_draft_for_its_tag(self):
        for state, error in [(dict(isDraft=False, assets=[], name='TA Reborn 2.1.0'), 'already published'),
                             (dict(isDraft=True, assets=[{'name': 'x'}], name='TA Reborn 2.1.0'), 'already holds files')]:
            with patch.object(release.subprocess, 'check_output', return_value=json.dumps(state)):
                with self.assertRaisesRegex(ValueError, error):
                    release.require_draft(self.ver, 'owner/repo', 'v2.1.0')
        with patch.object(release.subprocess, 'check_output', side_effect=release.subprocess.CalledProcessError(1, 'gh')):
            with self.assertRaisesRegex(ValueError, 'create its draft'):
                release.require_draft(self.ver, 'owner/repo', 'v2.1.0')
        with self.assertRaisesRegex(ValueError, 'does not match'):
            release.require_draft(self.ver, 'owner/repo', 'v2.2.0')
        state = dict(isDraft=True, assets=[], name='TA Reborn 2.1.0')
        with patch.object(release.subprocess, 'check_output', return_value=json.dumps(state)):
            self.assertEqual(release.require_draft(self.ver, 'owner/repo', 'v2.1.0'), 'TA Reborn 2.1.0')

    def test_a_complete_draft_is_published_before_the_previous_release_is_deleted(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        draft = json.dumps(dict(isDraft=True, assets=self.uploaded(folder)))
        listed = json.dumps([dict(tagName='v2.1.0', isLatest=False), dict(tagName='v2.0.9', isLatest=True), dict(tagName='v2.0.8', isLatest=False)])
        front_page = 'https://github.com/owner/repo/releases/latest'
        answers = [draft, listed, json.dumps(dict(isDraft=False)), front_page]
        with patch.object(release.subprocess, 'check_output', side_effect=answers), \
             patch.object(release.subprocess, 'run') as run:
            self.assertEqual(release.promote(folder, self.ver, 'owner/repo', 'v2.1.0'), ['v2.0.9'])
        calls = [call.args[0] for call in run.call_args_list]
        self.assertEqual(calls[0][:4], ['gh', 'release', 'edit', 'v2.1.0'])
        self.assertIn('--draft=false', calls[0])
        self.assertIn('--latest', calls[0])
        self.assertEqual(calls[1][:4], ['gh', 'release', 'delete', 'v2.0.9'])
        self.assertNotIn('--cleanup-tag', calls[1])
        self.assertEqual(len(calls), 2, 'only the previous latest release goes')

    def test_the_previous_release_stays_while_the_front_page_links_to_its_files(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        draft = json.dumps(dict(isDraft=True, assets=self.uploaded(folder)))
        listed = json.dumps([dict(tagName='v2.0.9', isLatest=True)])
        link = 'https://github.com/owner/repo/releases/download/{}/TA-Reborn-{}-windows-x64-setup.exe'
        # (The version's pull request is merged after publication: main's README is the old one until then.)
        for readme, retired in [(link.format('v2.0.9', '2.0.9'), []),
                                (link.format('v2.1.0', '2.1.0'), ['v2.0.9']),
                                (link.format('v2.0.90', '2.0.90'), ['v2.0.9']),
                                (release.subprocess.CalledProcessError(1, 'gh'), [])]:
            answers = [draft, listed, json.dumps(dict(isDraft=False)), readme]
            with patch.object(release.subprocess, 'check_output', side_effect=answers), \
                 patch.object(release.subprocess, 'run') as run, patch('builtins.print') as said:
                self.assertEqual(release.promote(folder, self.ver, 'owner/repo', 'v2.1.0'), retired, readme)
            calls = [call.args[0][:4] for call in run.call_args_list]
            self.assertEqual(calls[0], ['gh', 'release', 'edit', 'v2.1.0'], 'the new release is out either way')
            self.assertEqual(calls[1:], [['gh', 'release', 'delete', old] for old in retired])
            self.assertEqual(said.called, not retired, 'a release left up is told, with what deletes it')

    def test_an_incomplete_or_published_draft_is_not_promoted(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        setup = 'TA-Reborn-2.1.0-windows-x64-setup.exe'
        for state, error in [(dict(isDraft=True, assets=self.uploaded(folder)[1:]), 'exactly the release set'),
                             (dict(isDraft=True, assets=self.uploaded(folder, **{setup: dict(size=1)})), 'Incomplete upload'),
                             (dict(isDraft=True, assets=self.uploaded(folder, **{setup: dict(state='starter')})), 'Incomplete upload'),
                             (dict(isDraft=False, assets=self.uploaded(folder)), 'not a draft')]:
            with patch.object(release.subprocess, 'check_output', return_value=json.dumps(state)), \
                 patch.object(release.subprocess, 'run') as run:
                with self.assertRaisesRegex(ValueError, error):
                    release.promote(folder, self.ver, 'owner/repo', 'v2.1.0')
                run.assert_not_called()

    def test_an_older_build_never_replaces_a_newer_latest_release(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        draft = json.dumps(dict(isDraft=True, assets=self.uploaded(folder)))
        # (Newer; a tag naming no version; the same version under another tag.)
        for latest in ('v2.2.0', 'nightly', 'v2.1.0+rebuilt'):
            listed = json.dumps([dict(tagName=latest, isLatest=True), dict(tagName='v2.0.9', isLatest=False)])
            with patch.object(release.subprocess, 'check_output', side_effect=[draft, listed]),                  patch.object(release.subprocess, 'run') as run:
                with self.assertRaisesRegex(ValueError, 'stays a draft'):
                    release.promote(folder, self.ver, 'owner/repo', 'v2.1.0')
                run.assert_not_called()

    def test_only_the_previous_versions_tag_stays_with_the_new_one(self):
        tags = 'v2.1.0\nv2.0.10\nv2.0.9\nv2.0.8\nv2.1.0-rc.1\nnightly\nv2.2.0\nv1.9.0\n'
        with patch.object(release.subprocess, 'check_output', return_value=tags), \
             patch.object(release.subprocess, 'run', return_value=release.subprocess.CompletedProcess([], 0)) as run:
            deleted = release.prune_tags('owner/repo', 'v2.1.0')
        # (The previous release's, v2.0.10, stays, not its own release candidate's; a tag naming
        # no version, and a newer one, are not this release's to touch.)
        self.assertEqual(deleted, ['v1.9.0', 'v2.0.8', 'v2.0.9', 'v2.1.0-rc.1'])
        calls = [call.args[0] for call in run.call_args_list]
        self.assertEqual(calls, [['gh', 'api', '-X', 'DELETE', f'repos/owner/repo/git/refs/tags/{t}'] for t in deleted])

    def test_a_tag_that_cannot_be_deleted_does_not_fail_the_release(self):
        with patch.object(release.subprocess, 'check_output', return_value='v2.1.0 v2.0.9 v2.0.8 v2.0.7'), \
             patch.object(release.subprocess, 'run', side_effect=[release.subprocess.CompletedProcess([], 1), release.subprocess.CompletedProcess([], 0)]):
            self.assertEqual(release.prune_tags('owner/repo', 'v2.1.0'), ['v2.0.8'])
        with patch.object(release.subprocess, 'check_output', return_value='v2.1.0 v2.0.9'), \
             patch.object(release.subprocess, 'run') as run:
            self.assertEqual(release.prune_tags('owner/repo', 'v2.1.0'), [], 'the previous version alone: nothing to delete')
            run.assert_not_called()
        self.assertEqual(release.prune_tags('owner/repo', 'nightly'), [], 'a tag naming no version prunes nothing')

    def test_versions_order_by_number_and_a_prerelease_comes_first(self):
        key = release.version_key
        self.assertLess(key('v2.1.0'), key('v2.1.1'))
        self.assertLess(key('v2.9.0'), key('v2.10.0'))
        self.assertLess(key('v2.1.0-rc.1'), key('v2.1.0'))
        self.assertEqual(key('2.1.0'), key('v2.1.0'))
        self.assertIsNone(key('nightly'))

    def test_the_first_release_has_no_previous_one_to_delete(self):
        self.fixtures()
        folder = self.root / 'publish'
        release.assemble(self.source, folder, self.ver, self.revision)
        answers = [json.dumps(dict(isDraft=True, assets=self.uploaded(folder))), json.dumps([]), json.dumps(dict(isDraft=False))]
        with patch.object(release.subprocess, 'check_output', side_effect=answers), \
             patch.object(release.subprocess, 'run') as run:
            self.assertEqual(release.promote(folder, self.ver, 'owner/repo', 'v2.1.0'), [])
        self.assertEqual(len(run.call_args_list), 1)

    def test_workspace_version_is_read_from_the_correct_section(self):
        (self.root / 'Cargo.toml').write_text('[package]\nversion="0.1.0"\n[workspace.package]\nversion = "2.1.0-rc.1"\n')
        self.assertEqual(release.version(self.root), '2.1.0-rc.1')

    def test_the_readme_links_to_the_files_of_the_version_being_released(self):
        def readme(tag, name):
            (self.root / 'README.md').write_text(f'[The setup](https://github.com/x/y/releases/download/{tag}/{name}), [all](https://github.com/x/y/releases/latest)\n')

        readme('v2.1.0', 'TA-Reborn-2.1.0-windows-x64-setup.exe')
        release.validate_readme('2.1.0', self.root)
        for tag, name in (('v2.0.9', 'TA-Reborn-2.0.9-windows-x64-setup.exe'), ('v2.1.0', 'TA-Reborn-2.0.9-windows-x64-setup.exe'), ('v2.1.0', 'TA-Reborn-2.1.0-windows-setup.exe')):
            readme(tag, name)
            with self.assertRaisesRegex(ValueError, 'README.md links to files that 2.1.0 does not have'):
                release.validate_readme('2.1.0', self.root)

    def test_every_lock_file_must_name_the_version_being_released(self):
        for folder, name in (('crates/ta_fixed', 'ta_fixed'), ('apps/ta_game', 'ta_game')):
            (self.root / folder).mkdir(parents=True)
            (self.root / folder / 'Cargo.toml').write_text(f'[package]\nname = "{name}"\nversion.workspace = true\n')
        (self.root / 'sdk').mkdir()

        def lock(path, *packages):
            (self.root / path).write_text('version = 4\n\n' + '\n'.join(f'[[package]]\nname = "{n}"\nversion = "{v}"\n' for n, v in packages))

        # (The patched naga and the kit's own crates have versions of their own.)
        lock('Cargo.lock', ('naga', '30.0.1'), ('ta_fixed', '2.1.0'), ('ta_game', '2.1.0'))
        lock('sdk/Cargo.lock', ('simple', '1.2.0'), ('ta_fixed', '2.1.0'))
        release.validate_locks('2.1.0', self.root)
        lock('sdk/Cargo.lock', ('simple', '1.2.0'), ('ta_fixed', '2.0.9'))
        with self.assertRaisesRegex(ValueError, 'sdk/Cargo.lock has ta_fixed 2.0.9'):
            release.validate_locks('2.1.0', self.root)


if __name__ == '__main__':
    unittest.main()
