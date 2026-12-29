"""What the site does not show of the released game: the guns players can come by nowhere, and the rounds that only those fire.

Such a gun is in the game data, but it is not finished: no shop sells it and no match drops it. The rule is the server's, which deals none
in any mode either: `obtainable` in srp-026g/crates/survarium/src/v026g/roulette.rs (the shop's part is `prices::sellers_of_with`, for
guns). Change both together. An item to hide is `not_sold` in scripts/content-edit/shop.tsv with a `drop_weight` of 0; giving it either
brings it to the site with the next build.

Used by the calculator's data (damage-calc/gen_calc_data.py), the items' icons (damage-calc/assets/tools/build_icons.py) and the wiki's
(wiki/build_icons.py).

    hidden = read(json_dir)      # {items_dict cfg_name}, of the configs dump_json.py wrote
"""
import json
from pathlib import Path

GUNS = "gameplay/items/weapons/wpn_"
ROUNDS = "gameplay/items/weapons/ammo/"
DICTIONARY = "gameplay/db_static_dictionaries"
SHOP = "gameplay/srp/shop.options"


def rows(table):
    """A config table is a list, or a dict when it has one entry per key."""
    return table if isinstance(table, list) else list(table.values())


def obtainable(item, parameters, shop):
    """Whether players can come by the gun `item` (its items_dict row), whose config has `parameters`: the shop offers it (at its price, or
    as a premium item), or a match drops it."""
    sold = item["base_cost"] != 0 and "not_sold" not in shop.get(item["name"], {})
    return bool(item.get("is_premium")) or sold or parameters.get("drop_weight", 0) > 0


def hidden(dictionary, shop, parameters_of):
    """The configs (items_dict `cfg_name`) of the guns of `dictionary` that are not obtainable, and of the rounds no other gun fires.
    `parameters_of(cfg_name)`: a gun config's `parameters`, or None when the release has no such config. A config that several items
    share is hidden only when none of them can be had."""
    items = {item["dict_id"]: item for item in rows(dictionary["items_dict"])}
    seen, had = set(), set()
    for item in items.values():
        cfg = item["cfg_name"]
        parameters = parameters_of(cfg) if cfg.startswith(GUNS) else None
        if parameters is not None:
            seen.add(cfg)
            if obtainable(item, parameters, shop):
                had.add(cfg)
    guns = seen - had
    fired_by = {}
    for pair in rows(dictionary["items_compatibility"]):
        a, b = (items.get(pair[key], {}).get("cfg_name", "") for key in ("first_item", "second_item"))
        for gun, ammo in ((a, b), (b, a)):
            if gun in seen and ammo.startswith(ROUNDS):
                fired_by.setdefault(ammo, set()).add(gun)
    return guns | {ammo for ammo, by in fired_by.items() if by <= guns}


def read(json_dir):
    """`hidden` of the release whose configs, decoded, lie in `json_dir` ('/' as '__', '.json' appended)."""
    def load(path):
        file = Path(json_dir) / f"{path.replace('/', '__')}.json"
        return json.loads(file.read_text(encoding="utf-8")) if file.is_file() else None

    dictionary, shop = load(DICTIONARY), load(SHOP)
    if dictionary is None or shop is None:
        raise SystemExit(f"{json_dir}: no {DICTIONARY} or no {SHOP}: what is kept from players cannot be told")
    return hidden(dictionary, shop, lambda cfg: (load(cfg) or {}).get("parameters"))
