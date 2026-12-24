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
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import test_play_gate as gate  # noqa: E402

wine = gate.wine
LATEST, MAINTENANCE = gate.LATEST, gate.MAINTENANCE
DOWNLOADING = 0x09
MAPDATA = "game/offline/mapdata"
LEFT = "game/binaries/x86/updater_skhid.botdownload"
OFFLINE = "game/binaries/x86/srp_offline.exe"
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

    def clicked(self, left=0):
        """OFFLINE clicked for a download (the `offline` run, check_offline.py)."""
        self.write(LEFT, f"clicked {left} {left}\r\n".encode())

    def place(self, files):
        """An earlier download: the files, and the ledger that names them."""
        for path, data in files.items():
            self.write(f"{MAPDATA}/{path}", data)
        self.write(f"{MAPDATA}/bot-data.txt", "".join(
            f"{path} {wine.sha256(data)} {len(data)}\n" for path, data in files.items()).encode())

    def server_down(self, down):
        self.site.manifest_status = self.site.patch_list_status = 502 if down else 200

    def shown(self, *buttons):
        """A launcher whose button is `buttons`, one after another."""
        launched = gate.Launched(self)
        launched.wait_for(lambda: self.buttons(launched) == list(buttons), 60, f"{buttons}")
        return launched

    def buttons(self, launched):
        return [struct.unpack("<BQ", frame[1:]) for frame in launched.said() if frame[0] == 0x0D]

    def test_nothing_is_downloaded_before_offline_is_clicked(self):
        self.release(26, least=26)
        self.files({"built/grid.bin": b"g" * 700, "a.mapdata": b"a" * 300})
        launched = self.shown((GET, 0), (GET_SIZED, 1000))
        self.assertNotIn(DOWNLOADING, launched.states()[launched.states().index(LATEST):])
        launched.close()
        self.assertEqual(self.site.bot_data_asked, [])
        self.assertFalse(self.exists("game/offline"))

    def test_a_changed_file_asks_for_its_own_download(self):
        self.release(26, least=26)
        self.files({"built/grid.bin": b"g" * 700, "a.mapdata": b"a" * 300})
        self.write(OFFLINE, self.fake)
        old = {"built/grid.bin": b"g" * 700, "built/old.bin": b"old", "a.mapdata": b"A" * 200}
        self.place(old)
        ledger = self.read(f"{MAPDATA}/bot-data.txt")
        # Online: the button asks for the changed file; nothing is downloaded, hashed or deleted.
        self.shown((PLAY, 0), (GET_SIZED, 300)).close()
        # Known from the start of the next run; without the server the files still play.
        self.server_down(True)
        self.shown((GET_SIZED, 300), (PLAY, 0)).close()
        # The offline server was asked once for these files, by itself.
        self.assertEqual(len(self.read(f"{OFFLINE}.check.txt").splitlines()), 1)
        # Files it cannot play: the download, without the server too.
        self.write(f"{OFFLINE}.unusable", b"")
        os.remove(self.path("game/binaries/x86/updater_skhid.botcheck"))
        launched = self.shown((GET_SIZED, 300))
        launched.wait_for_state(MAINTENANCE)
        launched.wait_for(lambda: "cannot play the files" in self.log(), 60, "the check")
        self.assertEqual(self.buttons(launched), [(GET_SIZED, 300)])
        launched.close()
        self.server_down(False)
        self.assertEqual((self.site.bot_data_asked, self.read(f"{MAPDATA}/bot-data.txt")), ([], ledger))
        for path, data in old.items():
            self.assertEqual(self.read(f"{MAPDATA}/{path}"), data, path)
        # Clicked: that file alone, then the dropped one deleted.
        os.remove(self.path(f"{OFFLINE}.unusable"))
        self.clicked(300)
        launched = gate.Launched(self)
        self.in_place(launched)
        launched.wait_for(lambda: self.buttons(launched)[-1] == (PLAY, 0), 60, "OFFLINE")
        self.assertEqual(self.site.bot_data_asked, [("a.mapdata", None)])
        self.assertFalse(self.exists(f"{MAPDATA}/built/old.bin"))
        launched.close()
        # A file the list drops, nothing changed: no download to ask for, the file kept till the next one.
        self.files({"a.mapdata": b"a" * 300})
        launched = self.shown((PLAY, 0))
        launched.wait_for(lambda: self.log().count("MB listed") == 3, 60, "the list")
        self.assertEqual(self.buttons(launched), [(PLAY, 0)])
        self.assertTrue(self.exists(f"{MAPDATA}/built/grid.bin"))
        launched.close()

    def test_downloaded_after_the_update_with_play_on(self):
        self.release(26, least=26)
        self.files({"a.mapdata": b"a" * 300_000, "built/rudnya/grid.bin": b"g" * 700_000})
        self.clicked()
        launched = gate.Launched(self)
        launched.wait_for_state(LATEST)
        self.in_place(launched)
        launched.wait_for(lambda: launched.states().count(LATEST) >= 2, 60, "LATEST after the download")
        launched.wait_for(lambda: self.buttons(launched)[-1] == (PLAY, 0), 60, "OFFLINE")
        buttons = self.buttons(launched)
        self.assertEqual((buttons[0], buttons[-1]), ((WAITING, 0), (PLAY, 0)))
        self.assertEqual({kind for kind, _ in buttons[1:-1]}, {GETTING})
        self.assertEqual([at for _, at in buttons[1:-1]], sorted(at for _, at in buttons[1:-1]))
        self.assertEqual(self.read(LEFT).strip(), b"nothing")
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
        launched.wait_for(lambda: self.log().count("MB listed") == 2, 60, "the list")
        self.assertEqual(self.site.bot_data_asked, [])
        self.assertEqual(self.buttons(launched), [(PLAY, 0)])
        launched.close()

        # One file gone from the list, one changed: nothing until the click,
        # then deleted, and downloaded; the folder's other file kept.
        self.files({"a.mapdata": b"A" * 200_000})
        self.shown((PLAY, 0), (GET_SIZED, 200_000)).close()
        self.assertEqual(self.site.bot_data_asked, [])
        self.clicked(200_000)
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
        self.clicked()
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
