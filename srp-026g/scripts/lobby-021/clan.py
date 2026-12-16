"""Clan registration on the 0.21 inventory sheet and its fixed metal strip."""
from dataclasses import replace


def assemble(original, art, controls, layout, sheet, field, well, page_names, surfaces):
    outer = controls('SrvClanWindow')
    close = original('SrvInventoryList')['btn_close']
    outer['btnClose'] = art(close, 'btnClose').scaled(1, 1, left=535, top=7)
    layout('SrvClanWindow', outer.values())

    # Use the same input and list controls for the founder and manager.
    search = controls('SrvPlayerSearchComponentClan')
    search['textInput'] = field(search['textInput'])
    layout('SrvPlayerSearchComponentClan', search.values())

    form = controls('CreateClanWindow')
    ranking = original('SrvPlayerRanking')
    journal = original('SrvQuestItemRenderer')
    buttons = original('SrvCharWindow')
    primary, secondary = buttons['btn_set'], buttons['btn_cancel']
    wide = original('SrvPlayerProfile')['btn_show_ammo']
    silver = original('ammo_container')['money_icon']

    def at(key, x, y, source=None, sx=1, sy=1):
        part = art(source, key) if source else form[key]
        return part.scaled(sx, sy, left=x, top=y)

    def entry(key, x, w):
        return field(form[key]).scaled(w / 266, 34 / 28, left=x, top=70)

    # The metal strip spans y=125..199. Keep the two identity fields
    # completely above it. Reservation and contribution share this strip.
    layout('CreateClanWindow', [
        replace(sheet, name='sheet'), replace(sheet, name='lowerEdge'),
        at('textFieldLabel', 110, 6, original('SrvQuestWindow')['label']),
        at('textFieldClanName', 23, 46, ranking['txNickname']),
        at('textFieldAbbreviation', 319, 46, ranking['txNickname']),
        entry('textInputClanName', 24, 278), entry('textInputClanAbbreviation', 320, 236),
        at('textFieldAbbreviationInfo', 320, 102, ranking['txNickname']),
        at('loadingIndicator', 286, 84, sx=.26, sy=.26),
        at('loadingIndicatorAbb', 540, 84, sx=.26, sy=.26),
        at('btnReserveClanName', 106, 142, wide),
        at('textFieldRegister', 20, 138, ranking['txNickname']),
        at('textFieldCostValue', 152, 149, ranking['txNickname']),
        at('moneyIcon', 125, 152, silver, .64, .64),
        at('payRegistrationStepper', 318, 147),
        at('moneyIcon2', 325, 154, silver, .64, .64),
        at('btnPayRegistration', 436, 145, primary),
        at('textFieldInfo1', 22, 214, journal['labelTextField']),
        at('textFieldInfo2', 23, 250, journal['textField']),
        at('notice', 23, 205, journal['textField']),
        replace(well(20, 388, 540, 448), name='roster'),
        at('clanInvitesList', 25, 394, sx=530 / 128, sy=434 / 128),
        at('textFieldStatus', 23, 344, ranking['txNickname']),
        at('searchComponent', 205, 334),
        at('btnInvitePlayer', 436, 339, primary),
        at('btnAccept', 48, 852, primary, 235 / 120),
        at('btnCancel', 297, 852, secondary, 235 / 118),
        at('btnLeave', 172, 852, secondary, 236 / 118),
        # Legacy state and validation fields are driven by shared callbacks.
        *(form[name] for name in ('lockArea', 'textFieldBrackets', 'textFieldBrackets2',
                                  'textFieldPaid', 'warningContainer', 'warningContainerAbb')),
    ])

    # Rows retain the game's cancel event and status data. The original
    # ranking header and list fields carry the embedded 0.21 typefaces.
    surfaces[page_names['SrvClanInviteRenderer']] = {
        (1, 1): at('textField', 32, 5, ranking['txNickname']),
        (1, 2): at('textFieldStatus', 310, 5, ranking['txNickname']),
        (1, 3): at('btnCancel', 1, 2, close, .72, .72),
    }
