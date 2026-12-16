"""Mount the current report data and actions on the 0.21 results sheet."""
from dataclasses import replace


def assemble(original, art, controls, layout, visit, home_names):
    sheet = original('SrvVictoryScreen')
    report = controls('SrvVictoryScreenReskin')
    # The first three placements are the original lower sheet, illuminated
    # rewards rail and six-frame outcome banner. The two score reels have
    # frames for 0..10. Reuse their digits for larger scores too.
    parts = [art(sheet[key]) for key in ('backImage', 'victory_background', 'ds')]
    for side in (1, 2):
        reel = sheet[f'team{side}_ponts']
        parts.append(art(reel))
        parts.extend(art(reel, f'points{side}_{i}') for i in range(1, 5))
    medal = original('lobby_menu_fla.VictoryTittleVs_311')['icon']
    parts.extend(art(medal, f'medal{i}') for i in range(4))

    def place(name, x, y, symbol=None):
        part = report[name]
        if symbol:
            part = replace(part, cid=visit(home_names[symbol]))
        return part.scaled(1, 1, left=x, top=y)

    # Discard the disabled social actions, their baked-in icons and the
    # premium control. Keep the two interactive drops and both live lists.
    parts.extend([
        place('victoryPlate', 494, 22), place('best_players_container', 84, 208),
        place('score_container', 0, 144), place('players_list', 23, 366),
        place('txAlly', 40, 327), place('txEnemy', 337, 327),
        place('iconsTeam1', 170, 331), place('iconsTeam2', 467, 331),
        place('totalScore', 628, 327),
        place('droppedItem', 95, 704), place('treasureItem', 769, 704),
        place('dropChanceLabel', 210, 705), place('dropChanceValueLabel', 210, 738),
        place('noDroppedItemDescr', 50, 704), place('treasureTextfield', 870, 699),
        place('searchIcon', 796, 731), place('treasureCount', 1118, 719),
        place('spriteTreasure', 1128, 690), report['progressIndicator'].scaled(.465, .465, left=805, top=742),
        report['hintChanceArea'].scaled(21, 8, left=209, top=702),
        place('buyTreasureMaps', 871, 752, 'SvButton2'),
        report['syncImage'].scaled(1221 / 1199, 843 / 730),
        place('btn_close', 542, 752, 'SvButton1'),
    ])
    layout('SrvVictoryScreenReskin', parts)
