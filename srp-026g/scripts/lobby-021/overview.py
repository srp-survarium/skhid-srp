"""Publish the two local harness runs as an offline review with stable pane IDs."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import struct

# Focus rectangles are measured on the 1920 x 1080 stage, before widescreen centring.
TOP = (0, 0, 1920, 146)
RIGHT = (1220, 110, 605, 926)
LEFT = (102, 110, 605, 926)
OPTIONS = (620, 228, 680, 600)
DIALOG = (655, 285, 610, 505)
ROOM = (300, 170, 1320, 784)
GROUPS = {
    'Original 0.21d': [
        ('original', 'Home', TOP), ('original-inventory', 'Inventory', RIGHT), ('original-shop', 'Shop', RIGHT)],
    'Lobby': [
        ('home', 'Home', TOP), ('squad-members', 'Squad', (0, 100, 440, 373)),
        ('squad-invite', 'Invite to squad', (0, 100, 460, 430)),
        ('nickname', 'Change name', (40, 0, 430, 120)), ('portrait', 'Face and lobby', (95, 106, 735, 620)),
        ('matchmaking', 'Finding a match', (680, 0, 560, 284))],
    'Equipment': [
        ('inventory', 'Inventory', RIGHT), ('shop', 'Shop', RIGHT), ('filters', 'Item filters', (1220, 110, 605, 254)),
        ('kit-rename', 'Rename kit', LEFT), ('loadouts', 'Saved loadouts', (102, 110, 605, 442)), ('perks', 'Kit with skills', LEFT),
        ('magazines', 'Magazines', (102, 117, 605, 465)), ('rename', 'Rename item', RIGHT)],
    'Equipment sets': [
        ('set-progress', 'Missing pieces', LEFT), ('set-active', 'Full set bonus', LEFT),
        ('set-card', 'Set on item card', (909, 295, 350, 688))],
    'Item details and actions': [
        ('comparison', 'Compare items', (674, 100, 574, 619)), ('alt', 'Alt held', (674, 100, 574, 619)),
        ('expanded', 'Ctrl, Shift and Alt', (674, 100, 574, 619)),
        ('appearance', 'Appearance', (966, 110, 866, 604)),
        ('attachments', 'Attachments', (966, 110, 866, 604)),
        ('appearance-page', 'Appearance after switching', (966, 110, 866, 604)), ('modifications', 'Modification', (646, 298, 855, 441)),
        ('upgrade', 'Upgrade', DIALOG), ('buy', 'Buy', DIALOG), ('quantity', 'Choose quantity', DIALOG),
        ('sale', 'Sell duplicates', DIALOG)],
    'Character and factions': [
        ('character', 'Character', RIGHT), ('factions', 'Factions', ROOM),
        ('history', 'Faction details', ROOM), ('chooser', 'Choose faction', ROOM)],
    'Rooms': [
        ('waiting', 'Waiting rooms', (535, 295, 850, 590)), ('rooms', 'Rooms and roster', (535, 157, 850, 874)),
        ('room-offer', 'Switch loadout', DIALOG), ('room-pin', 'Room with PIN', (535, 175, 850, 590)), ('create-room', 'Create room', ROOM),
        ('bot-form', 'Create with bots', ROOM), ('inside', 'My room', ROOM), ('member-list', 'All rooms while joined', ROOM)],
    'Match results': [('results', 'Match rewards', ROOM), ('results-quiet', 'Private match', ROOM)],
    'Players and clan': [
        ('players', 'Players', (528, 134, 864, 842)), ('player-info', 'Player details', (615, 48, 690, 990)),
        ('clan', 'Clan registration', RIGHT), ('founder', 'Founder', RIGHT), ('invited', 'Invitation', RIGHT),
        ('player-character', 'Player character', (323, 66, 1274, 978)),
        ('clan-members', 'Clan members', RIGHT), ('clan-ranks', 'Clan ranks', RIGHT),
        ('friends', 'Friends', (36, 600, 316, 456)), ('chat', 'Chat', (88, 645, 600, 435))],
    'Esc and settings': [
        ('escape', 'Esc', DIALOG), ('leave', 'Leave match', DIALOG), ('options', 'Gameplay', OPTIONS), ('controls', 'Controls', OPTIONS), ('bindings', 'Bindings', OPTIONS),
        ('key-prompt', 'Change key', DIALOG),
        ('graphics', 'Graphics', OPTIONS), ('sound', 'Sound', OPTIONS)],
}

# A short review route. The viewer also accepts any two IDs in its URL.
PAIRS = [
    ('original', 'home', 'Top strip, type and balance'),
    ('original-inventory', 'inventory', 'Header, selected state and filter spacing'),
    ('original-shop', 'shop', 'Grid, counters and empty space'),
    ('inventory', 'shop', 'Tab states and silver'),
    ('inventory', 'filters', 'Lamp position and selection contrast'),
    ('kit-rename', 'perks', 'Kit tabs, pocket positions and stat strip'),
    ('perks', 'magazines', 'Slot art and drawer edges'),
    ('rename', 'kit-rename', 'Inline editor and label alignment'),
    ('nickname', 'rename', 'Pencil, editable text and focus'),
    ('comparison', 'alt', 'Card position while holding Alt'),
    ('comparison', 'expanded', 'Key hints and column alignment'),
    ('attachments', 'appearance-page', 'Page arrows, close and confirm positions'),
    ('appearance', 'modifications', 'Action surfaces and titles'),
    ('modifications', 'upgrade', 'Modal borders and actions'),
    ('buy', 'quantity', 'Prices, slider and button row'),
    ('quantity', 'sale', 'Prompt spacing and button hierarchy'),
    ('character', 'inventory', 'Page width, title and pressed tabs'),
    ('character', 'factions', 'Progress, labels and emphasis'),
    ('factions', 'history', 'Stable faction tabs and content inset'),
    ('history', 'chooser', 'Heading and logo alignment'),
    ('portrait', 'players', 'Metal header and close control'),
    ('waiting', 'room-pin', 'PIN field and footer'),
    ('waiting', 'rooms', 'Row rhythm, headings and roster'),
    ('create-room', 'bot-form', 'Available choices and action states'),
    ('bot-form', 'inside', 'Map cards and team panel'),
    ('inside', 'member-list', 'Stable room frame and selected tab'),
    ('rooms', 'players', 'Column headers and row information'),
    ('players', 'player-info', 'Rank, name and close control'),
    ('clan', 'founder', 'Registration steps and fields'),
    ('founder', 'invited', 'Title, body and footer'),
    ('squad-members', 'friends', 'Player rows and indicators'),
    ('squad-invite', 'friends', 'Search fields, filters and dismissal'),
    ('friends', 'chat', 'Lower strip and social panes'),
    ('home', 'matchmaking', 'Play and queue states'),
    ('escape', 'options', 'Close control and frame'),
    ('options', 'controls', 'Tabs, section labels and switches'),
    ('controls', 'graphics', 'Sliders, values and defaults'),
    ('key-prompt', 'leave', 'Esc prompt type and contrast'),
    ('controls', 'bindings', 'Control names and binding sheet'),
    ('graphics', 'sound', 'Inset, type and slider alignment'),
    ('escape', 'leave', 'Prompt framing and button states'),
    ('results', 'results-quiet', 'Rewards, actions and team scores'),
    ('results', 'players', 'Score column alignment'),
    ('room-offer', 'leave', 'Confirmation and dismissal'),
    ('loadouts', 'kit-rename', 'Saved sets and named kits'),
    ('player-character', 'character', 'Read-only skills and player controls'),
    ('clan-members', 'clan-ranks', 'Rank selection, roster and controls'),
    ('set-progress', 'set-active', 'Missing pieces and active bonus'),
    ('set-card', 'set-progress', 'Set names, piece lists and bonus value'),
]


def dialog_index(folder):
    """Compare the registered popup roots, independently of class names or skin."""
    if not folder:
        return []
    import build as movies
    from build import swf
    cache = Path(os.getenv('SKHID_CHECKS_CACHE', Path.home() / '.cache/skhid-checks')) / 'originals'

    def sprites(path):
        _, tags = swf.split(path.read_bytes())
        names = {name: cid for cid, name in swf.symbol_classes(tags)}
        clips = {movies.number(swf.payload(raw)): swf.payload(raw) for k, raw in tags if k == movies.ref.SPRITE}
        return names, clips

    dialogs = []
    for movie, entry in [('lobby_menu', 'LobbyMenu.as'), ('main_menu', 'MainMenu.as')]:
        tree = movies.PAGES.with_name(movie)
        digest = movies.flash.load(tree)['movie_sha256']
        old, before = sprites(cache / (digest + '.swf'))
        current, after = sprites(folder / (movie + '.swf'))
        source = (tree / 'src' / entry).read_text()
        registrations = dict(re.findall(r'Message\.registerMessage\("([^"]+)",(\w+)\)', source))
        overrides = {p.stem for p in (movies.HOME.with_name(movie) / 'src').rglob('*.as')}
        for key, name in registrations.items():
            state = 'Code'
            if old.get(name) in before and current.get(name) in after:
                # Restore the linker's ID offset and Scaleform class placements.
                # Compare the complete timeline, skipping its own two-byte ID.
                shift = current[name] - old[name]
                expected = movies.sprite(before[old[name]], old, lambda cid: cid + shift)
                state = '0.26 layout' if expected[2:] == after[current[name]][2:] else 'Rebuilt layout'
            dialogs.append(dict(movie=movie, key=key, renderer=name, timeline=state,
                                customClass=name in overrides))
    return dialogs


def build(args):
    groups = dict(GROUPS)
    if not args.originals:
        del groups['Original 0.21d']
    rows = []
    files = []
    seen = {}
    for group, views in groups.items():
        for key, title, focus in views:
            row = dict(id=key, title=title, group=group, focus=focus)
            rows.append(row)
            if group == 'Original 0.21d':
                name = 'original-021d.png' if key == 'original' else key + '.png'
                images = [('normal', args.originals / name, name, 1920)]
            else:
                menu = group == 'Esc and settings'
                images = [('normal', (args.menu if menu else args.home) / (key + '.png'), 'native-' + key + '.png', 1920),
                          ('wide', (args.wide_menu if menu else args.wide) / (key + '.png'), 'native-wide-' + key + '.png', 2560)]
            for size, src, dest, width in images:
                data = src.read_bytes()
                if data[:8] != b'\x89PNG\r\n\x1a\n' or struct.unpack('>II', data[16:24]) != (width, 1080):
                    raise ValueError(f'Bad dimensions for {src}')
                digest = hashlib.sha256(data).hexdigest()
                if digest in seen:
                    raise ValueError(f'Identical frames in {src} and {seen[digest]}')
                seen[digest] = src
                files.append((src, args.out / dest))
                row[size] = dest
    for folder in (args.home, args.wide, args.menu, args.wide_menu):
        log = (folder / 'home.log').read_text()
        if 'HOME RESULT pass' not in log or 'ERROR ruffle_core::avm2' in log or 'HOME ERROR' in log:
            raise ValueError(f'Incomplete run in {folder}')
        for src, _ in files:
            if src.parent == folder and src.stat().st_mtime < (folder / 'test.swf').stat().st_mtime:
                raise ValueError(f'Stale capture {src}')
    ids = {row['id'] for row in rows}
    pairs = [p for p in PAIRS if p[0] in ids and p[1] in ids]
    manifest = json.dumps(dict(panes=rows, pairs=pairs, dialogs=dialog_index(args.movies)), indent=2)
    page = Path(__file__).with_name('overview.html').read_text().replace('/*MANIFEST*/', manifest)
    args.out.mkdir(exist_ok=True, parents=True)
    for src, dest in files:
        if src.resolve() != dest.resolve():
            shutil.copyfile(src, dest)
    (args.out / 'overview.json').write_text(manifest + '\n')
    (args.out / 'overview.html').write_text(page)
    print(f'{len(rows)} panes, {len(files)} captures, {len(pairs)} comparisons in {args.out}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('home', 'wide', 'menu', 'wide_menu', 'out'):
        parser.add_argument(name, type=Path)
    parser.add_argument('--originals', type=Path)
    parser.add_argument('--movies', type=Path, help='packed flash_movies folder for the dialog audit')
    build(parser.parse_args())
