import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).parents[3]
sys.dont_write_bytecode = True


def tool(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


film = tool('film', 'tools/film/film.py')
render = tool('render', 'design/video/render.py')
try:
    import numpy  # noqa: F401
    mix = tool('mix', 'tools/film/mix.py')
except ImportError:
    mix = None


class CopyTests(unittest.TestCase):
    """The copy of the original that the player has chosen is the one a film is made with."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.top = Path(folder.name) / ('TA Reborn' if os.name == 'nt' else 'ta-reborn')
        self.top.mkdir()
        env = patch.dict(os.environ, {'APPDATA': folder.name, 'XDG_CONFIG_HOME': folder.name})
        env.start()
        self.addCleanup(env.stop)

    def write(self, name, text):
        file = self.top / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding='utf-8')

    def test_the_settings_name_it(self):
        self.write('config.toml', "game_dir = 'D:/Games/TA'\n[graphics]\nmsaa = 4\n")
        self.assertEqual(film.players_copy(), 'D:/Games/TA')

    def test_the_commander_chosen_last_goes_first(self):
        self.write('config.toml', "game_dir = 'D:/Games/TA'\n")
        self.write('profiles.toml', 'version = 1\nactive = "abc"\n')
        self.write('profiles/abc/config.toml', "game_dir = 'E:/TA'\n")
        self.assertEqual(film.players_copy(), 'E:/TA')
        self.write('profiles/abc/config.toml', '[graphics]\nmsaa = 4\n')
        self.assertEqual(film.players_copy(), 'D:/Games/TA')

    def test_nothing_chosen_and_settings_nobody_can_read(self):
        self.assertIsNone(film.players_copy())
        self.write('config.toml', 'game_dir = [')
        self.assertIsNone(film.players_copy())


class TemplateTests(unittest.TestCase):
    def test_a_template_is_found_by_its_name_and_as_a_file_from_here(self):
        opened = []

        class Page:
            def __init__(self, *size):
                pass

            def open(self, address):
                opened.append(address)

            def picture(self, at):
                return b''

            def close(self):
                pass

        with tempfile.TemporaryDirectory() as out, patch.object(render, 'Page', Page):
            here = os.getcwd()
            os.chdir(ROOT)
            try:
                for template in ('lower-third', 'design/video/lower-third.html', str(ROOT / 'design/video/lower-third.html')):
                    render.render(template, Path(out) / 'picture.png')
            finally:
                os.chdir(here)
        self.assertEqual(set(opened), {(ROOT / 'design/video/lower-third.html').as_uri()})
        self.assertEqual(len(opened), 3)

    def test_a_picture_is_handed_over_and_never_named_in_the_address(self):
        opened, told = [], []
        shown = [True]

        class Page:
            def __init__(self, *size):
                pass

            def open(self, address):
                opened.append(address)

            def run(self, script):
                told.append(script)
                return shown[0]

            def picture(self, at):
                return b''

            def close(self):
                told.append('closed')

        with tempfile.TemporaryDirectory() as out, patch.object(render, 'Page', Page):
            mine, picture = Path(out) / 'my battle.png', Path(out) / 'picture.png'
            mine.write_bytes(b'')
            page = (ROOT / 'design/video/thumbnail.html').as_uri()
            render.render('thumbnail', picture, {'picture': str(mine), 'title': 'One base left'})
            self.assertEqual(opened, [page + '?title=One%20base%20left'])
            self.assertEqual(told, [f'putPicture("picture", "{mine.resolve().as_uri()}")', 'closed'])
            # Given empty, there is none; one that cannot be shown is said, not left out in silence.
            told.clear()
            render.render('thumbnail', picture, {'picture': ''})
            self.assertEqual(told, ['putPicture("picture", "")', 'closed'])
            shown[0] = False
            with self.assertRaisesRegex(SystemExit, 'my battle.png is no picture'):
                render.render('thumbnail', picture, {'picture': str(mine)})
            self.assertEqual(told[-1], 'closed')


@unittest.skipUnless(mix, 'numpy is not installed')
class MixTests(unittest.TestCase):
    def voices(self, *lines):
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder) / 'sounds.jsonl'
            log.write_text('{"ev":"log","fps":60}\n' + '\n'.join(lines) + '\n', encoding='utf-8')
            return mix.read_log(log)[1]

    def test_a_loop_is_heard_until_it_is_stopped(self):
        play = '{"ev":"play","id":1,"frame":0,"path":"sounds/x.wav","kind":"battle","gains":[1,1],"pitch":1,"loop":true}'
        self.assertEqual(mix.log_ends(self.voices(play)), 3.0)
        self.assertEqual(mix.log_ends(self.voices(play, '{"ev":"stop","id":1,"frame":1200,"fade":0.5}')), 20.5)
        self.assertEqual(mix.log_ends(self.voices(play, '{"ev":"stop","id":1,"frame":60}')), 3.0)
        self.assertEqual(mix.log_ends([]), 3.0)

    def test_mods_of_one_name_keep_their_sounds_apart(self):
        with tempfile.TemporaryDirectory() as folder:
            a, b = (Path(folder) / name / 'mod' for name in ('one', 'two'))
            for mod in (a, b):
                (mod / 'sounds').mkdir(parents=True)
                (mod / 'sounds' / 'x.wav').write_bytes(b'RIFF')
            a, b = str(a), str(b)
            first = mix.kept_for([a])
            self.assertTrue(first.startswith('mod-'))
            self.assertEqual(first, mix.kept_for([a]))
            self.assertEqual(len({first, mix.kept_for([b]), mix.kept_for([a, b]), mix.kept_for([b, a])}), 4)
            os.utime(Path(a) / 'sounds' / 'x.wav', (2_000_000_000, 2_000_000_000))
            self.assertNotEqual(first, mix.kept_for([a]))


if __name__ == '__main__':
    unittest.main()
