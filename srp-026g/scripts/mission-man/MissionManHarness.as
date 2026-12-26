package
{
   import flash.display.*;
   import flash.events.*;
   import flash.net.URLRequest;
   import flash.system.*;
   import flash.text.TextField;
   import flash.utils.getTimer;

   // root.mission_man(place, side, name) (docs/notes/client_patch.md, patch 600) in one of the three movies
   // that have made something of a place before it shows another man: -P movie=hud, player_icons or
   // replay_player. Each is told as the game tells it. "MAN SHOT <name>" for check.sh's pictures; ends with
   // "MAN RESULT pass" or "MAN RESULT fail: ...".
   public class MissionManHarness extends Sprite
   {
      private static const ALLY:uint = 1;
      private static const ENEMY:uint = 2;

      private var _loader:Loader = new Loader();
      private var _movie:String;
      private var _failures:Array = [];
      private var _steps:Array;
      private var _until:int = 0;

      public function MissionManHarness()
      {
         _movie = loaderInfo.parameters["movie"];
         _steps = _movie == "hud" ? hudSteps() : _movie == "player_icons" ? iconsSteps() : replaySteps();
         _loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,
            function(e:UncaughtErrorEvent):void { e.preventDefault(); _failures.push(String(e.error)); trace("MAN uncaught " + e.error); });
         _loader.contentLoaderInfo.addEventListener(Event.INIT,function(e:Event):void { stage.addChild(_loader.content); });
         _loader.load(new URLRequest(_movie + ".swf"),new LoaderContext(false,new ApplicationDomain()));
         addEventListener(Event.ENTER_FRAME,this.tick);
      }

      private function get movie() : *
      {
         return _loader.content;
      }

      private function ready() : Boolean
      {
         if(this.movie == null) return false;
         if(_movie == "hud") return this.movie.progress_indicator != null;
         if(_movie == "player_icons") return this.movie.iconControl != null;
         return this.movie.slider != null && this.movie.slider.thumb != null;
      }

      private function tick(e:Event) : void
      {
         if(!ready() || getTimer() < _until) return;
         if(_steps.length == 0)
         {
            removeEventListener(Event.ENTER_FRAME,this.tick);
            trace("MAN RESULT " + (_failures.length == 0 ? "pass" : "fail: " + _failures.join("; ")));
            return;
         }
         try
         {
            _steps.shift()();
         }
         catch(error:Error)
         {
            _failures.push(error.getStackTrace());
         }
         // the movie draws what it was told before the next step looks at it
         _until = Math.max(_until,getTimer() + 200);
      }

      private function shot(name:String) : void
      {
         trace("MAN SHOT " + name);
         _until = getTimer() + 2500;
      }

      private function check(what:String, got:String, wanted:String) : void
      {
         var good:Boolean = got == wanted;
         trace("MAN " + (good ? "ok " + what : "FAIL " + what + ": \"" + got + "\", wanted \"" + wanted + "\""));
         if(!good) _failures.push(what);
      }

      // The names of `known` that stand in a shown text field under `under`, sorted, a name once for each field.
      private function names(under:DisplayObject, known:Array) : String
      {
         var found:Array = [];
         collect(under,known,found);
         return found.sort().join(", ");
      }

      private function collect(under:DisplayObject, known:Array, found:Array) : void
      {
         if(under == null || !under.visible) return;
         var field:TextField = under as TextField;
         if(field != null && known.indexOf(field.text) != -1) found.push(field.text);
         var box:DisplayObjectContainer = under as DisplayObjectContainer;
         if(box == null) return;
         for(var i:int = 0; i < box.numChildren; i++) collect(box.getChildAt(i),known,found);
      }

      // The HUD's Tab list, its map and the corner minimap.

      private static const HUD_NAMES:Array = ["Hunter","Walker","Raider","Scout","Trader","Stranger"];

      // A mission's Tab list: the players' rows, then those of the mission's own men.
      private static const PLAYERS:Array = ["Archer","Baker","Cooper"];
      private static const OWN_MEN:Array = ["Hawk","Soldier Ash","Soldier Birch"];

      // The players' column as drawn, each row from the top: its name and, after a colon, the counts it shows.
      private function column() : String
      {
         var list:* = movie.player_list.players.team2list;
         var rows:Array = [];
         for(var i:int = 0; i < list.rowCount; i++)
         {
            var row:* = list.getRendererAt(i);
            if(row == null || !row.visible || row.ui_name.text == "") continue;
            var counts:Array = [];
            for each(var field:* in [row.ui_kills,row.ui_deaths,row.ui_rank,row.ui_score,row.ui_ping,row.ui_artifacts])
            {
               if(field != null && field.visible && field.text != "") counts.push(field.text);
            }
            rows.push(row.ui_name.text + (counts.length ? ":" + counts.join("/") : ""));
         }
         return rows.join(", ");
      }

      private function hasCounts(of:Array) : String
      {
         var drawn:Array = column().split(", ");
         return drawn.map(function(row:String, i:int, a:Array):String
         {
            var name:String = row.split(":")[0];
            return of.indexOf(name) == -1 ? "" : name + (row.indexOf(":") == -1 ? " bare" : " counted");
         }).filter(function(row:String, i:int, a:Array):Boolean { return row != ""; }).join(", ");
      }

      // A mission with `players` of the players and its own men at places 3 to 5: told of them before the list is
      // made, as a game that has just come in is, or after it.
      private function missionSteps(players:int, toldFirst:Boolean) : Array
      {
         var told:Function = function():void
         {
            for(var i:int = 0; i < OWN_MEN.length; i++) movie.mission_man(3 + i,ALLY,OWN_MEN[i]);
         };
         var made:Function = function():void
         {
            var rows:Array = [];
            for(var i:int = 0; i < players; i++) rows.push(row(i,PLAYERS[i],ALLY));
            for(i = 0; i < OWN_MEN.length; i++)
            {
               // more counted than any player: it must not lift a man over the players
               var man:Object = row(3 + i,OWN_MEN[i],ALLY);
               man.kills = man.rank = man.score = 90;
               rows.push(man);
            }
            movie.list_set_players(rows);
         };
         var wanted:Function = function():String
         {
            var all:Array = [];
            for(var i:int = 0; i < players; i++) all.push(PLAYERS[i] + " counted");
            for each(var name:String in OWN_MEN) all.push(name + " bare");
            return all.join(", ");
         };
         return [
            function():void
            {
               movie.reset();
               movie.set_game_type(200);
               movie.set_local_player("Archer");
               if(toldFirst) told();
               made();
               if(!toldFirst) told();
               movie.show_player_list(true);
            },
            function():void
            {
               check(players + " players: theirs counted and first, the mission's men names alone",
                  hasCounts(PLAYERS.concat(OWN_MEN)),wanted());
               trace("MAN drawn " + column());
               movie.list_update_player({id:3,kills:99,deaths:1,ping:20,rank:99,score:99});
            },
            function():void
            {
               check("an update of one of the mission's men shows nothing",hasCounts(PLAYERS.concat(OWN_MEN)),wanted());
               shot(players == 1 ? "tab-one" : "tab-three");
            }];
      }

      private static function row(id:int, name:String, team:uint) : Object
      {
         return {id:id,name:name,team:team,kills:3,deaths:2,rank:30,score:30,ping:40};
      }

      private static function dot(id:int, team:uint, x:Number, y:Number) : Object
      {
         return {player_id:id,team:team,type:1,player_pos_x:x,player_pos_y:y,player_rotation_in_rad:0,
            is_local_player:id == 0,is_carrying_item:false,is_squad_player:false};
      }

      private function hudSteps() : Array
      {
         var list:Function = function(column:int) : String
         {
            var players:* = movie.player_list.players;
            return names(column == ALLY ? players.team1list : players.team2list,HUD_NAMES);
         };
         var maps:Function = function(place:int) : String
         {
            return movie.minimap.nameOf(place) + " / " + movie.player_list.minimap.nameOf(place);
         };
         return [
            function():void
            {
               movie.reset();
               movie.set_game_type(0);
               movie.set_minimap_props({map:"level_01"});
               movie.set_local_player("Hunter");
               movie.update_local_player(-20,0,0.6,0);
               movie.update_players([dot(0,0,-20,0),dot(1,0,-38,18),dot(2,1,6,-12)]);
               movie.list_set_players([row(0,"Hunter",ALLY),row(1,"Walker",ALLY),row(2,"Raider",ENEMY)]);
               movie.show_player_list(true);
               movie.show_map_names(true);
            },
            function():void
            {
               check("the list as the game made it",list(ALLY) + " | " + list(ENEMY),"Hunter, Walker | Raider");
               shot("hud-before");
            },
            // the game's next frame has his new side for the maps
            function():void { movie.mission_man(2,ALLY,"Scout"); movie.update_players([dot(0,0,-20,0),dot(1,0,-38,18),dot(2,0,6,-12)]); },
            function():void
            {
               check("another man, now a friend: his row has moved and is renamed",list(ALLY) + " | " + list(ENEMY),
                  "Hunter, Scout, Walker | ");
               check("both maps have his name",maps(2),"Scout / Scout");
               check("the Tab map writes it",names(movie.player_list.minimap,HUD_NAMES),"Scout, Walker");
               shot("hud-after");
            },
            function():void { movie.mission_man(1,ENEMY,"Trader"); movie.mission_man(7,ENEMY,"Stranger"); },
            function():void
            {
               check("a second change; a place without a row adds none",list(ALLY) + " | " + list(ENEMY),
                  "Hunter, Scout | Trader");
               check("the other map name",maps(1) + " | " + maps(7),"Trader / Trader |  / ");
            },
            function():void { movie.list_set_players([row(0,"Hunter",ALLY),row(2,"Stranger",ENEMY)]); movie.mission_man(2,ALLY,"Walker"); },
            function():void { check("a list made later is the one changed",list(ALLY) + " | " + list(ENEMY),"Hunter, Walker | "); }]
            .concat(missionSteps(1,true),
               // out of the mission: its men are forgotten and the next one's places are its own
               [function():void { movie.set_game_type(0); }],
               missionSteps(3,false));
      }

      // The icons over the players' heads.

      private static const ICON_NAMES:Array = ["Walker","Raider","Scout","Trader","Stranger"];

      private function icon(place:uint, name:String, x:Number) : void
      {
         movie.create_player_icon(place,0,1);
         movie.set_player_icon_name(place,name);
         movie.set_player_icon_pos(place,x,300,1);
      }

      // As each frame of the game's: every icon is asked to show.
      private function frame(places:Array) : void
      {
         for each(var place:uint in places) movie.set_player_icon_visible(place,true);
      }

      private function marker(place:uint) : String
      {
         var made:* = movie.iconControl.markersById[place];
         return made.textField.text + (made.visible ? " shown" : " hidden");
      }

      private function arrows(places:Array) : String
      {
         return places.map(function(place:uint, i:int, a:Array):String
         {
            return String(movie.iconControl.markersById[place].icon.currentFrame);
         }).join(" ");
      }

      // The game's marker type is the kit's class (0..11, four frames each of an arrow, a diamond and a square). A mission's man, a friend or
      // an enemy, carries the arrow whatever it is; a player's stays as the game gives it. Places 1 and 5 are told as
      // a mission's men above, 7 is told before its icon is made, 8 is a player.
      private function kitSteps() : Array
      {
         var steps:Array = [
            function():void { movie.mission_man(7,ALLY,"Scout"); icon(7,"Scout",200); icon(8,"Walker",300); }];
         for(var type:uint = 0; type < 12; type++)
         {
            steps.push(kitStep(type));
         }
         steps.push(function():void { movie.mission_man(8,ALLY,"Walker"); },
            function():void { check("told a mission's man after the type: the arrow",arrows([8]),"1"); });
         return steps;
      }

      private function kitStep(type:uint) : Function
      {
         return function():void
         {
            for each(var place:uint in [1,5,7,8]) movie.set_player_icon_type(place,type);
            check("kit type " + type + ": mission men keep the arrow, the player his class",
               arrows([1,5,7,8]),"1 1 1 " + (type + 1));
         };
      }

      private function iconsSteps() : Array
      {
         return [
            function():void
            {
               icon(1,"Walker",400);
               icon(2,"Raider",800);
               movie.set_enemy_icon_ids([2]);
               frame([1,2]);
            },
            function():void
            {
               check("a friend's icon shows, an enemy's does not",marker(1) + ", " + marker(2),"Walker shown, Raider hidden");
               shot("icons-before");
            },
            function():void { movie.mission_man(2,ALLY,"Scout"); frame([1,2]); },
            function():void
            {
               check("another man, now a friend: off the enemy list, renamed",marker(1) + ", " + marker(2),
                  "Walker shown, Scout shown");
               shot("icons-after");
            },
            function():void { movie.mission_man(1,ENEMY,"Trader"); frame([1,2]); },
            function():void { check("a friend's body lent to an enemy",marker(1) + ", " + marker(2),"Trader hidden, Scout shown"); },
            function():void { movie.mission_man(5,ENEMY,"Stranger"); icon(5,"Stranger",600); frame([5]); },
            function():void { check("told before the icon is made",marker(5),"Stranger hidden"); },
            function():void { movie.mission_man(5,ALLY,"Walker"); frame([5]); },
            function():void { check("and then a friend again",marker(5),"Walker shown"); }].concat(kitSteps());
      }

      // A replay's players bar.

      private static const REPLAY_NAMES:Array = ["Hunter","Walker","Raider","Scout","Trader"];

      private static function viewed(id:int, name:String, team:uint) : Object
      {
         return {id:id,name:name,team:team};
      }

      private function bar() : String
      {
         return names(movie.playersBar,REPLAY_NAMES);
      }

      // Where the free view's button stands, and whether it covers any of the players bar.
      private function freeView() : String
      {
         var button:* = movie.freeViewButton;
         return button.x + "," + button.y
            + (button.getBounds(stage).intersects(movie.playersBar.getBounds(stage)) ? " over the bar" : "");
      }

      private function replaySteps() : Array
      {
         var free:String = null;
         return [
            function():void
            {
               movie.set_match_time(1000);
               movie.set_markers_list([]);
               movie.set_players_list([viewed(0,"Hunter",ALLY),viewed(1,"Walker",ALLY),viewed(2,"Raider",ENEMY)]);
            },
            function():void { check("the bar as the game made it",bar(),"Hunter, Raider, Walker"); free = freeView(); shot("replay-before"); },
            function():void { movie.mission_man(2,ALLY,"Scout"); },
            function():void { check("another man: his button is renamed",bar(),"Hunter, Scout, Walker");
               check("the free view's button stays, off the bar",freeView(),free); shot("replay-after"); },
            function():void { movie.mission_man(1,ENEMY,"Trader"); movie.mission_man(2,ENEMY,"Trader"); },
            function():void
            {
               check("two bodies of one name keep a button each",bar(),"Hunter, Trader, Trader");
               shot("replay-namesakes");
            }];
      }
   }
}
