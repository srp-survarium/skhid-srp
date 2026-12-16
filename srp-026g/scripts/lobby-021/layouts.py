"""One-frame 0.21d layouts with the display objects the current client drives."""
from dataclasses import dataclass, replace
import struct

import character
import chat
import social
import workshop
import results
import references as ref
import swf


@dataclass(frozen=True)
class Placement:
    cid: int
    matrix: bytes
    name: str
    effects: int = 0
    tail: bytes = b''

    def scaled(self, x, y, *, left=0, top=0):
        # MATRIX stores scale as 16.16 fixed point and translation in twips.
        sx, sy = round(x * 65536), round(y * 65536)
        n = swf._width(sx, sy)
        bits = swf._Bits().unsigned(1, 1).unsigned(n, 5).signed(sx, n).signed(sy, n)
        tx, ty = round(left * 20), round(top * 20)
        n = swf._width(tx, ty) if tx or ty else 0
        bits.unsigned(0, 1).unsigned(n, 5).signed(tx, n).signed(ty, n)
        return replace(self, matrix=bits.bytes())

    def tag(self, depth, move=0):
        flags = 6 | move | (32 if self.name else 0)
        name = self.name.encode() + b'\0' if self.name else b''
        if self.effects:
            head = struct.pack('<BBHH', flags, self.effects, depth, self.cid)
            return swf.tag(ref.PLACE3, head + self.matrix + name + self.tail)
        return swf.tag(ref.PLACE2, struct.pack('<BHH', flags, depth, self.cid) + self.matrix + name)


def children(raw, names, frame=1):
    """Index placements introduced on this frame by instance name or depth."""
    result = {}
    current = 1
    for kind, tag in swf.tags_of(swf.payload(raw)[4:]):
        if kind == 1:
            if current == frame:
                break
            current += 1
        if current != frame or kind not in (ref.PLACE2, ref.PLACE3):
            continue
        body = swf.payload(tag)
        at, cls, span = ref._place(kind, body)
        depth, = struct.unpack_from('<H', body, 1 + (kind == ref.PLACE3))
        if at is None and not cls:  # an update to an earlier placement
            continue
        if at is None:
            cid = names[body[slice(*cls)].decode()]
            pos = cls[1] + 1
        else:
            cid, = struct.unpack_from('<H', body, at)
            pos = at + 2
        name = body[slice(*span)].decode() if span else ''
        matrix = body[pos:ref._matrix_end(body, pos)] if body[0] & 4 else b'\0'
        # Keep the original shadow filters and blend modes when an instance
        # moves. Its parent owns the depth and any clipping, not this placement.
        effects = body[1] & 3 if kind == ref.PLACE3 else 0
        tail = b''
        if effects:
            pos += len(matrix) if body[0] & 4 else 0
            if body[0] & 8:
                pos = ref._cxform_end(body, pos, alpha=True)
            if body[0] & 16:
                pos += 2
            if span:
                pos = span[1] + 1
            if body[0] & 64:
                pos += 2
            tail = body[pos:]
        result[name or depth] = Placement(cid, matrix, name, effects, tail)
    return result


