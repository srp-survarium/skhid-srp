"""Social pages for the original lobby's stage and control timelines."""
from dataclasses import replace

import clan


def assemble(original, art, controls, window, layout, page_names, page, plate, surfaces):
    # The current ranking controller adds the extra column itself. Its two
    # row renderers still use the same positions and fields as the original.
    for name in ('SrvRankingRenderer', 'SrvRankingRendererPlayer'):
        window(name, [art(part) for part in original(name).values()])
    players = original('SrvPlayerRanking')
    live = controls('SrvPlayerRanking')
    window('SrvPlayerRanking', [
        art(players[1]), art(players['btn_close'], 'btnClose').scaled(1, 1, left=771, top=7),
        art(original('SrvQuestWindow')['label'], 'txLabel').scaled(1, 1, left=229, top=8), art(players[5]),
        live['tabBar'], live['btnClanRank'], players['playerPlace'], art(players['btn_close2'], 'btnClose2'),
        *(art(players[k]) for k in ('txPlace', 'txNickname', 'txRanking')), live['list'],
        *(art(players[k]) for k in ('txPlace2', 'txRanking2', 'txClan2'))])

    def field(part):
        return replace(part, cid=page(page_names['TextInputFriendName']))

    # Keep search, filters and list callbacks together in the narrow friends tray.
    old = original('SrvFriendsMenu')
    friends = controls('SrvFriendsMenuReskin')
    friends['btn_close'] = art(old['btn_close'])
    friends['text_inpput'] = field(friends['text_inpput']).scaled(174 / 266, 1, left=6, top=6)
    window('SrvFriendsMenu', [friends.pop('btnSettings'), art(old[1]), *friends.values()])

    # The squad's + opens its own player search, separate from Friends.
    # Retain the live online filter, keyboard input and results in the
    # original 279 px squad tray. Its bottom action row is no longer needed.
    search = controls('SrvPlayerSearchComponentSQ')
    tray = original('lobby_menu_fla.frinds_list_search_clip_94')
    search['textInput'] = field(search['textInput']).scaled(199 / 266, 1, left=6, top=7)
    search['btnClose'] = art(tray['btn_close'], 'btnClose').scaled(1, 1, left=237, top=3)
    layout('SrvPlayerSearchComponentSQ', [art(tray[1]).scaled(1, 324 / 369), *search.values()])

    # Buttons in the compact invitation row retain their 0.21 hit area
    # and label bounds. The row also has a distinct hover and down state.
    surfaces[page_names['SvButton2SmallFr']] = {
        (frame, 1): art(original('SvButton2Small', frame)[1]) for frame in (1, 5, 9, 13)}

    # Inspecting a player is the read-only counterpart of the left kit pane.
    profile = controls('SrvBasePlayerProfile')
    layout('SrvBasePlayerProfile', [
        replace(plate, name='').scaled(1, 827 / 902, top=-15), profile['profileItems']])
    inspection = controls('SrvMessagePlayerProfile')
    layout('SrvMessagePlayerProfile', [
        inspection['playerProfile'], inspection['textFieldLabel'], inspection['textFieldNickname'],
        art(players['btn_close'], 'btnClose').scaled(1, 1, left=540, top=5),
        art(original('SrvCharWindow')['btn_cancel'], 'btnAccept').scaled(1, 1, left=232, top=784)])

    # The paperdoll tooltip's dark inset, including its registration offset.
    # Its sides stay plain even on the full-height member list.
    inset = art(original('SrvInventoryTipRenderer')['background'], '')

    def well(x, y, w, h):
        return inset.scaled(w / 178, h / 503, left=x - 8.5 * w / 178, top=y - 14.5 * h / 503)

    sheet = replace(plate, name='').scaled(1, 1, top=-16)
    clan.assemble(original, art, controls, layout, sheet, field, well, page_names, surfaces)
    management = controls('ManageClanWindow')
    management['textFieldClan'] = management['textFieldClan'].scaled(1, 1, left=20, top=92)
    layout('ManageClanWindow', [sheet, well(111, 149, 460, 97), *management.values()])
    surfaces[page_names['SrvButtonTab']] = {
        (1, 1): art(original('SvrToggleButtonBig')[1]).scaled(187 / 137, 50 / 37),
        (1, 3): None,
        (21, 1): art(original('SvrToggleButtonBig', 9)[1]).scaled(187 / 137, 50 / 37),
        (41, 1): art(original('SvrToggleButtonBig', 23)[1]).scaled(187 / 137, 50 / 37)}
    members = 'panel_clan_fla.clanManagePanel_36'
    layout(members, [well(0, 62, 570, 532), *controls(members).values()])
    ranks = 'panel_clan_fla.clanSettingspanel_41'
    settings = controls(ranks)
    for key, part in settings.items():
        if key.startswith('checkBox'):
            settings[key] = part.scaled(1, 1, left=257, top=88 + 48 * [
                'checkBoxInviteRight', 'checkBoxKickRight', 'checkBoxChangeRankRight',
                'checkBoxDailyMessageRight', 'checkBoxBattleCommanderRight'].index(key))
    layout(ranks, [well(2, 18, 236, 609), well(240, 18, 328, 609), *settings.values()])

    surfaces[page_names['SrvButtonSkinnedCl']] = surfaces[page_names['SrvButtonSkinned']]
    surfaces[page_names['CheckBoxSharedCl']] = surfaces[page_names['CheckBoxShared']]
    surfaces[page_names['SrvButtonPay']] = {
        (frame, 1): art(original('EqButtonBig', old)[1]).scaled(146 / 128, 32 / 34)
        for frame, old in [(1, 1), (11, 5), (21, 9), (31, 13)]}
