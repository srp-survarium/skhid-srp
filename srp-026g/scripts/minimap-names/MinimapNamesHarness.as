package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;

   // "Names on minimap" (exe patch 83's srp_minimap_names, docs/notes/tab-map-names.md) in the hud movie,
   // its own root fed as the game feeds a match: the map, the local player (0) and his team, teammates
   // 1, 2, 3 (his squad), an enemy 10 (listed: spotted), the Tab list's rows, root.srp_hud_options.
   // Checks:
   // - off (the default): no name on the corner minimap; Alt (show_map_names) changes only the Tab map;
   // - on: each icon of the corner minimap shows its place's name as the Tab map does with Alt (the same
   //   names: the teammates', the listed enemy's, never the local player's own), upright on a turning
   //   minimap; Alt and "Names on map" change only the Tab map; off again: none.
   // "MINIMAP SHOT on", then "MINIMAP SHOT off" for check.sh's screenshots; ends with "MINIMAP RESULT
   // pass" or "... fail: ...".
   public class MinimapNamesHarness extends Sprite
   {
      private var loader:Loader = new Loader();
      private var hud:*;
      private var failures:Array = [];
      private var phase:int = 0;
      private var frames:int = 0;

      private static const NAMES:Object = {0:"Hunter",1:"[wolf] Lynx",2:"Bear",3:"Elk",10:"Raven"};

      public function MinimapNamesHarness()
      {
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void { e.preventDefault(); failures.push(String(e.error)); trace("MINIMAP uncaught " + e.error); });
         loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void { stage.addChild(loader.content); });
         loader.load(new URLRequest("hud.swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,tick);
      }

      private function check(ok:Boolean, message:String) : void
      {
         trace("MINIMAP " + (ok ? "ok " : "FAIL ") + message);
         if(!ok) failures.push(message);
      }

      private static function player(id:int, team:uint, x:Number, y:Number, squad:Boolean = false) : Object
      {
         return {player_id:id,team:team,type:1,player_pos_x:x,player_pos_y:y,player_rotation_in_rad:0,
            is_local_player:id == 0,is_carrying_item:false,is_squad_player:squad};
      }

      private static function players() : Array
      {
         return [player(0,0,-20,0),player(1,0,-38,18),player(2,0,-4,24),player(3,0,-32,-22,true),player(10,1,6,-12)];
      }

      private static function rows() : Array
      {
         var out:Array = [];
         for(var id:String in NAMES)
         {
            out.push({id:int(id),name:NAMES[id],team:int(id) < 10 ? 1 : 2,kills:3,deaths:2,rank:30,score:30,ping:40});
         }
         return out;
      }

      // The names a map's icons show, by place (a visible label only).
      private function shown(minimap:*) : Object
      {
         var out:Object = {};
         var icons:DisplayObjectContainer = minimap.minimap._players;
         for(var i:int = 0; i < icons.numChildren; i++)
         {
            var icon:* = icons.getChildAt(i);
            for(var j:int = 0; j < icon.numChildren; j++)
            {
               var label:TextField = icon.getChildAt(j) as TextField;
               if(label != null && label.visible) out[icon.index] = label.text;
            }
         }
         return out;
      }

      private static function text(names:Object) : String
      {
         var out:Array = [];
         for(var id:String in names) out.push(id + ":" + names[id]);
         return out.sort().join(", ");
      }

      // The names every icon but the local player's shows: each place's.
      private static function every() : Object
      {
         var out:Object = {};
         for(var id:String in NAMES) if(id != "0") out[id] = NAMES[id];
         return out;
      }

      // Each shown name's label upright on the screen.
      private function upright(minimap:*) : Boolean
      {
         var icons:DisplayObjectContainer = minimap.minimap._players;
         for(var i:int = 0; i < icons.numChildren; i++)
         {
            var icon:* = icons.getChildAt(i);
            for(var j:int = 0; j < icon.numChildren; j++)
            {
               var label:TextField = icon.getChildAt(j) as TextField;
               if(label == null || !label.visible) continue;
               var m:* = label.transform.concatenatedMatrix;
               if(Math.abs(m.b) > 0.01 || Math.abs(m.c) > 0.01 || m.a <= 0) return false;
            }
         }
         return true;
      }

      private function tick(e:Event) : void
      {
         try
         {
            frames++;
            if(phase == 0)
            {
               if(loader.content == null || Object(loader.content).progress_indicator == null) return;
               hud = loader.content;
               hud.reset();
               hud.set_game_type(0);
               hud.set_minimap_props({map:"level_01"});
               hud.set_local_player("Hunter");
               hud.set_rotable(false);
               hud.update_local_player(-20,0,0.6,0);
               hud.update_players(players());
               hud.list_set_players(rows());
               hud.show_player_list(true);
               hud.update_local_player(-20,0,0.6,0);
               var corner:* = hud.minimap, tab:* = hud.player_list.minimap;
               check(text(shown(corner)) == "" && text(shown(tab)) == "","off by default: no names on either map");
               hud.show_map_names(true);
               check(text(shown(corner)) == "" && text(shown(tab)) == text(every()),
                  "off, Alt: the Tab map's names (" + text(shown(tab)) + "), none on the minimap");
               hud.show_map_names(false);
               hud.srp_hud_options(0,0,0,0,1);
               check(text(shown(corner)) == text(every()),"on: the minimap's names, the Tab map's with Alt (" + text(shown(corner)) + ")");
               check(text(shown(tab)) == "","on: the Tab map without Alt as it was");
               check(upright(corner),"on: each name upright");
               hud.show_map_names(true);
               check(text(shown(corner)) == text(every()) && text(shown(tab)) == text(every()),"on, Alt: both maps' names");
               hud.srp_hud_options(0,0,0,1,1);
               check(text(shown(corner)) == text(every()) && text(shown(tab)) == "",
                  "on, Names on map and Alt: the Tab map's hidden by Alt, the minimap's shown");
               hud.show_map_names(false);
               hud.srp_hud_options(0,0,0,0,1);
               hud.update_local_player(-20,0,1.4,0);
               hud.update_players(players());
               check(text(shown(corner)) == text(every()),"on: the names kept through an update");
               hud.show_player_list(false);
               phase = 1;
               frames = 0;
               return;
            }
            // the shots: on (Static minimap), on (a turning minimap), off
            if(phase == 1 && frames == 20)
            {
               trace("MINIMAP SHOT static");
               return;
            }
            if(phase == 1 && frames == 50)
            {
               hud.set_rotable(true);
               hud.update_local_player(-20,0,1.4,0);
               check(text(shown(hud.minimap)) == text(every()) && upright(hud.minimap),"on, a turning minimap: the names kept, upright");
               phase = 2;
               frames = 0;
               return;
            }
            if(phase == 2 && frames == 20)
            {
               trace("MINIMAP SHOT on");
               return;
            }
            if(phase == 2 && frames == 50)
            {
               hud.srp_hud_options(0,0,0,0,0);
               check(text(shown(hud.minimap)) == "","off again: no names on the minimap");
               phase = 3;
               frames = 0;
               return;
            }
            if(phase == 3 && frames == 20)
            {
               trace("MINIMAP SHOT off");
               return;
            }
            if(phase == 3 && frames == 50)
            {
               removeEventListener(Event.ENTER_FRAME,tick);
               trace(failures.length == 0 ? "MINIMAP RESULT pass" : "MINIMAP RESULT fail: " + failures.join("; "));
            }
         }
         catch(error:Error)
         {
            removeEventListener(Event.ENTER_FRAME,tick);
            trace("MINIMAP RESULT fail: " + error.getStackTrace());
         }
      }
   }
}
