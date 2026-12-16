"""Build the separate Home movie. 0.21d owns the stage and native character IDs.
Keep the unported pages in a separate ID range, including their extended fonts.
Both originals must already be in the project's checks cache.
"""
import argparse
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
HOME = ROOT / 'srp-026g/flash/021d/lobby_menu'
PAGES = ROOT / 'srp-026g/flash/lobby_menu'
sys.path.insert(0, str(ROOT / 'tools/actionscript'))
import flash_tree as flash
import swf
import references as ref
import layouts
import options
import kit_icons

# Include controls instantiated from code as well as the ones on the timeline.
CONTROLS = ('SrvScrollBar', 'SrvStatusPanel', 'SrvTopMenu', 'WindowTabToggleButton', 'LobbyMenu_TopPanelIcons',
            'SrvBottomPanel', 'ButtonChatTabBottom', 'NameEditButton', 'ButtonCloseWindow2', 'MessageSmallBackground',
            'McMeesageBackground_01', 'McExitBackground', 'SvButton1', 'SvButton2', 'ContextPattern',
            'SrvInventoryTabButton', 'SvrToggleButtonBig', 'LabelMaintence', 'CoinsIcon2', 'SrvCategoryTab')
# Omit the placements themselves, including the old invisible purchase targets.
OMIT = {'profiles_container', 'btn_premium', 'icon_generic', 'icon_premium', 'hintButtonP',
        'hintButtonG', 'btn_add_premium_money', 'btn_add_regular_money', 'txGeneric',
        'txPremium', 'lobbyGameSearch'}


def number(body, at=0):
    return struct.unpack_from('<H', body, at)[0]


def sprite(body, by_name, adjust, omit=(), surfaces=None):
    frame = 1
    out = [body[:4]]
    for kind, raw in swf.tags_of(body[4:]):
        if kind == 1:
            frame += 1
        if kind in (ref.PLACE2, ref.PLACE3):
            part = bytearray(swf.payload(raw))
            depth = number(part, 1 + (kind == ref.PLACE3))
            if surfaces and (frame, depth) in surfaces:
                item = surfaces[frame, depth]
                if item is not None:
                    out.append(item.tag(depth, part[0] & 1))
                continue
            at, cls, name = ref._place(kind, part)
            if name and part[slice(*name)].decode() in omit:
                continue
            if at is None and cls:
                # Scaleform's class placements also work in Ruffle as ID placements.
                cid = by_name[part[slice(*cls)].decode()]
                at = cls[0]
                part[at:cls[1] + 1] = struct.pack('<H', cid)
                part[0] |= 2
                part[1] &= ~8
            if at is not None:
                struct.pack_into('<H', part, at, adjust(number(part, at)))
            raw = swf.tag(kind, bytes(part))
        out.append(raw)
    return b''.join(out)


def definition(kind, raw, by_name, adjust, omit=(), fonts=None):
    body = bytearray(swf.payload(raw))
    if kind == ref.SPRITE:
        return sprite(body, by_name, adjust, omit)
    if kind in ref.SHAPES:
        offsets = ref._shape_bitmaps(bytes(body), ref.SHAPES[kind])
    elif kind in ref.MORPHS:
        offsets = ref._morph_bitmaps(bytes(body), ref.MORPHS[kind])
    elif kind == ref.EDIT_TEXT:
        at = ref._edit_text_font(body)
        offsets = [] if at is None else [at]
    elif kind in swf.BITMAPS | {ref.FONT3, ref.FONT2}:
        offsets = []
    else:
        raise ValueError(f'Unsupported definition {kind} for {number(body)}')
    for at in offsets:
        cid = number(body, at)
        dest = fonts[cid] if fonts and kind == ref.EDIT_TEXT and cid in fonts else adjust(cid)
        struct.pack_into('<H', body, at, dest)
    return bytes(body)


def fonts(tags):
    for kind, raw in tags:
        if kind == ref.FONT3:
            body = swf.payload(raw)
            cid, flags, _, length = struct.unpack_from('<HBBB', body)
            yield (body[5:5+length].rstrip(b'\0'), flags & 3), number(body, 5+length), cid


