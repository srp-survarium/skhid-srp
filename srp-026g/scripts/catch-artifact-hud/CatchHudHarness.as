package
{
   import flash.display.*;
   import flash.events.*;
   import flash.geom.Rectangle;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.utils.getQualifiedClassName;
   import flash.utils.getTimer;

   // Catch the Artifact's hud (mode 19, docs/notes/catch-the-battery.md "The hud and the messages")
   // with the hud movie's own root, fed as the game feeds it: a match's start (the map, the players),
   // then root.catch_battery_update with made-up states of 18 numbers (own, top, target, the lying
   // count, a return's whole ms, x, y, ms left of each lying artefact, the carried count and each
   // carrier's place). Checks the row under the timer (a circle a lying artefact), both minimaps
   // (Artifact Hunt's artefact point a lying one, the carriers' icons marked, the local arrow ringed
   // while he carries), the pickup offer in this mode, the mode notice (told shown) below the row,
   // that calls outside the contract change nothing, and that another mode after it shows none of
   // it. Each shown state is held while
   // check.sh takes its screenshot ("CATCH SHOT <name>"). Ends with "CATCH RESULT pass" or
   // "CATCH RESULT fail: ...".
   public class CatchHudHarness extends Sprite
   {
      private var loader:Loader = new Loader();
      private var hud:*;
      private var domain:ApplicationDomain;
      private var failures:Array = [];
      private var steps:Array = [];
      private var holding:int = 0;
      private var hold:Function = null;
      private var started:Boolean = false;

      private static const HOLD:int = 2500;
      private static const SETTLE:int = 800;
      private static const NOTICE:String =
         "FFA: Catch the Artifact\nFind the artifact and hold it: the first to hold it for 3 minutes in total wins!";

      // The hud's mode notice (survarium.modes.ModeNotice), a child of its root.
      private function notice() : *
      {
         for(var i:int = 0; i < hud.numChildren; i++)
            if(getQualifiedClassName(hud.getChildAt(i)) == "survarium.modes::ModeNotice") return hud.getChildAt(i);
         return null;
      }

      public function CatchHudHarness()
      {
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void
            {
               e.preventDefault();
               trace("CATCH uncaught " + e.error + (e.error is Error ? " " + Error(e.error).getStackTrace() : ""));
            });
         loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void { stage.addChild(loader.content); });
         loader.load(new URLRequest(loaderInfo.parameters.movie || "hud.swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,tick);
      }

      private function check(ok:Boolean, what:String) : void
      {
         trace("CATCH " + (ok ? "ok " : "FAIL ") + what);
         if(!ok) failures.push(what);
      }

      // The 18 numbers: `lying` [[x, y, left]...], `carriers` [place...].
      private static function values(own:int, top:int, lying:Array, carriers:Array, whole:Number = 60000) : Array
      {
         var out:Array = [own,top,120,lying.length,whole];
         for(var i:int = 0; i < 3; i++)
            out = out.concat(i < lying.length ? lying[i] : [0,0,0]);
         out.push(carriers.length);
         for(i = 0; i < 3; i++)
            out.push(i < carriers.length ? carriers[i] : 0);
         return out;
      }

      private function send(v:Array) : void
      {
         hud.catch_battery_update.apply(null,v);
      }

      // Every player his own side (a free-for-all's teams: 4 + place).
      private static function player(id:int, x:Number, y:Number, local:Boolean = false) : Object
      {
         return {player_id:id,team:4 + id,type:1,player_pos_x:x,player_pos_y:y,player_rotation_in_rad:0,
            is_local_player:local,is_carrying_item:false,is_squad_player:false};
      }

      private function matchStart() : void
      {
         hud.set_localization_data({st_pickup_item:"Pick up (E)",st_srp_hud_catch_artifact_start:NOTICE});
         hud.reset();
         hud.mode_notice(true);
         hud.set_game_type(19);
         hud.set_minimap_props({map:"level_01"});
         hud.show_game_info(true);
         hud.set_local_player("Catcher");
         hud.update_local_player(-20,0,0.6,0);
         hud.update_players([player(0,-20,0,true),player(1,-35,12),player(2,5,-25),player(3,40,-30)]);
         hud.set_match_time("12:10");
      }

      private function minimapState(minimap:*) : Object
      {
         var objects:Array = [];
         var rings:Array = [];
         var clip:DisplayObjectContainer = minimap.minimap;
         var playerClass:Class = domain.getDefinition("survarium.controls.MinimapObjectPlayer") as Class;
         for(var i:int = 0; i < clip.numChildren; i++)
         {
            var name:String = getQualifiedClassName(clip.getChildAt(i));
            if(name.indexOf("ArtefactMinimapPoint") >= 0 || name == "ArtifactArrow")
               objects.push(name.replace(/.*::/,""));
         }
         var players:DisplayObjectContainer = minimap.minimap._players;
         for(i = 0; i < players.numChildren; i++)
         {
            var icon:* = players.getChildAt(i);
            if(icon is playerClass && icon.carrying) rings.push(icon.index);
         }
         objects.sort();
         rings.sort();
         return {objects:objects.join(),rings:rings.join(),local:hasRing(minimap.minimap.player)};
      }

      private function hasRing(clip:DisplayObjectContainer) : Boolean
      {
         for(var i:int = 0; i < clip.numChildren; i++)
            if(getQualifiedClassName(clip.getChildAt(i)).indexOf("CarryRing") >= 0) return true;
         return false;
      }

      // The row's circles shown.
      private function pips() : int
      {
         var row:DisplayObjectContainer = hud.catchRow;
         var n:int = 0;
         for(var i:int = 0; i < row.numChildren; i++)
            if(row.getChildAt(i) is Sprite && row.getChildAt(i).visible) n++;
         return row.visible ? n : 0;
      }

      private function describe() : String
      {
         var m:Object = minimapState(hud.minimap);
         var t:Object = minimapState(hud.player_list.minimap);
         return "pips " + pips() + " corner " + m.objects + "/" + m.rings + "/" + m.local + " tab " + t.objects + "/" + t.rings;
      }

      private function shot(name:String, v:Array, checks:Function, also:Function = null) : void
      {
         steps.push(function():void
         {
            send(v);
            if(also != null) also();
            hold = function():void { send(v); };
            holding = getTimer() + SETTLE;
            steps.unshift(function():void
            {
               checks();
               trace("CATCH SHOT " + name);
               holding = getTimer() + HOLD;
            });
         });
      }

      private function plan() : void
      {
         var lying2:Array = [[25,-5,42000],[-50,30,9000]];
         shot("lying",values(12,40,lying2,[2]),function():void
         {
            var m:Object = minimapState(hud.minimap);
            var t:Object = minimapState(hud.player_list.minimap);
            check(pips() == 2,"two lying artefacts: two circles under the timer (" + describe() + ")");
            check(m.objects == "ArtefactMinimapPoint,ArtefactMinimapPoint" && t.objects == m.objects,
               "both lying artefacts as Artifact Hunt's on both maps, no battery arrow (" + describe() + ")");
            check(m.rings == "2" && t.rings == "2" && !m.local,"the carrier (place 2) marked on both maps, the viewer not (" + describe() + ")");
            check(hud.contextInfo.visible && hud.contextInfo.contextText.text == "Pick up (E)",
               "the pickup offer shows in this mode: " + hud.contextInfo.contextText.text);
            var mode:* = notice();
            check(mode != null && mode.visible && mode.label.text.split("\r").join("\n") == NOTICE,
               "the mode notice told shown: " + (mode == null ? "none" : mode.label.text));
            check(mode != null && mode.label.getBounds(stage).top >= hud.catchRow.getBounds(stage).bottom,
               "the mode notice below the row's circles");
         },function():void { hud.show_player_list(true); hud.show_artefact_offer("st_pickup_item"); });
         shot("you-carry",values(40,40,[[25,-5,42000]],[0,3]),function():void
         {
            var m:Object = minimapState(hud.minimap);
            check(pips() == 1,"one lying: one circle (" + describe() + ")");
            check(m.rings == "0,3" && m.local,"the viewer and place 3 carry: both marked, his arrow ringed (" + describe() + ")");
            check(!hud.contextInfo.visible || hud.contextInfo.contextText.text != "Pick up (E)","the offer hidden by an empty one");
         },function():void { hud.show_player_list(false); hud.show_artefact_offer(""); });
         steps.push(refusals);
         steps.push(otherMode);
      }

      private function refusals() : void
      {
         var before:String = describe();
         var good:Array = values(40,40,[[25,-5,42000]],[0,3]);
         hud.catch_battery_update.apply(null,good.slice(0,14));
         var dup:Array = values(0,40,[],[1,1]);
         hud.catch_battery_update.apply(null,dup);
         var many:Array = values(0,40,[[1,1,1000],[2,2,1000]],[1,2]);
         hud.catch_battery_update.apply(null,many);
         var past:Array = values(0,40,[],[20]);
         hud.catch_battery_update.apply(null,past);
         var junk:Array = values(0,40,[],[1]);
         junk[17] = 5;
         hud.catch_battery_update.apply(null,junk);
         check(describe() == before,"calls outside the contract refused, nothing changed (" + describe() + ")");
         send(values(0,40,[],[]));
         var m:Object = minimapState(hud.minimap);
         check(pips() == 0 && m.objects == "" && m.rings == "" && !m.local,"nothing lying, nobody carrying: nothing shown (" + describe() + ")");
      }

      private function otherMode() : void
      {
         send(values(40,40,[[25,-5,42000]],[0]));
         hud.reset();
         hud.set_game_type(8);
         hud.set_minimap_props({map:"level_01"});
         hud.update_local_player(-20,0,0.6,0);
         hud.update_players([player(0,-20,0,true),player(3,40,-30)]);
         var m:Object = minimapState(hud.minimap);
         check(!hud.catchRow.visible && m.objects == "" && m.rings == "" && !m.local,
            "Free for all after it: nothing of the mode (" + describe() + ")");
         check(!notice().visible,"Free for all after it: no mode notice");
         hud.set_game_type(20);
         hud.set_match_time("12:10");
         hud.progress_indicator.x = 0;
         stage.scaleMode = StageScaleMode.NO_SCALE;
         stage.align = StageAlign.TOP_LEFT;
         stage.dispatchEvent(new Event(Event.RESIZE));
         checkClock();
         stage.addEventListener(Event.RESIZE,onClockResize);
         steps = [];
      }

      private function onClockResize(event:Event) : void
      {
         checkClock();
         if(stage.stageWidth == 5120 && stage.stageHeight == 1440)
         {
            stage.removeEventListener(Event.RESIZE,onClockResize);
            trace("CATCH RESULT " + (failures.length ? "fail: " + failures.join("; ") : "pass"));
         }
      }

      private function checkClock() : void
      {
         var timer:Rectangle = hud.progress_indicator.match_time_2_tdm.getBounds(stage);
         check(Math.abs(timer.x + timer.width / 2 - stage.stageWidth / 2) <= 2,
            "Arms Race timer at " + (timer.x + timer.width / 2) + " on " + stage.stageWidth + "x" + stage.stageHeight);
      }

      private function tick(e:Event) : void
      {
         try
         {
            if(!started)
            {
               if(loader.content == null || Object(loader.content).progress_indicator == null) return;
               started = true;
               hud = loader.content;
               domain = loader.contentLoaderInfo.applicationDomain;
               matchStart();
               plan();
               return;
            }
            if(getTimer() < holding)
            {
               if(hold != null) hold();
               return;
            }
            if(steps.length) (steps.shift() as Function)();
         }
         catch(error:Error)
         {
            trace("CATCH RESULT fail: " + error + " " + error.getStackTrace());
            removeEventListener(Event.ENTER_FRAME,tick);
         }
      }
   }
}