def assemble(definitions, home_names, visit, pages, page_names, page):
    modern = {struct.unpack_from('<H', swf.payload(raw))[0]: raw for k, raw in pages if k == ref.SPRITE}
    frames = {}

    def original(name, frame=1):
        return children(definitions[home_names[name]][1], home_names, frame)

    def controls(name):
        parts = children(modern[page_names[name]], page_names)
        return {key: replace(item, cid=page(item.cid)) for key, item in parts.items() if item.name}

    def art(part, name=None):
        return replace(part, cid=visit(part.cid), name=part.name if name is None else name)

    def layout(name, parts):
        # Keep the exported class and all references to it, including timeline instances.
        cid = page_names[name]
        data = b''.join(item.tag(depth) for depth, item in enumerate(parts, 1))
        frames[cid] = struct.pack('<HH', cid, 1) + data + swf.tag(1, b'') + swf.tag(0, b'')

    squad = original('SrvSquadList')
    controls_sq = controls('SrvSquadPanel')
    controls_sq['background'] = art(squad['background'])
    controls_sq['textFieldLabel'] = art(squad['textFieldLabel'])
    # The short Squad title shares the metal of the player strip above it.
    # The portrait strip has a 12 px bevel at this scale. Crop that
    # overhang against the left edge so it meets the squad tray at x=4.
    heading = art(original('LC_1')[1]).scaled(111 / 447, 36 / 98, left=-9)
    layout('SrvSquadPanel', [controls_sq.pop('background'), heading, *controls_sq.values()])

    # These symbols belong to the original movie. Bind the current
    # callbacks to them, borrowing only controls the account still needs.
    native = {}

    def window(name, parts):
        cid = home_names[name]
        data = b''.join(item.tag(depth) for depth, item in enumerate(parts, 1))
        native[cid] = swf.tag(ref.SPRITE, struct.pack('<HH', cid, 1) + data + swf.tag(1, b'') + swf.tag(0, b''))

    doll = original('SrvPaperDoll')
    slots = controls('SrvPlayerPaperDoll')
    window('SrvPaperDoll', [art(doll[1]).scaled(1, 902 / 880), *(replace(slot, cid=slots[key].cid)
                                          for key, slot in doll.items() if key in slots)])
    profile = original('SrvPlayerProfile')
    kit = controls('SrvLocalPlayerProfile')
    # A continuous inset on the original outfit's lower strip. It sits below
    # the indicators so showing a tooltip never steals a pointer event.
    stat_well = art(original('SrvInventoryTabButton')[1])
    window('SrvPlayerProfile', [
        profile['profileItems'],
        art(original('SrvQuestWindow')['label'], 'labelText').scaled(1, 1, left=110, top=7),
        art(profile['btn_show_ammo'], 'btnShowAmmo'),
        stat_well.scaled(558 / 260, 38 / 46, left=11, top=810),
        kit['playerWeight'].scaled(1, 1, left=410, top=813),
        kit['checkbox_autorepair'], kit['checkbox_autobuy'],
        kit['ammoContainer'].scaled(1, 1, left=5, top=238)])

    inv = original('SrvInventoryList')
    plate = art(inv['background'])
    bag = controls('SrvInventoryReskin')
    # Keep one original lamp below each of the five live categories.
    rail = 'lobby_menu_fla.inventory_diod_back_169'
    lamp = art(original(rail)[1])
    window(rail, [lamp.scaled(114 / 95, 1, left=i * 114 + 1) for i in range(5)])
    window('SrvInventoryList', [
        plate, inv[17].scaled(1, 1, left=6, top=46), art(inv[82]).scaled(1, 1, top=-16),
        art(inv['btn_close'], 'btnClose'), bag['label'], bag['itemsTileList'], bag['scrollBar'],
        art(inv['diod_light']), bag['inventoryTabPage'],
        bag['checkbox_all_traders'], bag['sellersTabPage'],
        *(lamp.scaled(1, .6, left=6 + i * 95, top=124) for i in range(6)),
        art(inv['diod_light'], 'sellerLight').scaled(.6, .6),
        bag['optionControl'], bag['black_gradient'],
        bag['itemControlPanel'], bag['checkboxCompareItems'].scaled(1, 1, left=17, top=870), bag['bundleList'],
        bag['textField'], bag['sortTab']])

    # Replace the empty Squad invitation and the normal/empty slot art.
    # Preserve the renderers' other animation, labels and drag targets.
    surfaces = {page_names['SrvSquadSideRenderer']: {(81, 3): art(original('SrvSquadListRenderer', 81)[2])}}
    def inside(part, frame=1):
        return children(definitions[part.cid][1], home_names, frame)

    # Occupied and vacant slots use different frames of the 0.21 background.
    empty = inside(original('PaperDollSlotMain')['background'], 2)
    normal = art(original('SrvInventoryItem')[1])
    over = art(original('SrvInventoryItem', 11)[1])
    down = art(original('SrvInventoryItem', 21)[1])
    surfaces[page_names['SrvPDRenderer']] = {
        (1, 1): normal, (11, 1): normal, (11, 3): over, (21, 1): down,
        (41, 1): over, (81, 1): art(empty[1]), (81, 2): art(empty['type_textField'], 'textFieldLabel'),
        (101, 1): down, (121, 1): over}
    surfaces[page_names['SrvInvRenderer']] = {
        (1, 1): normal, (11, 1): over, (21, 1): down, (41, 2): art(original('SrvInventoryItem', 30)[1])}
    pocket = original('PaperDollSlotQuick')
    quick = art(pocket[1])
    highlight = art(original('PaperDollSlotQuick', 21)[1])
    artifact = inside(original('PaperDollSlotQuick')['_artifact'])
    surfaces[page_names['SrvPDQSlotRenderer']] = {
        (1, 1): quick, (1, 4): controls('SrvPDQSlotRenderer')['itemRenderer'].scaled(1, 1),
        (11, 1): highlight, (21, 1): quick, (41, 1): highlight,
        (81, 1): quick, (81, 3): art(artifact['type_textField'], 'textFieldLabel'),
        # The empty artifact state owns its own teal liner. Preserve the
        # shared text and quick-slot key while replacing the plate beneath.
        (91, 2): highlight, (121, 1): art(artifact[1]), (161, 1): quick, (171, 2): highlight}
    ammo = art(original('PaperDollSlotAmmo')[1])
    surfaces[page_names['SrvBasePDRendererAmmo']] = {(1, 1): ammo, (81, 1): ammo}

    # The 0.21 pocket is 105 x 76. Its count and recessed bar are on the
    # slot itself, with no second inset on the current slider component.
    live = controls('SrvItemQuickSlotRenderer')
    window('PaperDollSlotQuick', [
        art(pocket[2]), live['iconRenderer'].scaled(1.05, .57, top=3),
        live['slider'].scaled(1, 1, top=62), art(pocket['txtCount'], 'textCount')])

    # Work from the two native templates. The portrait of an item fits
    # between the caption and the bottom row for stars, prices and markers.
    for source, renderer in [('PaperDollSlotMain', 'SrvItemRendererFull'),
                             ('SrvInventoryItem', 'SrvItemRendererInv')]:
        template = original(source)
        live = controls(renderer)
        parts = [live['bundleBackground'], live['iconRenderer'].scaled(1.70, .80, left=4, top=24),
                 replace(live['sellerIcon'], matrix=template['manufacturer_icon'].matrix),
                 live['textName'].scaled(1, 1, left=4, top=5),
                 art(template['modifierRank']), live['paintedIcon'], live['textFieldInfo'],
                 live['textLevel'], live['brokenIcon'], live['damageIndicator']]
        if source == 'SrvInventoryItem':
            parts += [live['labelCost'].scaled(1, 1, left=79, top=99),
                      live['textFieldCount'].scaled(1, 1, left=130, top=101),
                      live['equippedSprite'], live['equippedBorder']]
        window(source, parts)
    # FixedText measures the transparent hit area before fitting long names.
    name_box = children(modern[page_names['TextItemName']], page_names)[1]
    surfaces[page_names['TextItemName']] = {
        (1, 1): replace(name_box, cid=page(name_box.cid)).scaled(15, 2.3),
        (1, 2): art(original('SrvInventoryItem')['textField']).scaled(1, 1)}
    weight = controls('panel_fla.WeightContainer_44')
    for key, source in [('textFieldLabel', 'tx_weight_label'), ('textFieldValue', 'tx_weight')]:
        weight[key] = replace(art(profile[source], key), matrix=weight[key].matrix)
    layout('panel_fla.WeightContainer_44', weight.values())
    # Preserve the state transitions and click targets. The original metal
    # buttons have four skins, each starting on its own keyframe.
    def button(frame, width, height):
        return art(original('EqButtonBig', frame)[1]).scaled(width / 128, height / 34)

    for name in ('SrvButtonSkinned', 'SrvButtonSkinnedSk'):
        surfaces[page_names[name]] = {(frame, 1): button(old, 123, 34)
                                      for frame, old in [(1, 1), (11, 5), (21, 9), (31, 13)]}
    surfaces[page_names['CheckBoxShared']] = {
        (frame, 3): art(original('CheckBoxSkinned', frame)[3]).scaled(.9, .9)
        for frame in (1, 31, 41, 71)}
    surfaces[page_names['BtnRenameProfile']] = {(1, 2): art(original('NameEditButton')[2]).scaled(.85, .85)}

    # Give all six seller marks a full-sized face and the same three
    # metal states as a kit. No glass from the newer horizontal tab bar.
    def toggle(frame, width=184, height=35):
        return art(original('SvrToggleButtonBig', frame)[1]).scaled(width / 137, height / 37)

    seller_icon = controls('SrvSellerTabIL')['icon'].scaled(1, 1, left=29.5, top=6)
    surfaces[page_names['SrvSellerTabIL']] = {
        # CLIK measures the original symbol before the first draw. Keep the
        # emblem inside its face from frame one so the hit area stays 95 px.
        (1, 3): seller_icon, (41, 2): seller_icon, (71, 3): seller_icon,
        (1, 1): toggle(1, 95, 42), (1, 2): None, (21, 1): toggle(9, 95, 42),
        (31, 1): toggle(1, 95, 42), (41, 1): toggle(23, 95, 42),
        (71, 1): toggle(1, 95, 42), (71, 2): None}
    surfaces[page_names['SrvPlayerProfileTab']] = {
        (1, 1): toggle(1), (1, 2): None, (21, 1): toggle(9), (41, 1): toggle(23)}
    # The hit area gets a large transform on disabled frames. Keep that
    # transform on its transparent shape, never on a metal button face.
    filters = page_names['FilterItemCatRendererIL']
    hit = children(modern[filters], page_names)[1]
    surfaces[filters] = {(41, 1): replace(hit, cid=page(hit.cid))}

    # Attached tabs keep their own surface. The selected half has the top
    # menu's ember texture and the same type as its six navigation buttons.
    # The top buttons glow against the scene. The attached tabs already
    # have a solid face, so take their type without that heavy glow.
    caption = replace(art(original('WindowTabToggleButton')['textField']), effects=0, tail=b'')
    caption = caption.scaled(1, 1, left=7, top=10)
    tab_skin = {(1, 1): art(original('SrvInventoryTabButton')[1]).scaled(185 / 260, 1),
                (1, 2): caption, (61, 2): caption,
                (61, 1): art(original('PlayButton')[1]).scaled(185 / 175, 46 / 71)}
    # Factions uses the wide 0.21 journal, its reputation cards and full
    # illustration column. The live lists supply the current account data.
    journal = original('SrvQuestWindow')
    live = controls('SrvQuestWindowSkinned')
    window('SrvQuestWindow', [
        art(journal[1]), art(journal['label']), art(journal['btn_close'], 'btnClose'),
        replace(live['questsContent'], matrix=journal['questsContent'].matrix),
        live['buttonsBack'].scaled(.001, .001),
        live['noFactionSelected'].scaled(1, 1, left=323, top=64),
        live['factionDescription'].scaled(1, 1, left=323, top=64),
        replace(live['btnJoin'], cid=visit(home_names['SvButton1'])),
        live['btnInfo'], live['btnShop']])
    # The journal's right leaf is also the faction history. Keep just the
    # faction illustrations and callbacks, with the original title and paper.
    # The mission card has an integral reward divider. History and the
    # chooser instead sit on one uninterrupted sheet, like the clan roster.
    paper = art(original('SrvInventoryTipRenderer')['background'], '')
    sheet = paper.scaled(910 / 178, 634 / 503, left=-43.5, top=-18.3)
    history = controls('FactionDescriptionQs')
    layout('FactionDescriptionQs', [
        sheet,
        history['factionLabelBack'].scaled(.86, .86, left=214, top=4),
        history['factionDescriptionBack'].scaled(.92, .92, left=205, top=340),
        art(journal['label'], 'factionLabel').scaled(1, 1, left=275, top=119),
        history['textField'].scaled(1, 1, left=76, top=313)])
    chooser = controls('NoFactionSelectedQS')
    layout('NoFactionSelectedQS', [
        sheet, chooser['textField'].scaled(1, 1, left=177, top=62),
        chooser['factionLabelBack'].scaled(.77, .77, left=18, top=168),
        chooser['factionLabelBack2'].scaled(.77, .77, left=462, top=168),
        art(journal['label'], 'factionLabel').scaled(1, 1, left=52, top=271),
        art(journal['label'], 'factionLabel2').scaled(1, 1, left=495, top=271),
        chooser['button1'].scaled(43, 33, left=18, top=158),
        chooser['button2'].scaled(43, 33, left=462, top=158)])
    rep = original('SrvReputationRenderer')
    tab = controls('SrvQuestFactionTab')
    window('SrvReputationRenderer', [
        art(rep[2]), art(rep[5]), art(rep[13]), art(rep['faction_icon'], 'icon'),
        art(rep['factionName']), art(rep['factionStatus']),
        replace(tab['progressIndicator'], cid=visit(home_names['TopPanelPlayerProgress'])).scaled(
            1.17, 1, left=103, top=71),
        tab['selectedIcon'].scaled(1, 1, left=6, top=8)])
    old = original('SrvQuestItemRenderer')
    row = controls('SrvQuestItemRenderer')
    # The list measures the row by this sprite. Give it the original
    # artwork with a separate height for objectives with multiple tasks.
    back = children(modern[page_names['SrvQuestItemRenderer']], page_names)['background'].cid
    frames[back] = struct.pack('<HH', back, 1) + art(old[1]).tag(1) + swf.tag(1, b'') + swf.tag(0, b'')
    window('SrvQuestItemRenderer', [
        row['background'], *(art(old[k]) for k in ('labelTextField', 'textField', 'timeTextField',
                                                     'rewardField', 'idTextField')),
        art(old['quest_icon'], 'questIcon'), row['factionIcon'].scaled(.19, .19, left=124, top=26),
        *(replace(row[k], matrix=old[k].matrix) for k in ('taskList', 'rewardBar')),
        row['rewardsHint'].scaled(74, 2.7, left=150, top=171)])

    # One well behind the entire search string and its magnifier.
    layout('TextInputFriendName', [art(original('TextInputFriendName')[2], 'well'),
                                   controls('TextInputFriendName')['textField']])
    layout('MessageSmallBackground', [art(original('MessageSmallBackground')[1]).scaled(288 / 226, 170 / 207)])
    panel = Placement(visit(home_names['MessageSmallBackground']), b'\0', '')
    # The original sliding magazine drawer has one footer and a mask.
    # Magazine counts apply immediately. The loadout already shows weight.
    drawer = original('ammo_container')
    magazine = controls('SrvPDAmmoContainer')
    magazine['btn_apply'] = art(drawer['btn_apply']).scaled(1, 1, left=148, top=508)
    magazine['btn_cancel'] = art(drawer['btn_cancel']).scaled(1, 1, left=293, top=508)
    window('ammo_container', [art(drawer[3]).scaled(567 / 582, 571 / 552), *magazine.values()])
    # 0.21 brass magazines in the normal and animated hover states.
    cells = {(f, 1): art(original('ItemRoundCell', f)[1]) for f in range(1, 5)}
    cells[5, 1] = art(original('ItemRoundCell', 2)[1])
    cells[5, 3] = art(original('ItemRoundCell', 3)[1])
    surfaces[page_names['ItemRoundCell']] = cells
    # Keep the equipped item's 178×128 plate and icon at native size. The
    # card's hover target ends above the live row of magazine positions.
    cell = controls('SrvAmmoElement')
    surfaces[page_names['SrvAmmoElement']] = {
        (1, 1): None, (2, 1): normal,
        (1, 5): cell['weaponSlot'].scaled(1.70, .80, left=4, top=5),
        (1, 35): cell['ammoHintArea'].scaled(17, 8, left=4, top=5)}

    character.assemble(original, art, controls, layout, page_names, surfaces, toggle)

    rename = controls('SrvMessageEnterName')
    rename['textInput'] = replace(rename['textInput'], cid=page(page_names['TextInputFriendName']))
    layout('SrvMessageEnterName', [panel.scaled(260 / 226, 120 / 207), *rename.values()])
    parts = controls('InventoryItemHint')
    parts['background'] = art(original('SrvInventoryTipRenderer')['background']).scaled(250 / 178, 453 / 503)
    layout('InventoryItemHint', parts.values())
    results.assemble(original, art, controls, layout, visit, home_names)
    workshop.assemble(original, art, controls, layout, page_names, surfaces, visit, home_names)
    social.assemble(original, art, controls, window, layout, page_names, page, plate, surfaces)
    window('SrvChatTab', chat.tab(original('SrvChatTab'), controls('SrvChatTab'), art))
    return frames, surfaces, plate.cid, native, tab_skin