def compose(original, pages, code, menu=False):
    header, tags = swf.split(original)
    home_names = {name: cid for cid, name in swf.symbol_classes(tags)}
    page_names = {name: cid for cid, name in swf.symbol_classes(pages)}
    page_ids = swf.character_ids(pages)
    offset = max(swf.character_ids(tags))
    if max(page_ids) + offset >= 65535:
        raise ValueError('Lobby character ID space exhausted')

    windows = {'SrvPlayerRanking': 'SrvPlayerRanking', 'SrvRankingRenderer': 'SrvRankingRenderer',
               'SrvRankingRendererPlayer': 'SrvRankingRendererPlayer', 'SrvFriendsMenu': 'SrvFriendsMenuReskin',
               'SrvChatTab': 'SrvChatTab', 'SrvScrollBar': 'SrvScrollBar', 'SrvQuestWindow': 'SrvQuestWindowSkinned', 'SrvQuestItemRenderer': 'SrvQuestItemRenderer',
               'SrvReputationRenderer': 'SrvQuestFactionTab', 'ammo_container': 'SrvPDAmmoContainer',
               'SrvInventoryList': 'SrvInventoryReskin', 'SrvPlayerProfile': 'SrvLocalPlayerProfile',
               'SrvPaperDoll': 'SrvPlayerPaperDoll', 'PaperDollSlotMain': 'SrvItemRendererFull',
               'SrvInventoryItem': 'SrvItemRendererInv', 'PaperDollSlotQuick': 'SrvItemQuickSlotRenderer'}
    if menu:
        windows = options.WINDOWS
    migrated = {page_names[current]: home_names[original] for original, current in windows.items()}

    def page(cid):
        return migrated.get(cid, cid + offset if cid in page_ids else 65535)

    # Keep the largest complete alphabet for each original style.
    full = {}
    for key, count, cid in fonts(pages):
        full[key] = max((count, page(cid)), full.get(key, (0, 0)))
    replacements = {cid: full[key][1] for key, _, cid in fonts(tags) if key in full}
    definitions = {number(swf.payload(raw)): (kind, raw) for kind, raw in tags if kind in swf.DEFINES}
    native = {}

    def visit(cid):
        if cid not in definitions:
            return 65535
        if cid not in native:
            kind, raw = definitions[cid]
            native[cid] = None
            body = definition(kind, raw, home_names, visit, OMIT, replacements)
            native[cid] = swf.tag(kind, body)
        return cid

    if menu:
        native.update(options.assemble(definitions, home_names, visit, pages, page_names, page))
        frames, surfaces, extras = {}, {}, []
        bound = [(cid, name) for name, cid in home_names.items() if cid in native]
    else:
        frames, surfaces, plate, native_windows, tab_skin = layouts.assemble(definitions, home_names, visit, pages, page_names, page)
        native.update(native_windows)
        extras = []
        def export(name, parts):
            cid = offset + max(page_ids) + len(extras) + 1
            body = struct.pack('<HH', cid, 1) + b''.join(p.tag(i) for i, p in enumerate(parts, 1))
            extras.append((cid, name, swf.tag(ref.SPRITE, body + swf.tag(1, b'') + swf.tag(0, b''))))
        quest = layouts.children(definitions[home_names['SrvQuestWindow']][1], home_names)
        from dataclasses import replace
        # The 0.21 equipment emblem has its own dark and lit frames.
        emblem = layouts.children(definitions[home_names['SrvCategoryTab']][1], home_names)['icon']
        export('SetEmblem', [replace(emblem, cid=visit(emblem.cid)).scaled(1, 1)])
        export('RoomsPanelArt', [replace(quest[1], cid=visit(quest[1].cid))])
        export('PanelTitle', [replace(quest['label'], cid=visit(quest['label'].cid)).scaled(1, 1)])
        # Shared toggle faces and the room, map and roster plates.
        # Export the artwork without attaching the source control's callbacks.
        for name, owner, depth, frame in (
            ('ToggleFace', 'SvrToggleButtonBig', 1, 1),
            ('SelectedToggleFace', 'SvrToggleButtonBig', 1, 23),
            ('RoomInset', 'SrvInventoryItem', 1, 1),
            ('PerkHighlight', 'SrvInventoryItem', 1, 11),
            ('RoomRail', 'SrvReputationRenderer', 2, 1),
            ('RoomMap', 'SrvQuestItemRenderer', 1, 1),
            ('RoomDirectoryPlate', 'SrvPlayerRanking', 1, 1),
            ('RoomChoice', 'SrvQuestItemRendererSelect', 1, 1),
        ):
            art = layouts.children(definitions[home_names[owner]][1], home_names, frame)[depth]
            export(name, [replace(art, cid=visit(art.cid)).scaled(1, 1)])
        for name in CONTROLS:
            visit(home_names[name])
        tab = home_names['SrvInventoryTabButton']
        native[tab] = swf.tag(ref.SPRITE, sprite(swf.payload(native[tab]), home_names, visit, surfaces=tab_skin))
        # The current game constructs the status control by this name.
        aliases = {**windows, 'SrvStatusPanel': 'SrvTopMenuContainer', 'CoinsIcon2': 'HomeSilver',
                   'MessageSmallBackground': 'PortraitBackground'}
        bound = [(cid, aliases.get(name, name)) for name, cid in home_names.items() if cid in native]
        bound.append((plate, 'EquipmentPlate'))
    selected = {name for _, name in bound}
    bound += [(page(cid), name) for name, cid in page_names.items() if cid and name not in selected]
    bound.append((0, 'MainMenu' if menu else 'HomeLobby'))
    # Neither movie places anything on its root. Refuse an unexpected change to that assumption.
    if any(k in (4, 26, 70) for k, _ in tags + pages):
        raise ValueError('Unexpected root placement')
    out = [(k, r) for k, r in tags if k in (69, 77, 65, 9, 41, 43)]
    for kind, raw in pages:
        if kind in swf.DEFINES or kind in ref.ATTACHED:
            cid = number(swf.payload(raw))
            if cid in migrated:
                continue
            if kind == ref.SPRITE and cid in frames:
                body = bytearray(frames[cid])
            elif kind == ref.SPRITE and cid in surfaces:
                body = bytearray(sprite(swf.payload(raw), page_names, page, surfaces=surfaces[cid]))
            else:
                body = bytearray(definition(kind, raw, page_names, page) if kind in swf.DEFINES else swf.payload(raw))
            struct.pack_into('<H', body, 0, page(number(body)))
            out.append((kind, swf.tag(kind, bytes(body))))
        elif kind == 8:
            out.append((kind, raw))
    for kind, raw in tags:
        if kind in swf.DEFINES or kind in ref.ATTACHED:
            cid = number(swf.payload(raw))
            if cid in native:
                out.append((kind, native[cid] if kind in swf.DEFINES else raw))
        elif kind == 8:
            out.append((kind, raw))
    # Preserve the exported linkage names for Scaleform as well as SymbolClass.
    for cid, name, raw in extras:
        out.append((ref.SPRITE, raw))
        bound.append((cid, name))
    exports = [(i, name) for i, name in bound if i]
    out.append((56, swf.tag(56, swf.payload(swf.symbol_class(exports)))))
    out += code + [(76, swf.symbol_class(bound)), (1, swf.tag(1, b'')), (0, swf.tag(0, b''))]
    movie = swf.compressed(swf.join(header, out), original)
    print(f'Home: {len(native)} native definitions, {len(selected)} native symbols, {flash.check(movie)} classes')
    return movie


