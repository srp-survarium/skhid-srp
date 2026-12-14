# The lab server (the weapon lab's own host)

A 0.26g server on a host of the owner's own (Hetzner), apart from every Skhid
host, for balancing together: every match on it is a weapon lab match
(`docs/notes/weapon-lab.md`). Its accounts, its sign-in key and its data are
its own. Players reach it with one file, `survarium_balance.exe`, dropped into
their Skhid game.

The lab runs on the owner’s hop host as Compose project `srplab`, service
`balance`, in `/opt/srp-lab`: since 2026-12-14 on the revision 98 test build's
content (main with the lab merged, before revision 98 was released), so its
balance exe requires `resources.db.patch_98` beside `patch_97`; a Skhid install
without that test patch stops at the exe's start. Each earlier installation is
kept beside it as `.runtime<revision>-<exe sha256 prefix>`. The host has limited disk space, so this
installation uses the locally compiled release binary with its matching loader
and libraries in a small image. It runs under uid 10001, with its own database,
a read-only game data mount, and a loopback web port (8099). It allows two PvB
matches and offers all 16 maps with prebuilt bot navigation data.

The source-build deployment below describes an alternative for hosts with room
to compile. It uses a different Compose service layout. Keep the hop installation’s
own Compose file and private settings when updating it.

## One commit

The lab server and `survarium_balance.exe` are built from the same commit, and
that commit is the live Skhid release's with the lab in it. Three things must
agree, or the games part at the first difference:

- the exe's patches and the server's code (the same commit);
- the server's game data and the players' game files (the live release's
  `server-game-data.db`: players use their own Skhid `resources.db` and
  patches, and the lab needs no file a Skhid install lacks);
- the revision (`SRP_MIN_PATCH_REVISION`, the exe's `--revision`): the live
  one.

So after each Skhid release: build the exe again from the release's commit,
deploy that commit, put the release's game data on the host, and hand the new
exe out. Until the lab is on `main`, the commit is the release's with the lab's
branches merged into it. A player whose Skhid is behind the release is stopped
at the exe's start by the list of patches it requires (patch 49's message):
they update Skhid with its launcher first.

## What the host needs

- A machine with an IPv4 address of its own, Docker with the compose plugin and
  `git`. The image is built on the host (a Rust build: a few GB of memory and
  several GB of disk while it runs; sizes not measured for this host), and a
  match's bots' map takes 84 to 145 MB of the server's memory.
- Open in Hetzner's firewall and the host's: the login port (TCP), the lobby
  and match ports (UDP) and the voice port, the match port + 1 (UDP):
  1234/tcp, 1235/udp, 1236/udp, 1237/udp with the settings below. Nothing else:
  the web page stays on 127.0.0.1 (reach the admin page through an SSH tunnel).
- `/opt/srp-lab` (root's, mode 700):
  - `docker-compose.yml`, a copy of `srp-026g/docker-compose.yml` of the commit;
  - `download/server-game-data.db` (mode 644, the folder 755): the live
    release's, from that release's folder (`release/release.sh` builds it);
  - `.env` (mode 600) from `deploy/env-026g.example` with at least:

    ```
    SRP_PUBLIC_HOST=<the host's IPv4 address>
    SRP26_LOGIN_PORT=1234
    SRP26_LOBBY_PORT=1235
    SRP26_MATCH_PORT=1236
    SRP26_VOICE_PORT=1237
    SRP_SIGN_IN_KEY=<64 hex of its own: openssl rand -hex 32>
    SRP_WEAPON_LAB=on
    SRP_MIN_PATCH_REVISION=<the live revision>
    SRP_TEST_SERVER=on
    SRP_REGISTRATIONS_PER_DAY=20
    SRP26_MEMORY=1536m
    ```

    Registration stays open (the default): a name nobody has signs itself up
    at its first sign-in with the password typed. An admin token, path and
    address list of its own if the admin page is wanted, never Skhid's.
- For rooms with bots: the bots' maps in the data volume (`SRP_MAPDATA_DIR`,
  the `<project>.mapdata` files and `built/`, as on the live host:
  `docs/notes/player_bots_mapdata.md` section 6). Without a level's map its
  bots play by the stage 0 script only.

`srp-lab-deploy` (this folder) goes to `/usr/local/sbin/`, owner root, mode
755. `srp-lab-deploy <commit>` clones or updates `/opt/srp-lab/src`, checks the
compose file and the game data, builds the image there and starts it (compose
project `srplab`), waits for the page and the login port, and prints the public
half of the sign-in key. It refuses a `.env` without `SRP_WEAPON_LAB=on`.

## The sign-in key

