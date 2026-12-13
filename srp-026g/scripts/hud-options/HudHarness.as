package
{
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.UncaughtErrorEvent;
    import flash.net.URLRequest;
    import flash.system.ApplicationDomain;
    import flash.system.LoaderContext;

    // The match hud's hit marker list and "Hide player scores" (exe patch 83,
    // docs/notes/hide-hit-markers-scores.md) with the hud movie's own classes,
    // through HUD.srp_hud_options with real controls supplied to the root
    // (its game-only initialization cannot finish here): hitMarkers and the Tab list's
    // (SrvPlayerList.players) namesOnly.
    // - the hit marker (root.crosshair_enemy_hit: Crosshair.setDamage) shown
    //   with All; Hidden: none, a shown one (a kill's too) cleared; All again:
    //   shown; Kill marker only: a hit shows nothing, a kill its mark (its last
    //   bar part on its kill frame), a hit's marker shown cleared at the pick;
    //   with All, a kill after a hit's white bars (exe patch 167 drops the
    //   hit's call through a wall) drawn as Kill marker only draws it;
    //   Hidden crosshair preserves hit/kill feedback and survives game updates;
    // - the Tab list off: each team by score as the game sorts it, every
    //   column shown; on: each team (the board's two lists, as it groups them)
    //   by clan tag, then name (the clanless after the clans, the bots' "BOT" last), case-
    //   insensitive, equal names by id, its score, kills, deaths and rank not shown,
    //   kept so through a player's update and the local player's name; off
    //   again: as before.
    // - the performance readout (exe patch 285, docs/notes/perf-readout.md, the hud's PerfReadout): a
    //   second's numbers in every dictionary's texts, four lines that fit the screen's left third, the
    //   limit's line by its code, hidden with no values.
    // Shows a kill's mark with Kill marker only, then the list with scores,
    // then names only, then the readout (English and Russian), for check.sh's
    // screenshots. Prints "HUD ..." lines and "HUD RESULT pass" or "HUD RESULT
    // fail: ...". No game.
    public class HudHarness extends Sprite
    {
        private var loader:Loader = new Loader();
        private var frames:int = 0;
        private var crosshair:MovieClip;
        private var hud:MovieClip;
        private var board:MovieClip;
        private var list:*;
        private var domain:ApplicationDomain;
        // The readout's texts' first row of check.sh's texts (its frame, cpu, gpu, gpu_memory, then the limits
        // in their code's order).
        private static const PERF_TEXTS:int = 61;
        private static const PERF_KEYS:Array = ["st_srp_hud_perf_frame", "st_srp_hud_perf_cpu", "st_srp_hud_perf_gpu",
            "st_srp_hud_perf_memory", "st_srp_hud_perf_limit_cap", "st_srp_hud_perf_limit_memory",
            "st_srp_hud_perf_limit_gpu", "st_srp_hud_perf_limit_gpu_vsync", "st_srp_hud_perf_limit_game",
            "st_srp_hud_perf_limit_render", "st_srp_hud_perf_limit_none", "st_srp_hud_perf_limit_vsync",
            "st_srp_hud_perf_limit_outside", "st_srp_hud_perf_ms", "st_srp_hud_perf_worst"];

        // Two teams, clan tags and names in mixed case. Names only, the allies: the clans by tag
        // (Axe, then wolf/Wolf as one), then those without a clan (Bob before bob: by id), then the bots
        // ([BOT]), each by name; case-sensitive would differ. By score: Dave, Abe, alice, carol, amy,
        // bob, Bob, zed.
        private static const PLAYERS:Array = [
            {id: 1, name: "[wolf] carol", team: 1, kills: 3, deaths: 2, score: 30, rank: 12, squad_id: 0, squad_state: 0},
            {id: 2, name: "Bob", team: 1, kills: 1, deaths: 5, score: 10, rank: 3, squad_id: 0, squad_state: 0},
            {id: 3, name: "[BOT] Dave", team: 1, kills: 9, deaths: 1, score: 90, rank: 20, squad_id: 0, squad_state: 0},
            {id: 4, name: "[Axe] alice", team: 1, kills: 5, deaths: 3, score: 50, rank: 7, squad_id: 0, squad_state: 0},
            {id: 8, name: "[Wolf] Abe", team: 1, kills: 6, deaths: 2, score: 60, rank: 8, squad_id: 0, squad_state: 0},
            {id: 9, name: "zed", team: 1, kills: 0, deaths: 6, score: 5, rank: 2, squad_id: 0, squad_state: 0},
            {id: 10, name: "[BOT] amy", team: 1, kills: 2, deaths: 3, score: 15, rank: 4, squad_id: 0, squad_state: 0},
            {id: 11, name: "bob", team: 1, kills: 1, deaths: 1, score: 12, rank: 5, squad_id: 0, squad_state: 0},
            {id: 5, name: "Yuri", team: 2, kills: 2, deaths: 4, score: 20, rank: 9, squad_id: 0, squad_state: 0},
            {id: 6, name: "xena", team: 2, kills: 7, deaths: 2, score: 70, rank: 15, squad_id: 0, squad_state: 0},
            {id: 7, name: "[cat] Zoe", team: 2, kills: 4, deaths: 4, score: 40, rank: 11, squad_id: 0, squad_state: 0}];

        public function HudHarness()
        {
            loader.contentLoaderInfo.addEventListener(Event.INIT, loaded);
            loader.contentLoaderInfo.addEventListener("ioError", function(e:Event):void {
                trace("HUD RESULT fail: " + e);
            });
            // The hud's own root fails outside the game (no exe): only its classes are used.
            loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
                function(e:UncaughtErrorEvent):void { e.preventDefault(); });
            loader.load(new URLRequest("hud.swf"), new LoaderContext(false, new ApplicationDomain()));
        }

        private function loaded(e:Event):void
        {
            domain = loader.contentLoaderInfo.applicationDomain;
            // a dark scene behind the hud, as a match has
            graphics.beginFill(0x2F3431);
            graphics.drawRect(0, 0, 1280, 720);
            graphics.endFill();
            crosshair = new (domain.getDefinition("SrvCrosshair") as Class)() as MovieClip;
            crosshair.x = 1100;
            crosshair.y = 600;
            addChild(crosshair);
            // the Tab list, scaled to the window
            board = new (domain.getDefinition("SrvPlayerList") as Class)() as MovieClip;
            board.scaleX = board.scaleY = 0.9;
            board.x = 20 - 101 * 0.9;
            board.y = 20 - 264 * 0.9;
            addChild(board);
            list = board.players;
            // The loaded root's game-only initialization is incomplete in Ruffle.
            // Supply its real controls so the public HUD methods are exercised too.
            hud = loader.content as MovieClip;
            addChild(loader);
            loader.visible = false;
            hud.crosshair = crosshair;
            hud.player_list = board;
            // the corner minimap, off the stage (its names: "Names on minimap")
            hud.minimap = new (domain.getDefinition("SrvMinimap") as Class)();
            addEventListener(Event.ENTER_FRAME, tick);
        }

        private function require(value:Boolean, message:String):void
        {
            if (!value) throw new Error(message);
        }

        private function tick(e:Event):void
        {
            ++frames;
            try
            {
                if (frames == 10) hitMarker();
                if (frames == 40) mapNames();
                if (frames == 41) scores();
                if (frames == 70) trace("HUD SHOT scores");
                if (frames == 130) namesOnly();
                if (frames == 160) trace("HUD SHOT names");
                if (frames == 190) perfReadout();
                if (frames == 220)
                {
                    trace("HUD SHOT perf");
                    trace("HUD RESULT pass");
                    removeEventListener(Event.ENTER_FRAME, tick);
                }
            }
            catch (error:Error)
            {
                trace("HUD RESULT fail: " + error.message);
                removeEventListener(Event.ENTER_FRAME, tick);
            }
        }

        // The hit marker's four bars: shown when past their first (empty) frame.
        // The readout with every dictionary's texts: a second at 143 fps with video memory known, and one
        // without it; each of its lines within the screen's left third; then English and Russian shown.
        private function perfReadout():void
        {
            var rows:Array = JSON.parse(loaderInfo.parameters.texts) as Array;
            var data:Object = domain.getDefinition("survarium.data.LocalizationData");
            var kind:Class = domain.getDefinition("survarium.controls.PerfReadout") as Class;
            board.visible = crosshair.visible = false;
            var shown:Array = [];
            for (var i:int = 0; i < rows.length; ++i)
            {
                var dictionary:Object = {};
                for (var k:int = 0; k < PERF_KEYS.length; ++k)
                    dictionary[PERF_KEYS[k]] = rows[i][PERF_TEXTS + k];
                data.setData(dictionary);
                var readout:* = new kind();
                readout.update([]);
                require(!readout.visible, "perf: hidden with no values");
                for (var code:int = 1; code <= 9; ++code)
                {
                    readout.update([143, 70, 21, 48, 63, 31, 40, code]);
                    require(readout.visible && readout.width < 1280 / 3,
                        "perf: " + rows[i][PERF_TEXTS] + ": without video memory, limit " + code + ": " + readout.width + " px");
                    require(readout.text.indexOf(rows[i][PERF_TEXTS + 3 + code]) >= 0, "perf: limit " + code + "'s text");
                    readout.update([143, 70, 21, 48, 63, 31, 40, code, 2970, 4096]);
                    require(readout.visible && readout.width < 1280 / 3,
                        "perf: " + rows[i][PERF_TEXTS] + ": with video memory, limit " + code + ": " + readout.width + " px");
                }
                require(readout.text.indexOf("2.9") >= 0 && readout.text.indexOf("4.0") >= 0
                    && readout.text.indexOf("7.0") >= 0, "perf: the numbers' format (" + readout.text + ")");
                // a minute: GPU-bound seconds, a drop on the game thread 20 s ago and two slow seconds after
                // it, then a calm second (the one a picture after the drop shows live)
                readout.update([]);
                for (var second:int = 0; second < 70; ++second)
                {
                    var ago:int = 69 - second;
                    if (ago == 20) readout.update([38, 263, 85, 40, 99, 2, 1, 5, 2970, 4096]);
                    else if (ago == 19 || ago == 18) readout.update([70, 143, 30, 45, 92, 4, 1, 5, 2970, 4096]);
                    else if (ago % 13 == 0) readout.update([150, 67, 12, 48, 60, 3, 70, 9, 2970, 4096]);
                    else readout.update([143, 70, 9 + ago % 4, 48, 63, 31, 2, 3, 2970, 4096]);
                }
                var worstLine:String = data.format("st_srp_hud_perf_worst", 38, 85, 60) + "\n" + rows[i][PERF_TEXTS + 8];
                require(readout.text.indexOf(worstLine) >= 0, "perf: the minute's worst second named (" + readout.text + ")");
                require(readout.width < 1280 / 3 && readout.height > 150, "perf: " + rows[i][PERF_TEXTS]
                    + ": with the graph " + readout.width + "x" + readout.height + " px");
                if (i == 0 || i == 2)
                {
                    readout.x = 20;
                    readout.y = 30 + shown.length * 220;
                    addChild(readout);
                    shown.push(readout);
                }
            }
            trace("HUD perf readout: every dictionary's lines and the graph within " + int(1280 / 3)
                + " px, the minute's worst second named, hidden without values");
        }

        private function markerShown():Boolean
        {
            var bars:* = crosshair.bars.barsContainer;
            return bars.damage1.currentFrame > 1 && bars.damage2.currentFrame > 1
                && bars.damage3.currentFrame > 1 && bars.damage4.currentFrame > 1;
        }

        // A kill's mark: each bar's last part shown on its kill frame (Crosshair.setDamage).
        private function killShown():Boolean
        {
            var bars:* = crosshair.bars.barsContainer;
            if (!markerShown()) return false;
            var last:String = "part_" + String(bars.damage1.currentFrame - 1);
            return bars.damage1[last].currentFrame == 2 && bars.damage2[last].currentFrame == 2
                && bars.damage3[last].currentFrame == 2 && bars.damage4[last].currentFrame == 2;
        }

        // The kill marker's white parts (each bar's parts under its red last one): all `shown` or all not;
        // false without such parts.
        private function hitParts(shown:Boolean):Boolean
        {
            var bars:* = crosshair.bars.barsContainer;
            var last:int = bars.damage1.currentFrame - 1;
            for each (var bar:* in [bars.damage1, bars.damage2, bars.damage3, bars.damage4])
            {
                for (var k:int = 1; k < last; ++k)
                {
                    if (bar["part_" + k].visible != shown) return false;
                }
            }
            return last > 1;
        }

        // The marker as drawn: each bar's frame, its parts' frames and visibility.
        private function markerState():String
        {
            var bars:* = crosshair.bars.barsContainer;
            var out:Array = [];
            for each (var bar:* in [bars.damage1, bars.damage2, bars.damage3, bars.damage4])
            {
                out.push(bar.currentFrame);
                for (var k:int = 1; bar["part_" + k] != null; ++k)
                {
                    out.push(k + ":" + bar["part_" + k].currentFrame + ":" + bar["part_" + k].visible);
                }
            }
            return out.join(",");
        }

        private function hitMarker():void
        {
            var ALL:uint = 0, KILL_ONLY:uint = 1, HIDDEN:uint = 2;
            require(crosshair.hitMarkers == ALL && !markerShown(), "All by default, nothing shown yet");
            crosshair.setDamage(0.8, 1000, false, false);
            require(markerShown() && !killShown(), "All: a hit on an enemy shows the hit marker");
            crosshair.hitMarkers = HIDDEN;
            require(!markerShown(), "Hidden: the marker shown is cleared");
            crosshair.setDamage(0.8, 1000, false, false);
            require(!markerShown(), "Hidden: a hit shows no marker");
            crosshair.setDamage(1, 1000, true, false);
            require(!markerShown(), "Hidden: a kill shows no marker");
            crosshair.hitMarkers = ALL;
            crosshair.setDamage(1, 1000, true, false);
            require(killShown() && hitParts(true), "All again: a kill shows its mark over the hit's white parts");
            crosshair.hitMarkers = HIDDEN;
            require(!markerShown(), "Hidden: a kill's marker is cleared too");
            crosshair.setDamage(0.5, 1000, false, false);
            require(!markerShown(), "Hidden after a kill's marker: a hit shows nothing");
            crosshair.hitMarkers = ALL;
            crosshair.setDamage(0.5, 1000, false, false);
            require(markerShown(), "All: hits shown again");
            crosshair.hitMarkers = KILL_ONLY;
            require(!markerShown(), "Kill marker only: the hit's marker shown is cleared");
            crosshair.setDamage(0.8, 1000, false, false);
            require(!markerShown(), "Kill marker only: a hit shows nothing");
            crosshair.setDamage(1, 1000, true, false);
            require(killShown() && hitParts(true), "Kill marker only: a kill shows the whole kill marker (white at the centre, red tips)");
            var killOnly:String = markerState();
            crosshair.setDamage(0.3, 1000, false, false);
            require(killShown(), "Kill marker only: a hit after it leaves the kill's mark");
            // Exe patch 167 (hit-marker-walls.md): through a wall the exe drops the hit's own call,
            // so with All the kill's call comes alone, after earlier hits' white bars.
            crosshair.hitMarkers = ALL;
            crosshair.setDamage(0.3, 1000, false, false);
            crosshair.setDamage(1, 1000, true, false);
            require(killShown() && markerState() == killOnly,
                "All, a kill through a wall after a hit's white bars: what Kill marker only shows");
            crosshair.hitMarkers = KILL_ONLY;
            crosshair.hitMarkers = 7;
            require(crosshair.hitMarkers == ALL && !markerShown(), "another number: All, the mark shown cleared");
            crosshair.hitMarkers = ALL;
            // Hidden crosshair affects only aiming lines. Weapon updates cannot restore
            // them, and the separate hit-marker choice works in either crosshair mode.
            hud.show_crosshair(true);
            require(crosshair.crosshair_mc.visible, "normal crosshair shows aiming lines");
            hud.srp_hud_options(ALL, 0, 1, 0, 0);
            hud.crosshair_enemy_hit(0.5);
            require(!crosshair.crosshair_mc.visible && crosshair.visible && crosshair.bars.visible && markerShown(),
                "hidden crosshair keeps hit feedback visible");
            hud.show_crosshair(true);
            hud.set_crosshair_size(15);
            require(!crosshair.crosshair_mc.visible, "weapon and spread updates keep aiming lines hidden");
            hud.crosshair_enemy_hit(1, 1000, true);
            require(markerShown() && crosshair.visible && !crosshair.crosshair_mc.visible,
                "hidden crosshair keeps kill feedback visible");
            hud.srp_hud_options(HIDDEN, 0, 1, 0, 0);
            require(!markerShown(), "separate hit-marker option clears feedback with a hidden crosshair");
            crosshair.setDamage(0.5, 1000, false, false);
            require(!markerShown(), "both hidden options suppress both visuals");
            hud.srp_hud_options(ALL, 0, 1, 0, 0);
            crosshair.setDamage(0.5, 1000, false, false);
            require(markerShown() && !crosshair.crosshair_mc.visible, "hit feedback can return independently");
            hud.show_crosshair(false);
            hud.srp_hud_options(ALL, 0, 0, 0, 0);
            require(!crosshair.crosshair_mc.visible, "unhiding in ADS or on death respects the game's hidden state");
            hud.show_crosshair(true);
            require(crosshair.crosshair_mc.visible && markerShown(), "leaving ADS restores normal crosshair and feedback");
            hud.show_crosshair(false);
            hud.srp_hud_options(ALL, 0, 1, 0, 0);
            hud.show_crosshair(true);
            require(!crosshair.crosshair_mc.visible, "respawn cannot override saved Hidden");
            hud.srp_hud_options(ALL, 0, 0, 0, 0);
            require(crosshair.crosshair_mc.visible, "turning Hidden off restores the latest game request");
            trace("HUD hit marker: independent of Hidden crosshair, including kills, weapon updates, aim/death and respawn");
            // check.sh's kill-marker.png: a kill with Kill marker only, its mark kept a while
            hud.srp_hud_options(KILL_ONLY, 0, 0, 0, 0);
            hud.crosshair_enemy_hit(0.6, 3000, true);
            require(killShown(), "srp_hud_options: Kill marker only, a kill shows its mark");
            trace("HUD SHOT kill");
        }

        private function names(team:*):Array
        {
            var out:Array = [];
            for (var i:int = 0; i < team.dataProvider.length; ++i) out.push(team.dataProvider[i].name);
            return out;
        }

        // A list or row drawn now. A plain row's background takes a null colorTransform
        // (PlayerListRenderer.updateData), which Scaleform takes and Ruffle refuses (#2007) after
        // the row's texts and columns are set: that refusal is not the row's.
        private function draw(control:*):void
        {
            try
            {
                control.validateNow();
            }
            catch (error:Error)
            {
                if (error.errorID != 2007) throw error;
            }
        }

        // Each drawn row of a team: [name, the stats shown].
        private function rows(team:*):Array
        {
            draw(team);
            var out:Array = [];
            for (var i:int = 0; i < team.dataProvider.length; ++i)
            {
                var row:* = team.getRendererAt(i);
                require(row != null, "a row for each player of " + team.name);
                draw(row);
                var stats:Boolean = row.ui_kills.visible && row.ui_deaths.visible && row.ui_rank.visible
                    && (row.ui_score == null || row.ui_score.visible);
                var none:Boolean = !row.ui_kills.visible && !row.ui_deaths.visible && !row.ui_rank.visible
                    && (row.ui_score == null || !row.ui_score.visible);
                require(stats || none, "a row's columns shown or hidden together");
                out.push([row.ui_name.text, stats]);
            }
            return out;
        }

        // The columns' headers (the icons over each list): the board's children but its team names and lists.
        private function headersShown():Array
        {
            var out:Array = [];
            for (var i:int = 0; i < list.numChildren; ++i)
            {
                var child:* = list.getChildAt(i);
                if (child != list.team1 && child != list.team2 && child != list.team1list && child != list.team2list)
                    out.push(child.visible);
            }
            return out;
        }

        private function expectTeams(allies:Array, enemies:Array, stats:Boolean, what:String):void
        {
            var headers:Array = headersShown();
            require(headers.length == 2, what + ": the two lists' headers, " + headers.length);
            require(headers[0] == stats && headers[1] == stats, what + ": the headers " + (stats ? "shown" : "hidden"));
            require(names(list.team1list).join() == allies.join(), what + ": the allies " + names(list.team1list));
            require(names(list.team2list).join() == enemies.join(), what + ": the enemies " + names(list.team2list));
            for each (var team:* in [list.team1list, list.team2list])
            {
                var drawn:Array = rows(team);
                var order:Array = team == list.team1list ? allies : enemies;
                for (var i:int = 0; i < drawn.length; ++i)
                {
                    require(drawn[i][0] == order[i], what + ": row " + i + " of " + team.name + " is " + drawn[i][0]);
                    require(drawn[i][1] == stats, what + ": " + drawn[i][0] + "'s score, kills, deaths and rank "
                        + (stats ? "shown" : "hidden"));
                }
            }
            trace("HUD list " + what + ": " + allies.join(", ") + " | " + enemies.join(", ") + (stats ? ", stats shown" : ", names only"));
        }

        private function copy():Array
        {
            var out:Array = [];
            for each (var player:Object in PLAYERS)
            {
                var row:Object = {};
                for (var key:String in player) row[key] = player[key];
                out.push(row);
            }
            return out;
        }

        // The Tab map's names: Alt shows them; with "Names on map" they show and Alt hides them.
        private function mapNames():void
        {
            var map:* = board.minimap;
            require(!map.namesShown, "map names: hidden by default");
            hud.show_map_names(true);
            require(map.namesShown, "map names: Alt shows them");
            hud.show_map_names(false);
            require(!map.namesShown, "map names: Alt let go hides them");
            hud.srp_hud_options(0, 0, 0, 1, 0);
            require(map.namesShown, "Names on map: shown without Alt");
            hud.show_map_names(true);
            require(!map.namesShown, "Names on map: Alt hides them");
            hud.show_map_names(false);
            require(map.namesShown, "Names on map: Alt let go shows them again");
            hud.srp_hud_options(0, 0, 0, 0, 0);
            require(!map.namesShown, "Names on map off: hidden again");
            var corner:* = hud.minimap;
            require(!corner.namesShown, "minimap names: hidden by default");
            hud.srp_hud_options(0, 0, 0, 0, 1);
            require(corner.namesShown && !map.namesShown, "Names on minimap: the minimap's shown, the Tab map's as they were");
            hud.show_map_names(true);
            require(corner.namesShown && map.namesShown, "Names on minimap: Alt shows the Tab map's, the minimap's kept");
            hud.srp_hud_options(0, 0, 0, 1, 1);
            require(corner.namesShown && !map.namesShown, "both: Alt hides the Tab map's only");
            hud.show_map_names(false);
            hud.srp_hud_options(0, 0, 0, 1, 0);
            require(!corner.namesShown && map.namesShown, "Names on map alone: the minimap's hidden");
            hud.srp_hud_options(0, 0, 0, 0, 0);
            require(!corner.namesShown && !map.namesShown, "both off: hidden");
            trace("HUD map names: Alt shows them; Names on map reverses Alt; Names on minimap the minimap's alone");
        }

        private function scores():void
        {
            require(!list.namesOnly, "the list shows scores by default");
            list.addPlayersList(copy());
            expectTeams(["[BOT] Dave", "[Wolf] Abe", "[Axe] alice", "[wolf] carol", "[BOT] amy", "bob", "Bob", "zed"], ["xena", "[cat] Zoe", "Yuri"], true, "off (the game's order)");
        }

        private function namesOnly():void
        {
            list.namesOnly = true;
            expectTeams(["[Axe] alice", "[Wolf] Abe", "[wolf] carol", "Bob", "bob", "zed", "[BOT] amy", "[BOT] Dave"], ["[cat] Zoe", "xena", "Yuri"], false, "on");
            // Bob tops the scores: the order stays by name
            list.updatePlayer({id: 2, name: "Bob", team: 1, kills: 20, deaths: 0, score: 200, rank: 3});
            expectTeams(["[Axe] alice", "[Wolf] Abe", "[wolf] carol", "Bob", "bob", "zed", "[BOT] amy", "[BOT] Dave"], ["[cat] Zoe", "xena", "Yuri"], false, "on, a player's update");
            list.set_local_name("[wolf] carol");
            expectTeams(["[Axe] alice", "[Wolf] Abe", "[wolf] carol", "Bob", "bob", "zed", "[BOT] amy", "[BOT] Dave"], ["[cat] Zoe", "xena", "Yuri"], false, "on, the local player's name");
            list.addPlayersList(copy());
            expectTeams(["[Axe] alice", "[Wolf] Abe", "[wolf] carol", "Bob", "bob", "zed", "[BOT] amy", "[BOT] Dave"], ["[cat] Zoe", "xena", "Yuri"], false, "on, a new list");
            list.namesOnly = false;
            expectTeams(["[BOT] Dave", "[Wolf] Abe", "[Axe] alice", "[wolf] carol", "[BOT] amy", "bob", "Bob", "zed"], ["xena", "[cat] Zoe", "Yuri"], true, "off again");
            list.namesOnly = true;
            expectTeams(["[Axe] alice", "[Wolf] Abe", "[wolf] carol", "Bob", "bob", "zed", "[BOT] amy", "[BOT] Dave"], ["[cat] Zoe", "xena", "Yuri"], false, "on again");
        }
    }
}
