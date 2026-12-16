"""Character, using the original perk frame, loadout gauges and skill actions."""
from dataclasses import replace


def assemble(original, art, controls, layout, page_names, surfaces, toggle):
    tree = controls('SrvCharWindow')
    character = original('SrvCharWindow')
    inventory = original('SrvInventoryList')
    tree['label'] = art(original('SrvQuestWindow')['label']).scaled(1, 1, left=110, top=7)
    tree['btnClose'] = art(inventory['btn_close'], 'btnClose').scaled(1, 1, left=535, top=7)
    tree['btn_set'] = art(character['btn_set']).scaled(1, 1, left=166, top=858)
    tree['btn_cancel'] = art(character['btn_cancel']).scaled(1, 1, left=294, top=858)
    tree['btn_reroll'] = art(character['btn_cancel'], 'btn_reroll').scaled(1, 1, left=232, top=858)
    del tree['buttonsBack']
    plate = art(inventory['background'], '').scaled(1, 1, top=-16)
    points = art(original('SrvInventoryTabButton')[1]).scaled(572 / 260, 35 / 46, left=4, top=106)
    layout('SrvCharWindow', [plate, points, *tree.values()])
    surfaces[page_names['SkillBranchTabCh']] = {
        (1, 1): toggle(1, 187, 52), (1, 5): None,
        (21, 1): toggle(9, 187, 52), (41, 1): toggle(23, 187, 52)}

    # Tier costs and even the number of tiers vary by branch. Attach only
    # the row labels here. The indicator adds one pip per required point.
    skill = controls('SrvSkillRendererCh')
    gauge = original('LabeledDiffIndicatorValues')
    layout('TopPanelPlayerProgressCh', [
        replace(skill['textFieldLevel'], name=f'tier{row}').scaled(1, 1, top=row * 129)
        for row in range(5)])

    # A pip uses the same inset and metal fill as the loadout indicators.
    layout('SkillProgressIcon', [art(gauge[1]).scaled(14 / 171, 1),
                                 art(gauge['mc_value']).scaled(12 / 52, 1, left=1, top=1)])

    # The 0.21 perk has a square 71 px frame. Keep the current skill art
    # and rank/lock events, including the red lock when a refund is refused.
    frame = 'lobby_menu_fla.bra_borderline_perk_366'
    item = original('SrvInventoryItem')
    skill['iconContainer'] = skill['iconContainer'].scaled(69 / 77, 69 / 77, left=6, top=-5)
    skill['skillProgressIndicator'] = skill['skillProgressIndicator'].scaled(1, 1, left=41, top=69)
    skill['textFieldLabel'] = art(item['textField'], 'textFieldLabel').scaled(1, 1, left=-15, top=79)
    skill['textFieldLevel'] = skill['textFieldLevel'].scaled(1, 1, left=-18, top=-9)
    skill['lockSprite'] = art(item['lock_mc'], 'lockSprite').scaled(1, 1, left=80, top=-4)
    skill['lockSpriteRed'] = skill['lockSpriteRed'].scaled(1, 1, left=5, top=-6)
    layout('SkillLockSpriteRed', [art(original(frame, 4)[1]),
                                  art(item['lock_mc']).scaled(1.5, 1.5, left=28, top=25)])
    layout('SrvSkillRendererCh', [
        skill.pop('iconContainer'), art(original(frame)[1]).scaled(1, 1, left=5, top=-6), *skill.values()])

    tip = controls('SrvPerkTipRenderer')
    tip['background'] = art(original('PerkTipRenderer')['background'])
    layout('SrvPerkTipRenderer', tip.values())