def game_atlases(pages, current):
    """Preserve icons the setup's content packs added. Read by linkage name,
    never by a numeric ID from a different movie or by copying its timeline."""
    _, mounted = swf.split(current.read_bytes())
    wanted = {name for _, name in swf.symbol_classes(pages)
              if name.startswith('LobbyMenu_') and name.endswith(('Icons', 'IconsBig'))
              and name != 'LobbyMenu_TopPanelIcons'}
    names = dict(swf.symbol_classes(mounted))
    sheets = {names[number(swf.payload(raw))]: (kind, swf.payload(raw)[2:])
              for kind, raw in mounted if kind in swf.BITMAPS and names.get(number(swf.payload(raw))) in wanted}
    own = dict(swf.symbol_classes(pages))
    result = []
    for kind, raw in pages:
        if kind in swf.BITMAPS:
            cid = number(swf.payload(raw))
            name = own.get(cid)
            if name in sheets:
                kind, data = sheets[name]
                raw = swf.tag(kind, struct.pack('<H', cid) + data)
        result.append((kind, raw))
    return result


def build(output, cache, tools, derived=None, current=None, menu=False):
    def original(tree):
        return cache / (flash.load(tree)['movie_sha256'] + '.swf')

    home = HOME.with_name('main_menu') if menu else HOME
    services = PAGES.with_name('main_menu') if menu else PAGES
    data = original(home).read_bytes()
    if flash.sha(data) != flash.load(home)['movie_sha256']:
        raise ValueError('Expected the original 0.21d movie')
    _, pages = swf.split(flash.graphics(services, original(services), cache))
    if current:
        pages = game_atlases(pages, current)
    if not menu:
        pages = kit_icons.install(pages, cache)
    with tempfile.TemporaryDirectory(prefix='home-021-') as tmp:
        work = Path(tmp)
        source = work / 'src'
        shutil.copytree(home / 'src', source)
        # Import remaining game services and pages only where Home has no implementation.
        for path in (services / 'src').rglob('*.as'):
            dest = source / path.relative_to(services / 'src')
            if not dest.exists():
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(path, dest)
        for relative, text in (flash.tables(services, derived) | flash.picture_classes(services)).items():
            (source / relative).write_text(text)
        code = flash.compile_tree(source, tools, swf.uncompressed(data)[3], work)
    output.write_bytes(compose(data, pages, code, menu))


if __name__ == '__main__':
    main = Path(subprocess.check_output(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'],
                                        text=True).strip()).parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path)
    parser.add_argument('--menu', action='store_true', help='build the separate Esc and Options movie')
    checks = Path(os.getenv('SKHID_CHECKS_CACHE', Path.home() / '.cache/skhid-checks'))
    parser.add_argument('--originals', type=Path, default=checks / 'originals')
    parser.add_argument('--tools', type=Path, default=os.getenv('SRP_AS_TOOLS', main / 'private/actionscript/tools.json'))
    parser.add_argument('--derived', type=Path, help='setup tables from tools/test-patch')
    parser.add_argument('--current', type=Path, help='setup movie for content pack atlases')
    args = parser.parse_args()
    build(args.output, args.originals, args.tools, args.derived, args.current, args.menu)
