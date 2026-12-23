"""End-to-end tests of the bots' data of offline mode (`exe/src/bot_data.rs`,
README "Offline"): the real updater_skhid.exe, started by the stand-in for
the launcher on its pipe, against the test web server's `/bot-data`.

    cd client/updater
    ./build.sh
    python tests/test_bot_data.py [-v] [TestName ...]

Windows, or Linux under Wine (as test_db_patches.py, whose harness this
uses).
"""

import os
import struct
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_play_gate as gate  # noqa: E402

wine = gate.wine
LATEST, MAINTENANCE = gate.LATEST, gate.MAINTENANCE
DOWNLOADING = 0x09
MAPDATA = "game/offline/mapdata"
WISH = "game/binaries/x86/updater_skhid.offline"
PLAY, GET, GET_SIZED, WAITING, GETTING = range(5)      # the OFFLINE button's kinds (message 0D)
setUpModule = gate.setUpModule
tearDownModule = gate.tearDownModule


class BotDataTest(gate.GateTest):
    def files(self, files):
        self.site.bot_data = files

    def listed(self):
        return self.site.true_bot_data_list()

    def ledger(self):
        """The ledger's lines: the files in place, in the order they came."""
        if not self.exists(f"{MAPDATA}/bot-data.txt"):
            return set()
        return set(self.read(f"{MAPDATA}/bot-data.txt").splitlines())

    def in_place(self, launched):
        launched.wait_for(lambda: self.ledger() == set(self.listed().splitlines()), 120, "every file in the ledger")
        for path, data in self.site.bot_data.items():
            self.assertEqual(self.read(f"{MAPDATA}/{path}"), data, path)

    def wished(self):
        self.write(WISH, b"wanted\r\n")

    def buttons(self, launched):
        return [struct.unpack("<BQ", frame[1:]) for frame in launched.said() if frame[0] == 0x0D]

    def test_nothing_is_downloaded_before_offline_is_pressed(self):
        self.release(26, least=26)
        self.files({"built/grid.bin": b"g" * 700, "a.mapdata": b"a" * 300})
        launched = gate.Launched(self)
        launched.wait_for(lambda: self.buttons(launched) == [(GET, 0), (GET_SIZED, 1000)], 60, "the size")
        self.assertNotIn(DOWNLOADING, launched.states()[launched.states().index(LATEST):])
        launched.close()
        self.assertEqual(self.site.bot_data_asked, [])
        self.assertFalse(self.exists("game/offline") or self.exists(WISH))

        # An earlier version's files: played as they are, not even the list asked.
        self.write(f"{MAPDATA}/a.mapdata", b"old")
        ledger = f"a.mapdata {gate.wine.sha256(b'old')} 3\n".encode()
        self.write(f"{MAPDATA}/bot-data.txt", ledger)
        lists = self.log().count("MB listed")
        launched = gate.Launched(self)
        launched.wait_for_state(LATEST)
        launched.wait_for(lambda: self.log().count("watching ") == 2, 60, "the watch")
        time.sleep(3)
        self.assertEqual(self.buttons(launched), [(PLAY, 0)])
        launched.close()
        self.assertEqual((self.log().count("MB listed"), self.site.bot_data_asked), (lists, []))
        self.assertEqual((self.read(f"{MAPDATA}/a.mapdata"), self.read(f"{MAPDATA}/bot-data.txt")), (b"old", ledger))

    def test_downloaded_after_the_update_with_play_on_then_kept_and_changed(self):
        self.release(26, least=26)
        self.files({"a.mapdata": b"a" * 300_000, "built/rudnya/grid.bin": b"g" * 700_000})
        self.wished()
        launched = gate.Launched(self)
        launched.wait_for_state(LATEST)
        self.in_place(launched)
        launched.wait_for(lambda: launched.states().count(LATEST) >= 2, 60, "LATEST after the download")
        buttons = self.buttons(launched)
        self.assertEqual((buttons[0], buttons[-1]), ((WAITING, 0), (PLAY, 0)))
        self.assertEqual({kind for kind, _ in buttons[1:-1]}, {GETTING})
        self.assertEqual([at for _, at in buttons[1:-1]], sorted(at for _, at in buttons[1:-1]))
        self.assertEqual(self.read(WISH).strip(), b"kept")
        states = launched.states()
        first = states.index(LATEST)
        # PLAY was on all along: the download is said after it, and nothing turned it off.
        self.assertIn(DOWNLOADING, states[first:])
        self.assertNotIn(MAINTENANCE, states)
        self.assertFalse([name for name in os.listdir(self.path(MAPDATA)) if name.endswith(".skhid-new")])
        launched.close()

        # A file of srp_offline's own, and the next start: nothing read again.
        self.write(f"{MAPDATA}/rudnya.made", b"srp_offline's")
        self.site.bot_data_asked.clear()
        launched = gate.Launched(self)
        launched.wait_for_state(LATEST)
        launched.wait_for(lambda: self.log().count("bot data: every listed file is in place") == 2,
                          60, "the files found in place")
        self.assertEqual(self.site.bot_data_asked, [])
        self.assertEqual(self.buttons(launched), [(PLAY, 0)])
        launched.close()

        # One file gone from the list, one changed: deleted, downloaded again;
        # the folder's other file kept.
        self.files({"a.mapdata": b"A" * 200_000})
        launched = gate.Launched(self)
        launched.wait_for_state(LATEST)
        self.in_place(launched)
        launched.wait_for(lambda: not self.exists(f"{MAPDATA}/built/rudnya/grid.bin"), 60, "the stale file deleted")
        self.assertEqual(self.read(f"{MAPDATA}/rudnya.made"), b"srp_offline's")
        self.assertEqual([name for name, _ in self.site.bot_data_asked], ["a.mapdata"])
        launched.close()

    def test_a_damaged_file_is_downloaded_again_and_a_partial_one_goes_on(self):
        self.release(26, least=26)
        self.files({"a": b"x" * 400_000, "b": b"y" * 400_000})
        self.wished()
        # The ledger says a is in place, and names a file the list no longer has.
        self.write(f"{MAPDATA}/a", b"x" * 399_999 + b"!")
        self.write(f"{MAPDATA}/old/c", b"old")
        self.write(f"{MAPDATA}/bot-data.txt", self.listed().splitlines()[0] + b"\n"
                   + f"old/c {gate.wine.sha256(b'old')} 3\n".encode())
        self.write(f"{MAPDATA}/b.skhid-new", b"y" * 150_000)
        launched = gate.Launched(self)
        self.in_place(launched)
        self.assertIn(("b", "bytes=150000-"), self.site.bot_data_asked)
        self.assertIn("bot data: a is not the listed file: downloaded again", self.log())
        self.assertFalse(self.exists(f"{MAPDATA}/old/c"))
        launched.close()

    def test_a_server_without_bot_data_changes_nothing(self):
        self.release(26, least=26)
        launched = gate.Launched(self)
        launched.wait_for_state(LATEST)
        launched.wait_for(lambda: "bot data: the server offers none" in self.log(), 60, "the 404")
        self.assertFalse(self.exists("game/offline"))
        launched.wait_for(lambda: self.buttons(launched) == [(GET, 0), (PLAY, 0)], 60, "OFFLINE")
        launched.close()


# The gate's own tests are test_play_gate.py's: not run again here.
for _name in dir(gate.GateTest):
    if _name.startswith("test_") and _name not in BotDataTest.__dict__:
        setattr(BotDataTest, _name, None)


if __name__ == "__main__":
    unittest.main()
