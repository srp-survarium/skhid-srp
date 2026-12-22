package
{
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.text.TextField;

   // A room's size in the lobby movie (srp's RoomSize): the Player vs Bots size menu and the rooms
   // window, with the movie's own match settings (the top bar's, their bot-match menus made as the
   // game makes them) and rooms window, told what the server tells them.
   // - The status header with Free for All's sizes as its last two fields (`8.10;10`) and the same
   //   header without them: a team mode's size list ("6 vs 6", "8 vs 8"), its choice, the mode and map
   //   menus and the hint are the same with both;
   // - the new movie: a free-for-all's mode lists Free for All's sizes ("8 players", "10 players"),
   //   its default first, and its own hint; each kind of sides keeps its own choice as the mode
   //   changes back and forth; with the header without them its list is empty;
   // - an old movie (no RoomsText.sides, the base commit's): the team menus as above, both headers;
   // - every language: the two size names have their number and fit the size menu's field;
   // - the rooms window: a room's state without `Z` draws as before ("8 v 8" on an open room's info
   //   line, a private room's two teams); with `Z;10` the new movie says "10 players" and draws one
   //   list of 10 places, an old one draws as without it;
   // - the rooms list: a room whose row ends with its match's players in all counts them
   //   ("3 (+7) / 10"), any other two sides of its size; an old movie counts two sides for both.
   // Prints "SIZES ..." lines (trace) and ends with "SIZES RESULT pass" or "SIZES RESULT fail: ...".
   public class RoomSizesHarness extends Sprite
   {
      private static const STATUS:int = 2050000000;

      private static const ROOMS_LIST:int = 2060000000;

      private static const ROOM_STATE:int = 2060000001;

      private static const HEADER:String = "B1;0;5;15;6.8;8;61;0;5";

      private static const FFA:String = ";8.10;10";

      // Rudnya's batteries and Team Deathmatch, and a free-for-all map (mode 8).
      private static const MAPS:Array = ["61;1;2;5", "117;1;4;5", "300;1;8;5"];

      private static const BATTERIES:int = 2;

      private static const FREE_FOR_ALL:int = 8;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var settings:*;

      private var section:DisplayObjectContainer;

      private var menus:Array = [];

      private var old:Boolean;

      private var failures:Array = [];

      private var frames:int = 0;

      public function RoomSizesHarness()
      {
         var movie:String = loaderInfo.parameters.movie || "lobby_menu.swf";
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         // the lobby's own root fails outside the game (no exe): its parts are made here
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
            if(frames > 0)
               trace("SIZES error " + e.error);
         });
         loader.load(new URLRequest(movie),new LoaderContext(false,new ApplicationDomain()));
      }

      private function loaded(e:Event) : void
      {
         var step:String = "the classes";
         try
         {
            domain = loader.contentLoaderInfo.applicationDomain;
            old = !Object(domain.getDefinition("survarium.rooms.RoomsText")).hasOwnProperty("sides");
            trace("SIZES movie " + (loaderInfo.parameters.movie || "lobby_menu.swf") + ": " + (old ? "an old one (no RoomsText.sides)" : "this one"));
            addChild(loader);
            step = "the top bar";
            var status:* = new (domain.getDefinition("SrvTopMenuContainer") as Class)();
            loader.content["statusPanel"] = status;
            DisplayObjectContainer(loader.content).addChild(status);
            settings = status.matchSettings;
            // The match settings wire their bot-match menus on a render this stage does not give,
            // and take their texts after it (with texts first, their constructor stops at them).
            settings.dispatchEvent(new Event(Event.RENDER));
            step = "the texts";
            text("english");
            section = settings.getChildByName("pvbGame") as DisplayObjectContainer;
            var Dropdown:Class = domain.getDefinition("scaleform.clik.controls.DropdownMenu") as Class;
            for(var i:int = 0; section != null && i < section.numChildren; i++)
            {
               if(section.getChildAt(i) is Dropdown)
                  menus.push(section.getChildAt(i));
            }
            if(menus.length < 3)
            {
               finish("fail: the match settings have no bot-match menus (" + section + ", " + menus.length + ")");
               return;
            }
         }
         catch(err:Error)
         {
            finish("fail: " + step + ": " + err);
            return;
         }
         addEventListener(Event.ENTER_FRAME,this.onFrame);
      }

      // The CLIK parts lay themselves out over a few frames first.
      private function onFrame(e:Event) : void
      {
         if(++frames < 10)
            return;
         removeEventListener(Event.ENTER_FRAME,this.onFrame);
         try
         {
            checkSizeMenu();
            checkLanguages();
            checkRooms();
         }
         catch(err:Error)
         {
            failures.push("threw: " + err + " " + err.getStackTrace());
         }
         finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
      }

      private function text(language:String) : void
      {
         domain.getDefinition("survarium.data.LocalizationData").setData(HarnessText.DATA[language]);
      }

      private function say(key:String) : String
      {
         return String(HarnessText.DATA.english[key]);
      }

      private function expect(what:String, ok:Boolean) : void
      {
         trace("SIZES " + what + ": " + (ok ? "yes" : "NO"));
         if(!ok)
            failures.push(what);
      }

      private function same(what:String, got:String, want:String) : void
      {
         trace("SIZES " + what + ": " + got + (got == want ? "" : " (NOT " + want + ")"));
         if(got != want)
            failures.push(what + ": " + got + ", not " + want);
      }

      // The status as the server answers it: the header, a row a map.
      private function tell(header:String) : void
      {
         var rows:Array = [{"nickname":header,"place":STATUS,"ranking":0,"ranking_diff":0}];
         for(var i:int = 0; i < MAPS.length; i++)
            rows.push({"nickname":MAPS[i],"place":STATUS + 1 + i,"ranking":0,"ranking_diff":0});
         domain.getDefinition("survarium.gsearch.MatchMakingSettings").pvbTake(rows);
      }

      // A menu's rows (their labels) and the one chosen: "a, b, [c]".
      private function shown(menu:*) : String
      {
         var out:Array = [];
         var rows:* = menu.dataProvider;
         for(var i:int = 0; rows != null && i < rows.length; i++)
            out.push(i == menu.selectedIndex ? "[" + rows[i].label + "]" : String(rows[i].label));
         return out.join(", ");
      }

      // The menus as the player sees them, and the radio's hint.
      private function state() : String
      {
         return "sizes " + shown(menus[0]) + " | modes " + shown(menus[1]) + " | maps " + shown(menus[2])
            + " | hint " + section["checkBoxTrainingBattle"].data.name;
      }

      // A row chosen in a menu, as the player chooses it (the menu's index change).
      private function choose(menu:*, at:int) : void
      {
         var ListEvent:Class = domain.getDefinition("scaleform.clik.events.ListEvent") as Class;
         menu.selectedIndex = at;
         menu.dispatchEvent(new ListEvent("listIndexChange",true,false,at));
      }

      private function chooseMode(mode:int) : Boolean
      {
         var rows:* = menus[1].dataProvider;
         for(var i:int = 0; i < rows.length; i++)
         {
            if(int(rows[i].id) == mode)
            {
               choose(menus[1],i);
               return true;
            }
         }
         return false;
      }

      private function chooseSize(label:String) : void
      {
         var rows:* = menus[0].dataProvider;
         for(var i:int = 0; i < rows.length; i++)
         {
            if(rows[i].label == label)
               choose(menus[0],i);
         }
      }

      private function checkSizeMenu() : void
      {
         var teamHint:String = say("st_srp_pvb_hint");
         // The team modes: the same menus with the header of before and with Free for All's sizes.
         tell(HEADER);
         var before:String = state();
         same("a team mode, the header of before: its sizes",shown(menus[0]),"6 vs 6, [8 vs 8]");
         same("a team mode, the header of before: its hint",section["checkBoxTrainingBattle"].data.name,teamHint);
         expect("the menus offer a mode and a map",menus[1].dataProvider.length == 3 && menus[2].dataProvider.length == 1);
         tell(HEADER + FFA);
         same("a team mode, with Free for All's sizes: every menu and the hint as before",state(),before);
         chooseSize("6 vs 6");
         same("a team size chosen",shown(menus[0]),"[6 vs 6], 8 vs 8");
         tell(HEADER + FFA);
         same("a team size chosen, the next status",shown(menus[0]),"[6 vs 6], 8 vs 8");
         if(old)
            return;
         expect("the free-for-all's mode is in the menu",chooseMode(FREE_FOR_ALL));
         same("a free-for-all's sizes, its default first",shown(menus[0]),"8 players, [10 players]");
         same("a free-for-all's hint",section["checkBoxTrainingBattle"].data.name,say("st_srp_pvb_hint_ffa"));
         chooseSize("8 players");
         chooseMode(BATTERIES);
         same("back to a team mode: its own choice",shown(menus[0]),"[6 vs 6], 8 vs 8");
         same("back to a team mode: its hint",section["checkBoxTrainingBattle"].data.name,teamHint);
         chooseMode(FREE_FOR_ALL);
         same("back to the free-for-all: its own choice",shown(menus[0]),"[8 players], 10 players");
         tell(HEADER);
         same("a free-for-all with the header of before: no size",shown(menus[0]),"");
         // A list without the size chosen takes its default, as the team list always has.
         tell(HEADER + FFA);
         same("a free-for-all, Free for All's sizes again: the default",shown(menus[0]),"8 players, [10 players]");
         chooseMode(BATTERIES);
      }

      // Every language: the size names with their number, inside the size menu's field.
      private function checkLanguages() : void
      {
         var field:TextField = menus[0].textField as TextField;
         for each(var language:String in HarnessText.LANGUAGES)
         {
            text(language);
            settings.pvbHookLocal();
            var labels:Array = [];
            for each(var mode:int in old ? [BATTERIES] : [BATTERIES,FREE_FOR_ALL])
            {
               chooseMode(mode);
               var rows:* = menus[0].dataProvider;
               for(var i:int = 0; i < rows.length; i++)
                  labels.push(String(rows[i].label));
            }
            var wide:Array = [];
            for each(var label:String in labels)
            {
               if(label.indexOf("%") >= 0 || !/[0-9]/.test(label))
                  failures.push(language + ": \"" + label + "\" has no number");
               if(field != null)
               {
                  var was:String = field.text;
                  field.text = label;
                  if(field.textWidth + 4 > field.width)
                     wide.push(label + " " + int(field.textWidth) + " > " + int(field.width - 4));
                  field.text = was;
               }
            }
            trace("SIZES " + language + ": " + labels.join(", ") + (wide.length > 0 ? " OVERFLOW " + wide.join(", ") : ""));
            if(wide.length > 0)
               failures.push(language + ": " + wide.join(", ") + " wider than the size menu");
            chooseMode(BATTERIES);
         }
         if(field == null)
            failures.push("the size menu has no text field to measure");
         text("english");
         settings.pvbHookLocal();
      }

      // The rooms window told a room's state: `extra` rows after its head, cards and members.
      private function room(win:*, Win:*, key:int, pin:Boolean, extra:Array, mixed:Boolean = false) : String
      {
         var head:String = ["S1","R",key,3,pin ? 0 : 15,8,30,0,0,1,1,1,key,pin ? 1 : 0,0,1,0].join(";") + (mixed ? ";0;4" : "");
         var names:Array = [head,"C;0;300;0;0;8","P;0;3;1;1;0;0;0;Alice"];
         names = names.concat(extra);
         answer(Win,ROOM_STATE,names);
         var texts:Array = [];
         collect(win,texts);
         return texts.join(" | ");
      }

      private static function answer(Win:*, start:int, names:Array) : void
      {
         var rows:Array = [];
         for(var r:int = 0; r < names.length; r++)
            rows.push({"place":start + r,"nickname":names[r]});
         Win.take(rows);
      }

      private function checkList(win:*, Win:*) : void
      {
         answer(Win,ROOM_STATE,["S1;N;0;0;0"]);
         answer(Win,ROOMS_LIST,["S1;L;2;0","1001;3;15;8;3;2;65;300;0;Alone;7;10;10","1002;3;15;8;3;2;65;61;0;Teams;7;10"]);
         var out:Array = [];
         collect(win,out);
         var texts:String = out.join(" | ");
         trace("SIZES the rooms list: " + texts);
         expect("the list has both rooms",texts.indexOf("Alone") >= 0 && texts.indexOf("Teams") >= 0);
         expect("the list counts a match of two teams by its sides",texts.indexOf("3 (+7) / 16") >= 0);
         // A movie before the row's last field: made before reason 9 of a join, which came with it.
         var before:Boolean = domain.getDefinition("survarium.rooms.RoomsText").joinWhyText(9) == "";
         expect("the list counts a match where each plays alone " + (before ? "by its sides, as every match before" : "in all"),
            (texts.indexOf("3 (+7) / 10") >= 0) == !before);
      }

      private function collect(box:DisplayObjectContainer, out:Array) : void
      {
         for(var i:int = 0; i < box.numChildren; i++)
         {
            var child:DisplayObject = box.getChildAt(i);
            if(!child.visible)
               continue;
            if(child is TextField && TextField(child).text != "")
               out.push(TextField(child).text);
            else if(child is DisplayObjectContainer)
               collect(DisplayObjectContainer(child),out);
         }
      }

      private static function count(texts:String, word:String) : int
      {
         return texts.split(word).length - 1;
      }

      private function checkRooms() : void
      {
         var Win:* = domain.getDefinition("survarium.rooms.RoomsWindow");
         var panel:* = new (domain.getDefinition("SrvBottomPanel") as Class)();
         panel.y = 700;
         var win:* = new Win(panel);
         Win.me = win;
         addChild(win);
         var players:String = String(HarnessText.DATA.english["st_srp_pvb_players"]).replace("%1$s","10");
         var team:String = say("st_srp_rooms_team_1").toUpperCase();
         // An open room: "8 v 8", its free-for-all with bots "10 players".
         var open:String = room(win,Win,1001,false,["L;0"]);
         trace("SIZES open room: " + open);
         expect("an open room says 8 v 8",open.indexOf("8 v 8") >= 0 && open.indexOf(players) < 0);
         var ownOpen:String = room(win,Win,1001,false,["L;0","Z;10"]);
         trace("SIZES open room, Z;10: " + ownOpen);
         if(old)
            expect("an old movie skips Z: as before",ownOpen == open);
         else
         {
            expect("an own-sides match says 10 players, no N v N",ownOpen.indexOf(players) >= 0 && ownOpen.indexOf(" v ") < 0);
            expect("an own-sides match: 9 BOT places after its member",count(ownOpen,"BOT") - count(open,"BOT") == 9);
         }
         // A private room with bots: its two teams; with Z one list.
         var bots:String = room(win,Win,1002,true,["A;0","B","L;0"]);
         trace("SIZES private room with bots: " + bots);
         expect("a private room with bots has its two teams",bots.indexOf(team) >= 0 && bots.indexOf(players) < 0);
         var ownBots:String = room(win,Win,1002,true,["A;0","B","L;0","Z;10"]);
         trace("SIZES private room with bots, Z;10: " + ownBots);
         if(old)
            expect("an old movie skips Z: as before",ownBots == bots);
         else
         {
            expect("a private own-sides match says 10 players and has no teams",ownBots.indexOf(players) >= 0 && ownBots.indexOf(team) < 0);
            expect("a private own-sides match: 9 BOT places after its member",count(ownBots,"BOT") - count(bots,"BOT") == 9);
         }
         // The counts of a waiting room: its banner and, with the window hidden, the Rooms tab's label
         // (the top bar's, RoomsWindow.topMenu): two sides of 8 without Z, 10 in all with it, and no
         // "/ 16" left in the window then.
         var top:* = new (domain.getDefinition("SrvTopMenu") as Class)();
         var DataProvider:Class = domain.getDefinition("scaleform.clik.data.DataProvider") as Class;
         top.tabPage.dataProvider = new DataProvider([{},{},{},{},{},{},{}]);
         Win.topMenu = top;
         var mapTab:int = top.MAP_INDEX;
         for each(var mixed:Boolean in [false,true])
         {
            var what:String = mixed ? "a mixed open room, waiting" : "a private room with bots, waiting";
            var key:int = mixed ? 1003 : 1002;
            var rows:Array = mixed ? ["L;0"] : ["A;0","B","L;0"];
            var plain:String = room(win,Win,key,!mixed,rows,mixed);
            var plainTab:String = tab(win,Win,key,!mixed,rows,mixed,top,mapTab);
            var own:String = room(win,Win,key,!mixed,rows.concat(["Z;10"]),mixed);
            var ownTab:String = tab(win,Win,key,!mixed,rows.concat(["Z;10"]),mixed,top,mapTab);
            trace("SIZES " + what + ": tab \"" + plainTab + "\", with Z;10 \"" + ownTab + "\"");
            expect(what + ": banner and tab 1 / 16",plain.indexOf("1 / 16") >= 0 && /1\/16$/.test(plainTab));
            if(old)
               expect(what + ", Z;10: an old movie as before",own == plain && ownTab == plainTab);
            else
            {
               expect(what + ", Z;10: banner 1 / 10",own.indexOf("1 / 10") >= 0);
               expect(what + ", Z;10: tab 1/10",/1\/10$/.test(ownTab));
               expect(what + ", Z;10: no / 16 left in the window",own.indexOf("/ 16") < 0);
            }
         }
         checkList(win,Win);
      }

      // The Rooms tab's label for a room's state, the window hidden (its count shows then; the window
      // names the tab each frame, retitle at once).
      private function tab(win:*, Win:*, key:int, pin:Boolean, extra:Array, mixed:Boolean, top:*, at:int) : String
      {
         room(win,Win,key,pin,extra,mixed);
         win.show(false);
         room(win,Win,key,pin,extra,mixed);
         win.retitle();
         var label:String = String(top.tabPage.dataProvider[at].name);
         win.show(true);
         return label;
      }

      private function finish(result:String) : void
      {
         trace("SIZES RESULT " + result);
      }
   }
}