A lab server with a key of its own (`SRP_SIGN_IN_KEY`) says at its start:
`Sign-in cipher: not the released game's key; only a game built with the public
key <64 hex> can sign in`. That public half is `LAB_SIGN_IN_PUBLIC` of
`lab.env`. Skhid's own secret key never goes to this host: whoever holds it can
pass for Skhid's login server.

## The exe: `survarium_balance.exe`

```
cp srp-026g/deploy/lab-server/lab.env.example private/lab-server/lab.env   # fill in
export SRP_LAB_RECOIL_LEAVES=/absolute/path/to/0.69d/game75.leaves
export SRP_LAB_CLIP_VOLUMES=/absolute/path/to/0.69d/volumes
srp-026g/deploy/lab-server/build-balance-exe private/lab-server/lab.env private/lab-server
```

Use the numeric `game.options` leaves from the 0.69d survey (the input
of `scripts/weapon-balance/donor-069.tsv`). Its SHA-256 for this build is
`f1c745537742534e2c55ff3ed6810f5ea9bc1a26a3f8e594d72b148fecc9a436`.
`SRP_LAB_CLIP_VOLUMES` lists directories separated by colons. Supply
`resources.00.db`, `resources.47.db` and `resources.65.db` from the same
local installation. `motion069.py` resolves the fire clips in newest-first
order, converts their spline channels into cubic segments and embeds them
in the lab client. The private volumes and generated curves stay outside Git.
The generator joins both recoil profiles to the current item dictionary
and writes `lab-recoil.bin` next to the executable. The client embeds it.
For the hop service put the same file in `/opt/srp-lab/download/`, readable
by uid 10001, and set `SRP_LAB_RECOIL=/srv/srp/download/lab-recoil.bin`
in the service environment. Update the accepted EXE hash together with
the server. At startup check the profile count in the lab log. A server
without the file configured refuses V2 overrides. Players only copy the
EXE. Update everyone together because this build uses indexed wire entries.
Older text files still work. Add the desired fields in an existing section as described in [the lab guide](../../docs/notes/weapon-lab.md#recoil-versions).

The build reads `server-game-data.db` in the output directory by default.
Set `SRP_GAME_DATA` to the absolute path of the file mounted on the lab
server to use another location. `srp-lab-template` generates the sorted
equipment file from those data and the arena linker embeds it in the EXE.
The helper reads the JSON data in `servers/web-server/damage/calc.js` from
the same checkout for the simulator names and animation comments. Editable
values always come from the lab game data. Older files stay valid. Players
who want the new example at the top can move their file aside and launch
the updated EXE. The example is entirely commented out.
The EXE also carries the lab address, public sign-in key, separate
`Documents\survarium_balance` folder and required release patch list.
The required list is the patches of `release/patches.tsv` (over the base
of `release/base.tsv`), and `LAB_REVISION`'s own when it is past the newest of
them: a lab on a test build's content requires that build's patch. The builder
checks that an empty patch list has a matching `release/base.tsv` entry, as
`release/build-zip` does.

Use a dedicated database. The lab grants level 100, max faction reputation,
all playable inventory items and 100 million silver to new accounts and
tops up existing accounts when the service starts.

### Joining the lab

1. Copy `survarium_balance.exe` into `game\binaries\x86` of the Skhid folder,
   beside `survarium_skhid.exe`.
2. Double-click it and choose a separate lab username and password. A new
   name creates an account. The EXE creates `weapon-lab.txt` beside itself
   if missing, keeping any existing edits.
3. Save the file during a match. See [the lab guide](../../docs/notes/weapon-lab.md)
   for the file format and how shared saves work.

What a player meets:

- **Settings start anew** (graphics, keys, mouse): the exe has its own
  `user.cfg`. To carry Skhid's over, copy `Documents\survarium\user.cfg` to
  `Documents\survarium_balance\` before the first start and type the lab
  account in place of the Skhid one shown.
- **Windows SmartScreen** ("Windows protected your PC") at the first start of
  a downloaded, unsigned exe: More info, Run anyway. Sent in a ZIP, unpack it
  first; the mark comes from the browser or the messenger.
- **Antivirus**: the exe is a patched game exe with a section of new code, as
  `survarium_skhid.exe` is; Defender or another product can hold or delete it.
  The Skhid download's `Skhid-defender-setup.cmd` excludes `game\binaries\x86`
  for Microsoft Defender, which covers a file copied there. Publish the exe's
  SHA-256 (the build prints it) beside the file.
- **The firewall** asks once for the new exe (UDP to the lab host).
- **Crash reports**: the crash reporter in the game folder is Skhid's, so a
  crash of this exe is reported to Skhid's site as any other (not checked).

## What is not there

- No web site for players, no download page, no updater: the exe is handed out
  by hand, and the game's files are the player's Skhid install.
- No replays: a lab match is not recorded.
- Deployments are manual. The source-build host uses `srp-lab-deploy <commit>`.
