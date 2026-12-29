"""The guns the site leaves out, by the server's rule (hidden_items.py)."""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hidden_items as H

GUN, ROUND = H.GUNS, H.ROUNDS


def item(dict_id, name, cfg, cost=1000, premium=False):
    return {"dict_id": dict_id, "name": name, "cfg_name": f"{cfg}.options", "base_cost": cost, "is_premium": premium}


# name: (item, drop_weight): sold; dropped alone, as the SOCOM 16; premium without a price; hidden; hidden for want of a price; two items of one config, one of them sold
ITEMS = [item(1, "rifle", GUN + "rifle"), item(2, "socom16", GUN + "socom16"), item(3, "golden", GUN + "golden", cost=0, premium=True),
         item(4, "railgun", GUN + "railgun"), item(5, "unpriced", GUN + "unpriced", cost=0),
         item(6, "plain", GUN + "shared", cost=0), item(7, "other", GUN + "shared"),
         item(8, "gone", GUN + "gone", cost=0),
         item(11, "ammo_rifle", ROUND + "ammo_rifle"), item(12, "ammo_slug", ROUND + "ammo_slug"), item(13, "ammo_both", ROUND + "ammo_both"),
         item(14, "ammo_nobody", ROUND + "ammo_nobody"), item(20, "vest", "gameplay/items/armour/torso/vest", cost=0)]
DROPS = {"socom16": 40}
SHOP = {"socom16": {"not_sold": "dropped"}, "railgun": {"not_sold": "not finished"}, "vest": {"not_sold": "no gun"}, "rifle": {"scav": 3}}
PAIRS = [(1, 11), (12, 4), (4, 13), (1, 13), (5, 12), (99, 11)]


def parameters_of(cfg):
    name = cfg.removeprefix(GUN).removesuffix(".options")
    return None if name == "gone" else {"drop_weight": DROPS[name]} if name in DROPS else {}


class HiddenItems(unittest.TestCase):
    dictionary = {"items_dict": ITEMS, "items_compatibility": [{"first_item": a, "second_item": b} for a, b in PAIRS]}

    def test_a_gun_neither_sold_nor_dropped_goes_with_the_rounds_it_alone_fires(self):
        self.assertEqual(H.hidden(self.dictionary, SHOP, parameters_of),
                         {f"{GUN}railgun.options", f"{GUN}unpriced.options", f"{ROUND}ammo_slug.options"})

    def test_a_sale_or_a_drop_brings_it_back(self):
        sold = {name: rule for name, rule in SHOP.items() if name != "railgun"}
        self.assertNotIn(f"{GUN}railgun.options", H.hidden(self.dictionary, sold, parameters_of))
        dropped = lambda cfg: {"drop_weight": 1} if "railgun" in cfg else parameters_of(cfg)  # noqa: E731
        left = H.hidden(self.dictionary, SHOP, dropped)
        self.assertEqual(left, {f"{GUN}unpriced.options"})      # its round is the railgun's again

    def test_read_takes_the_decoded_configs_and_stops_without_the_shops_rules(self):
        with tempfile.TemporaryDirectory() as tmp:
            def write(path, data):
                (Path(tmp) / f"{path.replace('/', '__')}.json").write_text(json.dumps(data), encoding="utf-8")

            tables = {name: dict(enumerate(table)) for name, table in self.dictionary.items()}      # as a config with one entry per key is decoded
            write(H.DICTIONARY, tables)
            for row in ITEMS:
                if row["cfg_name"].startswith(GUN) and (parameters := parameters_of(row["cfg_name"])) is not None:
                    write(row["cfg_name"], {"parameters": parameters})
            with self.assertRaises(SystemExit):
                H.read(tmp)
            write(H.SHOP, SHOP)
            self.assertEqual(H.read(tmp), H.hidden(self.dictionary, SHOP, parameters_of))


if __name__ == "__main__":
    unittest.main()
