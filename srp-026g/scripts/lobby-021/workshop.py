"""Equipment modification windows in the original lobby's dialog style."""
from dataclasses import replace


def assemble(original, art, controls, layout, page_names, surfaces, visit, home_names):
    # The donor and result are live drag slots. Match the inventory's item
    # surface without replacing the state machine or its authored hit areas.
    slot = surfaces[page_names['SrvPDRenderer']]
    surfaces[page_names['SrvBasePDRenderer']] = {
        (1, 1): slot[1, 1], (11, 1): slot[11, 3], (21, 1): slot[21, 1],
        (41, 2): slot[41, 1], (81, 1): slot[81, 1], (81, 2): slot[81, 2]}

    def action(part, symbol, left, top):
        return replace(part, cid=visit(home_names[symbol])).scaled(1, 1, left=left, top=top)

    # ItemControlPanel reads the row span and first gap once, then divides
    # that span evenly among the visible actions. The original brass buttons
    # are 120 wide. Buy and Sell share the final column (Sell is 118 wide).
    row = controls('InventoryItemController')
    for key, x in [('btn_item_craft', 7), ('btn_item_reroll', 132), ('btn_item_upgrade', 257),
                   ('btn_item_buy', 449), ('btn_item_sell', 451), ('btn_show_l', 148),
                   ('btn_show_r', 292), ('btnSellBig', 164), ('btn_show_use', 9),
                   ('btnAccept', 134), ('btnCancel', 447)]:
        secondary = key in ('btn_item_sell', 'btn_show_r', 'btnCancel')
        row[key] = action(row[key], 'SvButton2' if secondary else 'SvButton1', x, 10)
    layout('InventoryItemController', row.values())

    # Keep the live quantity control and its editable value. The later
    # stepper is wider to accommodate the equals sign before the price.
    surfaces[page_names['OptionStepperBtn']] = {
        (1, 2): art(original('OptionStepperBtn')[2]).scaled(210 / 189, 1),
        **{(f, 3): art(original('OptionStepperBtn', f)['textField']) for f in (1, 21)}}

    # WorkshopPaper sizes itself when a choice or result changes the dialog.
    for name in ('SrvMessageRerollItemSkinned', 'SrvMessageCraftItemSkinned'):
        parts = controls(name)
        del parts['background']
        parts['btnAccept'] = action(parts['btnAccept'], 'SvButton1', 90, 349)
        parts['btnCancel'] = action(parts['btnCancel'], 'SvButton2', 234, 349)
        parts['btnClose'] = action(parts['btnClose'], 'ButtonCloseWindow2', 414, 3)
        front = []
        if name == 'SrvMessageRerollItemSkinned':
            # The reroll renderer is the inner item, without its slot.
            front.append(art(original('SrvInventoryItem')[1]).scaled(1, 1, left=10, top=42))
        layout(name, [*front, *parts.values()])

    tray = 'panel_fla.modifiersContainer_13'
    parts = controls(tray)
    del parts['background']
    parts['btnCancel'] = action(parts['btnCancel'], 'SvButton1', 51, 522)
    # The same small arrow turns the original quantity stepper and the
    # two pages of this tray. Its live control keeps the larger hit area.
    surfaces[page_names['OptionStepper_Arrow']] = {
        (frame, 2): art(original('OptionStepper_Arrow', frame)[2])
        for frame in (1, 11, 21)}
    layout(tray, parts.values())
