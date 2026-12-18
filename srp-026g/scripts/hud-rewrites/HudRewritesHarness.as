package
{
   import flash.display.*;
   import flash.events.*;
   import flash.geom.Matrix;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;
   import flash.utils.ByteArray;
   import flash.utils.getQualifiedClassName;
   import flash.utils.getTimer;

   // #3629: the hud's elements that run every frame or every update write a display property only
   // when its value changes. The hud and player icons movies' own roots, fed as the game feeds them:
   // - mode=check (the default): for each element a value that changes and the display following
   //   it, and the element shown again (hidden and shown, another mode and back, a window resize, a
   //   map held and released, a marker off the screen and back): the countdowns under the row
   //   (ResearchCountdownLayout), the corner and Tab minimaps, Catch the Artifact's row, Artifact
   //   Hunt's row, the row and the score bars centred (TopRow), Research's markers. Each step also
   //   prints "REWRITES STATE <step> <what shows>", the same on a movie before and after the change
   //   (compare.sh). Ends with "REWRITES RESULT pass" or "REWRITES RESULT fail: ...";
   // - mode=count, on movies made by instrument.py: the display writes and redraws each element
   //   makes over 60 hud frames (2 s at the game's 30) or 50 updates (2 s of the exe's 25), standing
   //   still and changing, "REWRITES COUNT <scene> <frames> <element> <writes> <redraws>" (the hud
   //   frames the counts span).
   // A window size the harness needs is asked as "REWRITES RESIZE <w> <h>" (check.sh resizes it).
   public class HudRewritesHarness extends Sprite
   {
      private var hudLoader:Loader = new Loader();
      private var iconsLoader:Loader = new Loader();
      private var hud:*;
      private var icons:*;
      private var hudDomain:ApplicationDomain;
      private var iconsDomain:ApplicationDomain;
      private var failures:Array = [];
      private var steps:Array = [];
      private var wait:int = 0;
      private var until:Function = null;
      private var started:Boolean = false;
      private var mode:String;
      // frames this harness has seen (the hud's ENTER_FRAME runs once in each)
      private var frame:int = 0;

      private static const TEXTS:Object = {st_srp_hud_artefact_hunt_sudden_death:"Sudden death",
         st_srp_hud_artefact_hunt_carrying:"You carry the artifact",st_round_restart_in:"Round restarts in",
         st_final_countdown:"Match starts in",st_pickup_item:"Pick up (E)",st_put_item:"Put (E)"};

      private static const OTHER_TEXTS:Object = {st_srp_hud_artefact_hunt_sudden_death:"Plötzlicher Tod",
         st_srp_hud_artefact_hunt_carrying:"Du trägst das Artefakt",st_round_restart_in:"Neue Runde in",
         st_final_countdown:"Das Match beginnt in",st_pickup_item:"Aufheben (E)",st_put_item:"Ablegen (E)"};

      // level_01's frame on the minimaps (Minimap._minimapProps).
      private static const MAP_SIZE:Number = 130;
      private static const MAP_X:Number = 12.558;
      private static const MAP_Y:Number = -25.774;
      private static const TO_DEGREES:Number = 57.29577951308232;

      public function HudRewritesHarness()
      {
         mode = loaderInfo.parameters.mode || "check";
         for each(var loader:Loader in [hudLoader,iconsLoader])
         {
            loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
               function(e:UncaughtErrorEvent):void
               {
                  e.preventDefault();
                  fail("uncaught " + e.error + (e.error is Error ? " " + Error(e.error).getStackTrace() : ""));
               });
         }
         // the hud's root lays itself out on the stage, where the game has it
         hudLoader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void { stage.addChild(hudLoader.content); });
         iconsLoader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void { stage.addChildAt(iconsLoader.content,0); });
         hudLoader.load(new URLRequest(loaderInfo.parameters.hud || "hud.swf"),new LoaderContext(false,new ApplicationDomain()));
         iconsLoader.load(new URLRequest(loaderInfo.parameters.icons || "player_icons.swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,tick);
      }

      private function check(ok:Boolean, what:String) : void
      {
         trace("REWRITES " + (ok ? "ok " : "FAIL ") + what);
         if(!ok) failures.push(what);
      }

      private function fail(what:String) : void
      {
         check(false,what);
      }

      private function state(step:String, parts:Array) : void
      {
         trace("REWRITES STATE " + step + " " + parts.join(" | "));
      }

      // ---- the sequence: a step returns the frames to wait after it or a condition to wait for

      private function then(f:Function) : void
      {
         steps.push(f);
      }

      private function tick(e:Event) : void
      {
         frame++;
         try
         {
            if(!started)
            {
               if(hudLoader.content == null || Object(hudLoader.content).progress_indicator == null
                  || iconsLoader.content == null || Object(iconsLoader.content).iconControl == null) return;
               started = true;
               hud = hudLoader.content;
               icons = iconsLoader.content;
               hudDomain = hudLoader.contentLoaderInfo.applicationDomain;
               iconsDomain = iconsLoader.contentLoaderInfo.applicationDomain;
               if(mode == "count") countPlan(); else checkPlan();
               return;
            }
            if(until != null)
            {
               if(!until()) return;
               until = null;
            }
            if(wait > 0)
            {
               wait--;
               return;
            }
            if(steps.length == 0) return;
            var next:* = (steps.shift() as Function)();
            if(next is Function) until = next; else wait = int(next);
         }
         catch(error:Error)
         {
            trace("REWRITES RESULT fail: " + error + " " + error.getStackTrace());
            removeEventListener(Event.ENTER_FRAME,tick);
         }
      }

      private function resize(width:int, height:int) : Function
      {
         trace("REWRITES RESIZE " + width + " " + height);
         return function():Boolean { return stage.stageWidth == width && stage.stageHeight == height; };
      }

      // ---- what the game sends

      private static function player(id:int, team:uint, x:Number, y:Number, local:Boolean = false) : Object
      {
         return {player_id:id,team:team,type:1,player_pos_x:x,player_pos_y:y,player_rotation_in_rad:0,
            is_local_player:local,is_carrying_item:false,is_squad_player:false};
      }

      // Research: own team 0, three units (A ours, B nobody's, C theirs being taken by us at
      // `progress`, its capture `left` ms more, the local player in it when `inside`).
      private function research(progress:Number = 0, left:Number = 0, inside:Boolean = false) : void
      {
         var v:Array = [0,10,20,100,3];
         v.push(0,-30,10,0,2,0,0,0,0);
         v.push(1,0,-20,2,2,0,0,0,0);
         v.push(2,30,15,1,progress > 0 ? 0 : 2,progress,inside ? 1 : 0,0,inside ? 1 : 0);
         v.push(0,0,left);
         hud.research_update.apply(null,v);
      }

      // Artifact Hunt's 30 numbers (as artefact-hunt-hud/HuntHudHarness.as): TDM-like defaults, `o`
      // by name. No wave unless `o` says.
      private static function hunt(o:Object) : Array
      {
         var d:Object = {own:0,s0:1,s1:2,goal:5,phase:2,left:0,whole:0,after:0,clock:512000,clockWhole:900000,
            sudden:0,ownAlive:0,ownTotal:5,enemyAlive:0,enemyTotal:5,art:0,x:0,y:0,carrier:255,carrierTeam:2,me:0,
            wave:0,waveWhole:0};
         for(var k:String in o) d[k] = o[k];
         return [d.own,d.s0,d.s1,d.goal,d.phase,d.left,d.whole,d.after,d.clock,d.clockWhole,d.sudden,
            d.ownAlive,d.ownTotal,d.enemyAlive,d.enemyTotal,d.art,d.x,d.y,d.carrier,d.carrierTeam,d.me,
            d.wave,d.waveWhole,2,0,-60,20,1,80,-60];
      }

      // Catch the Artifact's 18 numbers: `lying` [[x, y, left]...], `carriers` [place...].
      private static function caught(lying:Array, carriers:Array, whole:Number) : Array
      {
         var out:Array = [0,0,120,lying.length,whole];
         for(var i:int = 0; i < 3; i++) out = out.concat(i < lying.length ? lying[i] : [0,0,0]);
         out.push(carriers.length);
         for(i = 0; i < 3; i++) out.push(i < carriers.length ? carriers[i] : 0);
         return out;
      }

      // root.research_markers: three units, `at` [[x, y] or null off the screen], `metres`, C's
      // `progress`, `inside` C, both teams in C when `contested`.
      private function markers(at:Array, metres:Number = 40, progress:Number = 30, inside:Boolean = false,
         contested:Boolean = false, owner:uint = 1) : void
      {
         var v:Array = [0,3];
         for(var i:int = 0; i < 3; i++)
         {
            var p:Array = at[i];
            v.push(i,p == null ? 0 : 1,p == null ? 0 : p[0],p == null ? 0 : p[1],metres + 10 * i,
               i == 2 ? owner : i,i == 2 ? 0 : 2,i == 2 ? progress : 0,i == 2 && progress > 0 ? 9000 : 0,
               i == 2 && inside ? 1 : 0);
         }
         for(i = 0; i < 3; i++) v.push(i == 2 && contested ? 1 : 0);
         v.push(0);
         for(i = 0; i < 3; i++) v.push(i == 2 && progress > 0 && !contested ? 0 : 2);
         icons.research_markers.apply(null,v);
      }

      private function matchStart(type:int) : void
      {
         hud.set_localization_data(TEXTS);
         hud.reset();
         hud.set_game_type(type);
         hud.set_minimap_props({map:"level_01"});
         hud.show_game_info(true);
         hud.set_crosshair_size(3);
         hud.set_local_player("Watcher");
         hud.set_minimap_position(1);
         hud.set_rotable(false);
         hud.update_local_player(-20,0,0.6,0);
         hud.update_players([player(0,0,-20,0,true),player(1,0,-35,12),player(2,1,5,-25)]);
         hud.set_match_time("08:32");
      }

      // ---- what shows

      // The text field the countdown layout shows the respawn time in: the indicator's own field
      // that is not a timeline part.
      private function respawnText() : TextField
      {
         var p:DisplayObjectContainer = hud.progress_indicator;
         for(var i:int = 0; i < p.numChildren; i++)
         {
            var t:TextField = p.getChildAt(i) as TextField;
            if(t != null && t.name.indexOf("instance") == 0) return t;
         }
         return null;
      }

      private function box(o:DisplayObject) : Rectangle
      {
         return o.getBounds(hud);
      }

      // The bars' middle (the visible scores and time) in the hud's units, and on the stage.
      private function barsMiddle(space:DisplayObject) : Number
      {
         var p:* = hud.progress_indicator;
         var bars:Rectangle = null;
         for each(var part:DisplayObject in [p.team_1_score,p.team_2_score,p.match_time_2_tdm,p.team1LastPlayers,p.team2LastPlayers])
         {
            if(part != null && part.visible) bars = bars == null ? part.getBounds(space) : bars.union(part.getBounds(space));
         }
         return bars.x + bars.width / 2;
      }

      private function row() : *
      {
         return hud.researchUnits.visible ? hud.researchUnits : (hud.huntRow.visible ? hud.huntRow : hud.catchRow);
      }

      // A hash of what `o` draws (its children too, its own transform left out), and how many
      // pixels it covers.
      private function picture(o:DisplayObject, size:int = 96) : String
      {
         var b:BitmapData = new BitmapData(size,size,true,0);
         b.draw(o,new Matrix(1,0,0,1,size / 2,size / 2));
         var bytes:ByteArray = b.getPixels(b.rect);
         b.dispose();
         var h:uint = 7;
         var covered:int = 0;
         bytes.position = 0;
         while(bytes.bytesAvailable)
         {
            var argb:uint = bytes.readUnsignedInt();
            if(argb >>> 24) covered++;
            h = (h * 31 + argb) >>> 0;
         }
         return h.toString(16) + "/" + covered;
      }

      // Artifact Hunt's circle as its look draws it (ArtefactHuntLook of the movie).
      private function pip(fill:uint, alpha:Number, part:Number, bright:Boolean) : String
      {
         var look:* = hudDomain.getDefinition("survarium.modes.ArtefactHuntLook");
         var s:Shape = new Shape();
         look.drawPip(s.graphics,fill,alpha,part);
         look.drawOrb(s.graphics,look.RADIUS * 0.62,bright);
         return picture(s);
      }

      private function look(name:String) : uint
      {
         return hudDomain.getDefinition("survarium.modes.ArtefactHuntLook")[name];
      }

      private function shapeOf(c:DisplayObjectContainer) : Shape
      {
         for(var i:int = 0; i < c.numChildren; i++) if(c.getChildAt(i) is Shape) return Shape(c.getChildAt(i));
         return null;
      }

      private function fields(c:DisplayObjectContainer) : Array
      {
         var out:Array = [];
         for(var i:int = 0; i < c.numChildren; i++) if(c.getChildAt(i) is TextField) out.push(c.getChildAt(i));
         return out;
      }

      private static function text(t:TextField) : String
      {
         return t.visible ? "\"" + t.text + "\"@" + t.x + "," + t.y + "#" + t.textColor.toString(16) : "-";
      }

      // The catch row's pips (Sprites, the circle their child) and times, in order.
      private function catchPips() : Array
      {
         var out:Array = [];
         var r:DisplayObjectContainer = hud.catchRow;
         for(var i:int = 0; i < r.numChildren; i++) if(r.getChildAt(i) is Sprite) out.push(r.getChildAt(i));
         return out;
      }

      private function countdownState() : Array
      {
         var t:TextField = respawnText();
         var c:TextField = hud.pregameInfo.contextText;
         return ["respawn " + (t == null ? "none" : text(t)),"pregame " + hud.pregameInfo.visible + "@" + hud.pregameInfo.x + ","
            + hud.pregameInfo.y,"context \"" + c.text + "\" " + c.autoSize + " " + c.wordWrap + " " + (c.length > 0 ? c.getTextFormat() : c.defaultTextFormat).size + " "
            + c.filters.length + "@" + c.x];
      }

      private function rowState() : Array
      {
         var r:* = row();
         return ["row " + getQualifiedClassName(r) + "@" + r.x + "," + r.y,"indicator " + hud.progress_indicator.x];
      }

      private function huntState(timed:Boolean) : Array
      {
         var r:* = hud.huntRow;
         var out:Array = ["hunt " + r.visible,"pip " + r.carryScale + " " + (timed ? "running" : picture(shapeOf(r)))];
         for each(var t:TextField in fields(r)) out.push(timed && t.text.indexOf(":") > 0 ? "time" : text(t));
         out.push("wave " + (r.wave.visible ? r.wave.text : "-"));
         return out;
      }

      private function catchState(timed:Boolean) : Array
      {
         var out:Array = ["catch " + hud.catchRow.visible];
         for each(var p:Sprite in catchPips()) out.push(p.visible ? "pip@" + p.x + " " + (timed ? "running" : picture(p)) : "-");
         for each(var t:TextField in fields(hud.catchRow)) out.push(timed ? (t.visible ? "time@" + t.x : "-") : text(t));
         return out;
      }

      private function mapIcons(map:*) : Array
      {
         var objectClass:Class = hudDomain.getDefinition("survarium.controls.MinimapObject") as Class;
         var out:Array = [];
         for each(var c:DisplayObjectContainer in [map.minimap,map.minimap._players])
         {
            for(var i:int = 0; i < c.numChildren; i++)
            {
               var o:* = c.getChildAt(i);
               if(o is objectClass) out.push(o);
            }
         }
         out.sortOn("index",Array.NUMERIC);
         return out;
      }

      private function mapState(map:*) : Array
      {
         var m:* = map.minimap;
         var out:Array = ["ground " + m.map_ground.x + "," + m.map_ground.y,"turn " + m.rotation + "/" + (map.compass_border ? map.compass_border.rotation : "-"),
            "arrow " + m.player.x + "," + m.player.y + "/" + m.player.rotation];
         for each(var o:* in mapIcons(map))
            out.push(o.index + ":" + getQualifiedClassName(o) + "@" + o.x + "," + o.y + "/" + o.rotation);
         return out;
      }

      private function researchMarkers() : Array
      {
         var out:Array = [];
         var walk:Function = function(c:DisplayObjectContainer):void
         {
            for(var i:int = 0; i < c.numChildren; i++)
            {
               var o:DisplayObject = c.getChildAt(i);
               if(getQualifiedClassName(o) == "survarium.controls::ResearchMarker") out.push(o);
               else if(o is DisplayObjectContainer) walk(DisplayObjectContainer(o));
            }
         };
         walk(icons.iconControl);
         return out;
      }

      private function markerState(timed:Boolean) : Array
      {
         var out:Array = [];
         for each(var m:* in researchMarkers())
            out.push(m.visible ? m.x + "," + m.y + "x" + m.scaleX + " " + (timed ? "pulsing" : picture(m)) : "-");
         return out;
      }

      // ---- the checks

      private function checkPlan() : void
      {
         var singleMark:String;
         var pairMark:String;
         var burstMark:String;
         then(function():* {
            hud.ammoInd.setAmmo([]);
            hud.set_weapon_fire_queue_size(1);
            return 1;
         });
         then(function():* {
            singleMark = picture(hud.ammoInd.cQueueSize);
            hud.set_weapon_fire_queue_size(3);
            return 1;
         });
         then(function():* {
            burstMark = picture(hud.ammoInd.cQueueSize);
            hud.set_weapon_fire_queue_size(2);
            return 1;
         });
         then(function():* {
            pairMark = picture(hud.ammoInd.cQueueSize);
            check(pairMark != burstMark && pairMark != singleMark && burstMark != singleMark,"distinct duplet mark");
            hud.set_weapon_fire_queue_size(3);
            return 1;
         });
         then(function():* {
            check(picture(hud.ammoInd.cQueueSize) == burstMark,"shared burst artwork restored");
            hud.set_weapon_fire_queue_size(2);
            return 1;
         });
         then(function():* {
            check(picture(hud.ammoInd.cQueueSize) == pairMark,"duplet after burst");
            hud.set_weapon_fire_queue_size(1);
            return 1;
         });
         then(function():* {
            check(picture(hud.ammoInd.cQueueSize) == singleMark,"single after duplet");
            return 0;
         });
         var stillSince:String;
         var sent:int;
         var aSecondOn:Function = function():Boolean { return getTimer() - sent >= 1000; };
         // Research: the countdowns under the row, the row and the bars centred
         then(function():* { matchStart(5); research(); hud.set_respawn_time("Respawn in 00:05"); return 3; });
         then(function():* { checkCountdowns("research respawn","Respawn in 00:05",false); state("research-respawn",countdownState().concat(rowState())); return 0; });
         then(function():* { hud.set_respawn_time("Respawn in 00:04"); return 2; });
         then(function():* { checkCountdowns("the respawn time follows","Respawn in 00:04",false); return 0; });
         then(function():* { hud.set_respawn_time(""); return 2; });
         then(function():* { checkCountdowns("no respawn time","",false); return 0; });
         then(function():* { hud.set_pregame("Match starts in 00:10"); hud.show_pregame(true); hud.set_respawn_time("Respawn in 00:03"); return 2; });
         then(function():* { checkCountdowns("the pre-match text and the respawn time","Respawn in 00:03",true); state("research-both",countdownState().concat(rowState())); return 0; });
         then(function():* { hud.set_pregame("Match starts in 00:10"); return 1; });
         then(function():* { checkCountdowns("the same pre-match text set again (laid out anew) styled again","Respawn in 00:03",true); return 0; });
         then(function():* { hud.set_pregame("Match starts in 00:09"); research(40,8000,true); return 2; });
         then(function():* { checkCountdowns("the pre-match text follows, the row taller (the local unit larger, its timer)","Respawn in 00:03",true); state("research-taller",countdownState().concat(rowState())); return 0; });
         then(function():* { hud.show_pregame(false); return 2; });
         then(function():* { checkCountdowns("the pre-match text hidden: the respawn time up a row","Respawn in 00:03",false); return 0; });
         then(function():* { hud.show_pregame(true); return 2; });
         then(function():* { checkCountdowns("the pre-match text shown again","Respawn in 00:03",true); return 0; });
         then(function():* { hud.hide_interface(true); return 2; });
         then(function():* { hud.hide_interface(false); return 2; });
         then(function():* { checkCountdowns("the interface hidden and shown","Respawn in 00:03",true); checkCentred("the interface hidden and shown"); return 0; });
         then(function():* { hud.progress_indicator.x += 37; hud.researchUnits.y += 11; return 2; });
         then(function():* { checkCentred("the indicator moved by another writer, the row too: both put back"); state("research-moved",countdownState().concat(rowState())); return 0; });
         then(function():* { return resize(1600,900); });
         then(function():* { return 3; });
         then(function():* { checkCentred("a resized window (1600x900)"); checkCountdowns("a resized window (1600x900)","Respawn in 00:03",true); state("research-1600",countdownState().concat(rowState())); return resize(1280,720); });
         then(function():* { return 3; });
         then(function():* { checkCentred("back to 1280x720"); hud.set_game_type(4); hud.set_game_progress(150,120); return 2; });
         then(function():* { state("tdm",countdownState()); research(40,8000,true); return 2; });
         then(function():* { checkCentred("Research again after Team Deathmatch"); checkCountdowns("Research again after Team Deathmatch: styled anew","Respawn in 00:03",true); state("research-again",countdownState().concat(rowState())); return 0; });

         // Artifact Hunt's row
         then(function():* { matchStart(13); hud.artefact_hunt_update.apply(null,hunt({phase:2})); return 3; });
         then(function():* { checkPip("waiting: grey, dim orb",look("NOBODY"),0.5,0,false,1); checkCentred("Artifact Hunt"); state("hunt-waiting",huntState(false).concat(rowState())); return 0; });
         then(function():* { hud.artefact_hunt_update.apply(null,hunt({phase:4,art:2,carrier:2,carrierTeam:1})); return 2; });
         then(function():* { checkPip("carried by an enemy: red",look("ENEMY"),0.9,0,true,1); checkCaption("carried by an enemy","",0xFFFFFF); state("hunt-enemy",huntState(false)); return 0; });
         then(function():* { hud.artefact_hunt_update.apply(null,hunt({phase:4,art:2,carrier:0,carrierTeam:0,me:1})); return 2; });
         then(function():* {
            checkPip("the viewer carries: blue, larger",look("OWN"),0.9,0,true,34 / 24);
            checkCaption("the viewer carries",TEXTS.st_srp_hud_artefact_hunt_carrying,look("GLOW"));
            state("hunt-you",huntState(false));
            hud.set_localization_data(OTHER_TEXTS);
            return 2;
         });
         then(function():* { checkCaption("another language while he carries: its text, still in the artefact's light",OTHER_TEXTS.st_srp_hud_artefact_hunt_carrying,look("GLOW")); hud.set_localization_data(TEXTS); return 2; });
         then(function():* {
            checkCaption("the language back",TEXTS.st_srp_hud_artefact_hunt_carrying,look("GLOW"));
            hud.artefact_hunt_update.apply(null,hunt({phase:3,left:84500,whole:120000,art:1,x:25,y:-5,wave:9500,waveWhole:15000}));
            sent = getTimer();
            return 2;
         });
         then(function():* {
            stillSince = picture(shapeOf(hud.huntRow));
            check(stillSince != pip(look("NOBODY"),0.9,0,true),"lying: its ring drawn (" + stillSince + ")");
            check(hud.huntRow.carryScale == 1,"lying: the circle's own size again");
            checkCaption("lying: its time left, white","1:25",0xFFFFFF);
            check(hud.huntRow.wave.visible && hud.huntRow.wave.text == "10","lying: the wave 10 s away: " + hud.huntRow.wave.text);
            state("hunt-lying",huntState(true));
            return aSecondOn;
         });
         then(function():* {
            var now:String = picture(shapeOf(hud.huntRow));
            check(now != stillSince,"a second later its ring has run down (" + stillSince + " -> " + now + ")");
            checkCaption("a second later its time","1:24",0xFFFFFF);
            check(hud.huntRow.wave.text == "9","a second later the wave: " + hud.huntRow.wave.text);
            hud.artefact_hunt_update.apply(null,hunt({phase:2}));
            return 2;
         });
         then(function():* { checkPip("lying, then waiting: grey and dim again",look("NOBODY"),0.5,0,false,1); checkCaption("waiting","",0xFFFFFF); check(!hud.huntRow.wave.visible,"no wave"); return 0; });
         then(function():* { hud.artefact_hunt_update.apply(null,hunt({phase:4,art:2,carrier:0,carrierTeam:0,me:1})); return 2; });
         then(function():* { hud.set_game_type(4); return 2; });
         then(function():* { check(!hud.huntRow.visible,"another mode: no hunt row"); hud.artefact_hunt_update.apply(null,hunt({phase:4,art:2,carrier:0,carrierTeam:0,me:1})); return 2; });
         then(function():* { checkPip("Artifact Hunt again with the same carry: shown, blue, larger",look("OWN"),0.9,0,true,34 / 24); checkCaption("Artifact Hunt again",TEXTS.st_srp_hud_artefact_hunt_carrying,look("GLOW")); checkCentred("Artifact Hunt again"); state("hunt-again",huntState(false).concat(rowState())); return 0; });
         then(function():* { hud.hide_interface(true); hud.artefact_hunt_update.apply(null,hunt({phase:4,art:2,carrier:2,carrierTeam:1})); return 2; });
         then(function():* { hud.hide_interface(false); return 2; });
         then(function():* { checkPip("an enemy took it while the interface was hidden",look("ENEMY"),0.9,0,true,1); checkCaption("shown again","",0xFFFFFF); return 0; });

         // Catch the Artifact's row
         then(function():* { matchStart(19); hud.catch_battery_update.apply(null,caught([[10,10,0],[-10,5,0]],[],0)); return 3; });
         then(function():* { checkCatch("two lying, none returning",[-24,24],[0,0],[]); checkCentred("Catch the Artifact"); state("catch-still",catchState(false).concat(rowState())); return 0; });
         then(function():* { hud.catch_battery_update.apply(null,caught([[10,10,45500],[-10,5,30500],[0,0,20500]],[],60000)); sent = getTimer(); return 2; });
         then(function():* {
            checkCatch("three returning",[-48,0,48],null,["0:46","0:31","0:21"]);
            stillSince = picture(catchPips()[0]);
            state("catch-returning",catchState(true));
            return aSecondOn;
         });
         then(function():* {
            checkCatch("a second later",[-48,0,48],null,["0:45","0:30","0:20"]);
            check(picture(catchPips()[0]) != stillSince,"a second later the first ring has run down");
            hud.catch_battery_update.apply(null,caught([[5,5,0]],[],0));
            return 2;
         });
         then(function():* { checkCatch("one lying, none returning (the rings drawn before)",[0],[0],[]); state("catch-one",catchState(false)); return 0; });
         then(function():* { hud.catch_battery_update.apply(null,caught([[5,5,30500]],[],60000)); return 2; });
         then(function():* { hud.set_game_type(4); return 2; });
         then(function():* { check(!hud.catchRow.visible,"another mode: no catch row"); hud.catch_battery_update.apply(null,caught([[5,5,0],[6,6,0]],[],0)); return 2; });
         then(function():* { checkCatch("Catch the Artifact again, none returning: plain circles",[-24,24],[0,0],[]); checkCentred("Catch the Artifact again"); state("catch-again",catchState(false).concat(rowState())); return 0; });

         // the minimaps
         then(function():* {
            matchStart(4);
            hud.set_rotable(true);
            hud.update_objects([{id:1,type:"base",pos_x:-60,pos_y:20},{id:2,type:"base_enemy",pos_x:220,pos_y:-240}]);
            hud.update_local_player(-20,0,0.6,0);
            hud.update_players([player(0,0,-20,0,true),player(1,0,-35,12),player(2,1,5,-25)]);
            return 2;
         });
         then(function():* { checkMap("a turning map",hud.minimap,-20,0,0.6,true); state("map",mapState(hud.minimap)); return 0; });
         then(function():* { hud.update_local_player(-20,0,0.6,0); hud.update_players([player(0,0,-20,0,true),player(1,0,-35,12),player(2,1,5,-25),player(3,1,40,30)]); hud.update_local_player(-20,0,0.6,0); return 2; });
         then(function():* { checkMap("a player who joins on a map not turned since",hud.minimap,-20,0,0.6,true); state("map-joined",mapState(hud.minimap)); return 0; });
         then(function():* { hud.update_local_player(-10,6,1.4,0); hud.update_players([player(0,0,-10,6,true),player(1,0,-30,12),player(2,1,5,-25),player(3,1,40,30)]); return 2; });
         then(function():* { checkMap("the local player moved and turned, one other moved",hud.minimap,-10,6,1.4,true); state("map-moved",mapState(hud.minimap)); return 0; });
         then(function():* { hud.set_minimap_position(2); hud.update_local_player(15,-20,-2.5,0); hud.update_players([player(0,0,15,-20,true),player(1,0,-30,40),player(3,1,41,30)]); hud.update_local_player(16,-20,-2.5,0); return 2; });
         then(function():* { hud.set_minimap_position(0); return 2; });
         then(function():* { checkMap("hidden, moved, shown again",hud.minimap,16,-20,-2.5,true); state("map-shown",mapState(hud.minimap)); return 0; });
         then(function():* { hud.set_rotable(false); hud.update_local_player(16,-20,-2.5,0); hud.update_players([player(0,0,16,-20,true),player(1,0,-30,40),player(3,1,41,30)]); return 2; });
         then(function():* { checkMap("no longer turning",hud.minimap,16,-20,-2.5,false); state("map-still",mapState(hud.minimap)); return 0; });
         then(function():* { hud.show_player_list(true); hud.update_local_player(16,-20,-2.5,0); hud.update_players([player(0,0,16,-20,true),player(1,0,-30,40),player(3,1,41,30)]); return 2; });
         then(function():* { checkMap("the Tab map open",hud.player_list.minimap,16,-20,-2.5,false); state("tab",mapState(hud.player_list.minimap)); return 0; });
         then(function():* { hud.show_player_list(false); hud.update_local_player(0,0,0,0); hud.update_players([player(0,0,0,0,true),player(1,0,-31,40)]); return 2; });
         then(function():* { hud.show_player_list(true); return 2; });
         then(function():* { checkMap("the Tab map closed, moved, open again",hud.player_list.minimap,0,0,0,false); hud.show_player_list(false); return 0; });
         then(function():* { matchStart(4); hud.update_local_player(-20,0,0.6,0); hud.update_players([player(0,0,-20,0,true),player(1,0,-35,12),player(2,1,5,-25)]); return 2; });
         then(function():* { checkMap("a new match",hud.minimap,-20,0,0.6,false); state("map-new",mapState(hud.minimap)); return 0; });

         // Research's markers in the world
         then(function():* { markers([[400,300],[640,320],[900,280]]); return 2; });
         then(function():* { checkMarkers("three units on the screen",[[400,300],[640,320],[900,280]],40,30,false,1); state("markers",markerState(false)); return 0; });
         then(function():* { markers([[410,300],[650,321],[910,280]]); return 2; });
         then(function():* { checkMarkers("the camera turned",[[410,300],[650,321],[910,280]],40,30,false,1); return 0; });
         then(function():* { markers([[410,300],[650,321],[910,280]],140,55,true); return 2; });
         then(function():* { checkMarkers("further, more taken, the player inside",[[410,300],[650,321],[910,280]],140,55,true,1); state("markers-inside",markerState(false)); return 0; });
         then(function():* { markers([[410,300],null,[910,280]],140,55,true); return 2; });
         then(function():* { checkMarkers("B off the screen",[[410,300],null,[910,280]],140,55,true,1); return 0; });
         then(function():* { markers([[410,300],[650,321],[910,280]],140,55,false,false,0); return 2; });
         then(function():* { checkMarkers("B back where it was, C ours now",[[410,300],[650,321],[910,280]],140,55,false,0); state("markers-back",markerState(false)); return 0; });
         then(function():* { markers([[410,300],[650,321],[910,280]],140,55,false,true,0); return 2; });
         then(function():* { var c:* = researchMarkers()[2]; check(c.visible && alertShown(c),"both teams in C: its swords"); state("markers-contested",markerState(true)); return 0; });
         then(function():* {
            trace("REWRITES RESULT " + (failures.length ? "fail: " + failures.join("; ") : "pass"));
            return 0;
         });
      }

      private function alertShown(marker:*) : Boolean
      {
         var walk:Function = function(c:DisplayObjectContainer):Boolean
         {
            for(var i:int = 0; i < c.numChildren; i++)
            {
               var o:DisplayObject = c.getChildAt(i);
               if(getQualifiedClassName(o) == "survarium.controls::ResearchAlert") return o.visible;
               if(o is DisplayObjectContainer && walk(DisplayObjectContainer(o))) return true;
            }
            return false;
         };
         return walk(marker);
      }

      // The row under the bars and the bars' middle in the middle of the stage.
      private function checkCentred(what:String) : void
      {
         var r:* = row();
         var stageMiddle:Number = barsMiddle(stage);
         check(Math.abs(stageMiddle - stage.stageWidth / 2) <= 1,what + ": the bars in the middle of the stage (" + stageMiddle + " of " + stage.stageWidth + ")");
         check(Math.abs(r.x - barsMiddle(hud)) <= 1,what + ": the row under the bars' middle (" + r.x + ", " + barsMiddle(hud) + ")");
         var bars:Rectangle = hud.progress_indicator.match_time_2_tdm.getBounds(hud);
         check(r.y > bars.bottom,what + ": the row below the bars (" + r.y + ", " + bars.bottom + ")");
      }

      // The respawn time `respawn` ("" none) under the row, the pre-match text (when `pregame`) styled
      // and between them.
      private function checkCountdowns(what:String, respawn:String, pregame:Boolean) : void
      {
         var r:* = row();
         var bottom:Number = r.y + r.contentBottom;
         var t:TextField = respawnText();
         check(t != null && t.visible == (respawn != "") && t.text == respawn,what + ": the respawn time \"" + (t ? t.text : "none") + "\"");
         var c:TextField = hud.pregameInfo.contextText;
         var f:* = c.length > 0 ? c.getTextFormat() : c.defaultTextFormat;
         check(c.autoSize == "center" && !c.wordWrap && f.size == 18 && f.color == 0xFFFFFF && c.filters.length == 1,
            what + ": the pre-match text styled (" + c.autoSize + ", " + c.wordWrap + ", " + f.size + ", " + c.filters.length + ")");
         var top:Number = bottom;
         if(pregame)
         {
            var p:Rectangle = box(c);
            check(hud.pregameInfo.visible && Math.abs(p.x + p.width / 2 - r.x) <= 1 && p.y >= bottom + 3,
               what + ": the pre-match text under the row (" + p + ", the row " + r.x + " to " + bottom + ")");
            top = p.bottom;
         }
         if(respawn != "")
         {
            var b:Rectangle = box(t);
            check(Math.abs(b.x + b.width / 2 - r.x) <= 1 && b.y >= top + 3,what + ": the respawn time under " + (pregame ? "it" : "the row")
               + " (" + b + ", from " + top + ")");
         }
      }

      private function checkPip(what:String, fill:uint, alpha:Number, part:Number, bright:Boolean, scale:Number) : void
      {
         var r:* = hud.huntRow;
         var shown:String = picture(shapeOf(r));
         var drawn:String = pip(fill,alpha,part,bright);
         check(r.visible && shown == drawn && Math.abs(r.carryScale - scale) < 0.001,what + ": the circle as its look draws it (" + shown + ", "
            + drawn + "), its scale " + r.carryScale);
      }

      private function checkCaption(what:String, caption:String, colour:uint) : void
      {
         var texts:Object = hud.huntRow.texts;
         var field:TextField = null;
         for each(var t:TextField in fields(hud.huntRow)) if(t.visible && t.text == caption) field = t;
         check(texts.caption == caption && (caption == "" || field != null && field.textColor == colour),
            what + ": the caption \"" + texts.caption + "\"" + (field ? " in " + field.textColor.toString(16) : ""));
      }

      // The catch row: its circles at `xs`, each drawn with `parts` (null: running, not plain), the
      // times under them `times` ([] none).
      private function checkCatch(what:String, xs:Array, parts:Array, times:Array) : void
      {
         var pips:Array = catchPips();
         var shownXs:Array = [];
         var shownTimes:Array = [];
         for each(var p:Sprite in pips) if(p.visible) shownXs.push(p.x);
         var plain:String = pip(look("NOBODY"),0.9,0,true);
         var ts:Array = fields(hud.catchRow);
         for(var i:int = 0; i < ts.length; i++)
         {
            var t:TextField = ts[i];
            if(!t.visible) continue;
            shownTimes.push(t.text);
            var under:Sprite = pips[i];
            check(Math.abs(t.x + t.width / 2 - under.x) <= 1,what + ": time " + t.text + " under its circle");
         }
         check(hud.catchRow.visible && shownXs.join() == xs.join(),what + ": circles at " + shownXs.join());
         check(shownTimes.join() == times.join(),what + ": times " + shownTimes.join());
         for(i = 0; i < xs.length; i++)
         {
            var drawn:String = picture(pips[i]);
            check(parts == null ? drawn != plain : drawn == plain,what + ": circle " + i + (parts == null ? " has its ring" : " plain") + " (" + drawn + ")");
         }
      }

      // A map's icons where the local player at (x, y) turned `rot` puts them.
      private function checkMap(what:String, map:*, x:Number, y:Number, rot:Number, turning:Boolean) : void
      {
         var size:Point = map.getMapSize();
         var cx:Number = size.x / (2 * MAP_SIZE);
         var cy:Number = size.y / (2 * MAP_SIZE);
         var ox:Number = (MAP_X - MAP_SIZE) * cx;
         var oy:Number = (-MAP_Y - MAP_SIZE) * cy;
         var centred:Boolean = map.centerPlayer;
         var m:* = map.minimap;
         var turn:Number = turning ? int(rot * TO_DEGREES) : 0;
         var near:Function = function(a:Number, b:Number, by:Number = 0.06):Boolean { return Math.abs(a - b) <= by; };
         var angle:Function = function(a:Number, b:Number):Boolean { var d:Number = (a - b) % 360; if(d < 0) d += 360; return d < 0.01 || d > 359.99; };
         check(centred ? near(m.map_ground.x,-x * cx + ox) && near(m.map_ground.y,-y * cy + oy) : m.map_ground.x == 0 && m.map_ground.y == 0,
            what + ": the ground at " + m.map_ground.x + "," + m.map_ground.y);
         check(angle(m.rotation,turn) && (map.compass_border == null || angle(map.compass_border.rotation,turning ? m.rotation : 0)),what + ": the map turned " + m.rotation);
         check(angle(m.player.rotation,turning ? -m.rotation : -rot * TO_DEGREES),what + ": the local arrow turned " + m.player.rotation);
         if(!centred) check(near(m.player.x,-ox + x * cx) && near(m.player.y,-oy + y * cy),what + ": the local arrow at " + m.player.x + "," + m.player.y);
         var objectClass:Class = hudDomain.getDefinition("survarium.controls.MinimapObjectBasix") as Class;
         for each(var o:* in mapIcons(map))
         {
            var px:Number = centred ? o.xx * cx - x * cx : -ox + o.xx * cx;
            var py:Number = centred ? o.yy * cy - y * cy : -oy + o.yy * cy;
            var edge:Boolean = centred && o is objectClass && px * px + py * py > 11025;
            var placed:Boolean = edge ? near(Math.sqrt(o.x * o.x + o.y * o.y),105,0.1) && near(Math.atan2(o.y,o.x),Math.atan2(py,px),0.01)
               : near(o.x,px) && near(o.y,py);
            check(placed && angle(o.rotation,turning ? -m.rotation : 0),what + ": icon " + o.index + " at " + o.x + "," + o.y
               + (edge ? " (on the edge)" : "") + " turned " + o.rotation);
         }
      }

      // Each marker as a new one given only its last values draws it: place, scale, picture.
      private function checkMarkers(what:String, at:Array, metres:Number, progress:Number, inside:Boolean, owner:uint) : void
      {
         var markerClass:Class = iconsDomain.getDefinition("survarium.controls.ResearchMarker") as Class;
         var shown:Array = researchMarkers();
         check(shown.length == 3,what + ": three markers");
         for(var i:int = 0; i < 3; i++)
         {
            var m:* = shown[i];
            if(at[i] == null)
            {
               check(!m.visible,what + ": marker " + i + " hidden");
               continue;
            }
            var fresh:* = new markerClass();
            fresh.update(i,i == 2 ? owner : i,i == 2 ? 0 : 2,i == 2 ? progress : 0,i == 2 && progress > 0 ? 9000 : 0,i == 2 && inside,0,
               metres + 10 * i,false,i == 2 && progress > 0 ? 0 : 2);
            var a:String = picture(m);
            var b:String = picture(fresh);
            check(m.visible && m.x == at[i][0] && m.y == at[i][1] - 5 && m.scaleX == fresh.scaleX && m.scaleY == fresh.scaleY && a == b,
               what + ": marker " + i + " at " + m.x + "," + m.y + " x" + m.scaleX + " as a new one draws it (" + a + ", " + b + ")");
         }
      }

      // ---- the counts

      private function probe(domain:ApplicationDomain) : *
      {
         return domain.hasDefinition("Probe") ? domain.getDefinition("Probe") : null;
      }

      private function counts() : Object
      {
         var out:Object = {};
         for each(var p:* in [probe(hudDomain),probe(iconsDomain)])
         {
            for(var item:String in p.writes) out[item] = [int(p.writes[item]),int(p.redraws[item])];
         }
         return out;
      }

      // `scene`: `setup` once, then `frames` frames, `each` before each; the counts of the frames.
      private function measure(scene:String, setup:Function, frames:int, each:Function = null) : void
      {
         var before:Object;
         var from:int;
         var left:int = frames;
         var n:int = 0;
         then(function():* { setup(); return 10; });
         then(function():* {
            before = counts();
            from = frame;
            return function():Boolean
            {
               if(left == 0) return true;
               if(each != null) each(n++);
               left--;
               return false;
            };
         });
         then(function():* {
            var after:Object = counts();
            for(var item:String in after)
            {
               var was:Array = before[item] || [0,0];
               trace("REWRITES COUNT " + scene + " " + (frame - from) + " " + item + " " + (after[item][0] - was[0]) + " " + (after[item][1] - was[1]));
            }
            return 0;
         });
      }

      private function countPlan() : void
      {
         if(probe(hudDomain) == null || probe(iconsDomain) == null)
         {
            trace("REWRITES RESULT fail: count needs the movies instrument.py makes");
            return;
         }
         var crowd:Function = function(n:int, dx:Number, moving:int):Array
         {
            var out:Array = [player(0,0,-20 + dx,0,true)];
            for(var i:int = 1; i < 20; i++) out.push(player(i,i % 2,-60 + 6 * i + (i <= moving ? dx : 0),-50 + 5 * i));
            return out;
         };
         var objects:Array = [{id:1,type:"base",pos_x:-60,pos_y:20},{id:2,type:"base_enemy",pos_x:220,pos_y:-240},{id:3,type:"resupply",pos_x:10,pos_y:10}];
         // Research, the respawn countdown shown: nothing new, then a second's updates twice
         measure("research-still",function():void { matchStart(5); research(); hud.set_respawn_time("Respawn in 00:05"); },60);
         measure("research-changing",function():void { research(); },60,function(n:int):void
         {
            if(n % 30 == 0)
            {
               hud.set_respawn_time("Respawn in 00:0" + (4 - n / 30));
               hud.set_match_time("08:" + (31 - n / 30));
               research(10 + n);
            }
         });
         // Artifact Hunt: carried by an enemy, no wave; lying with its ring, its time and a wave
         measure("hunt-still",function():void { matchStart(13); hud.artefact_hunt_update.apply(null,hunt({phase:4,art:2,carrier:2,carrierTeam:1})); },60);
         measure("hunt-changing",function():void { hud.artefact_hunt_update.apply(null,hunt({phase:3,left:84500,whole:120000,art:1,x:25,y:-5,wave:9500,waveWhole:15000})); },60,
            function(n:int):void { if(n % 30 == 0) hud.set_match_time("08:" + (31 - n / 30)); });
         // Catch the Artifact: two lying, none returning; three returning
         measure("catch-still",function():void { matchStart(19); hud.catch_battery_update.apply(null,caught([[10,10,0],[-10,5,0]],[],0)); },60);
         measure("catch-changing",function():void { hud.catch_battery_update.apply(null,caught([[10,10,45500],[-10,5,30500],[0,0,20500]],[],60000)); },60,
            function(n:int):void { if(n % 30 == 0) hud.set_match_time("08:" + (31 - n / 30)); });
         // the corner map, turning, 20 players and 3 objects (50 updates of each kind, one a frame):
         // nothing moves; five others move; the local player moves and turns, five others move
         measure("map-still",function():void
         {
            matchStart(4);
            hud.set_rotable(true);
            hud.update_objects(objects);
            hud.update_local_player(-20,0,0.6,0);
            hud.update_players(crowd(0,0,0));
            hud.update_local_player(-20,0,0.6,0);
         },50,function(n:int):void { hud.update_local_player(-20,0,0.6,0); hud.update_players(crowd(n,0,0)); });
         measure("map-others",function():void {},50,function(n:int):void
         {
            hud.update_local_player(-20,0,0.6,0);
            hud.update_players(crowd(n,0.2 * n,5));
         });
         measure("map-moving",function():void {},50,function(n:int):void
         {
            hud.update_local_player(-20 + 0.2 * n,0,0.6 + 0.03 * n,0);
            hud.update_players(crowd(n,0.2 * n,5));
         });
         // Research's markers: the same values again (the exe's refresh); the camera turning
         measure("markers-still",function():void { markers([[400,300],[640,320],[900,280]]); },50,
            function(n:int):void { markers([[400,300],[640,320],[900,280]]); });
         measure("markers-changing",function():void {},50,
            function(n:int):void { markers([[400 + 3 * n,300],[640 + 3 * n,320],[900 + 3 * n,280]]); });
         then(function():* { trace("REWRITES RESULT pass"); return 0; });
      }
   }
}
