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

   // A room's size in the lobby movie (srp's RoomSize): its own rooms window, told what the server
   // tells it.
   // - a room's state without `Z`: "8 vs 8" on an open room's info line, a private room's two teams;
   //   with `Z;10` it says "10 players" and draws one list of 10 places;
   // - the rooms list: a room whose row ends with its match's players in all counts them
   //   ("3 (+7) / 10"), any other two sides of its size;
   // - every language: the two size names ("8 vs 8", "10 players") have their numbers.
   // Prints "SIZES ..." lines (trace) and ends with "SIZES RESULT pass" or "SIZES RESULT fail: ...".
   public class RoomSizesHarness extends Sprite
   {
      private static const ROOMS_LIST:int = 2060000000;

      private static const ROOM_STATE:int = 2060000001;

      private var loader:Loader = new Loader();

      private var domain:ApplicationDomain;

      private var failures:Array = [];

      public function RoomSizesHarness()
      {
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.ready);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         // the lobby's own root fails outside the game (no exe): only its classes are used
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
         });
         loader.load(new URLRequest(loaderInfo.parameters.movie || "lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function ready(e:Event) : void
      {
         domain = loader.contentLoaderInfo.applicationDomain;
         try
         {
            checkLanguages();
            checkRooms();
         }
         catch(err:Error)
         {
            failures.push("threw: " + err + " " + err.getStackTrace());
         }
         finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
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

      private function checkLanguages() : void
      {
         var Loc:* = domain.getDefinition("survarium.data.LocalizationData");
         for each(var language:String in HarnessText.LANGUAGES)
         {
            Loc.setData(HarnessText.DATA[language]);
            var labels:Array = [Loc.format("st_srp_pvb_team_size",8,8),Loc.format("st_srp_pvb_players",10)];
            trace("SIZES " + language + ": " + labels.join(", "));
            if(labels.join().indexOf("%") >= 0 || String(labels[0]).split("8").length != 3 || String(labels[1]).indexOf("10") < 0)
               failures.push(language + ": \"" + labels.join("\", \"") + "\" without its numbers");
         }
         Loc.setData(HarnessText.DATA.english);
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
         expect("the list counts a match where each plays alone in all",texts.indexOf("3 (+7) / 10") >= 0);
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
         var teams:String = String(HarnessText.DATA.english["st_srp_pvb_team_size"]).replace("%1$s","8").replace("%2$s","8");
         var team:String = say("st_srp_rooms_team_1").toUpperCase();
         // An open room: "8 vs 8", its free-for-all with bots "10 players".
         var open:String = room(win,Win,1001,false,["L;0"]);
         trace("SIZES open room: " + open);
         expect("an open room says " + teams,open.indexOf(teams) >= 0 && open.indexOf(players) < 0);
         var ownOpen:String = room(win,Win,1001,false,["L;0","Z;10"]);
         trace("SIZES open room, Z;10: " + ownOpen);
         expect("an own-sides match says 10 players, not " + teams,ownOpen.indexOf(players) >= 0 && ownOpen.indexOf(teams) < 0);
         expect("an own-sides match: 9 BOT places after its member",count(ownOpen,"BOT") - count(open,"BOT") == 9);
         // A private room with bots: its two teams; with Z one list.
         var bots:String = room(win,Win,1002,true,["A;0","B","L;0"]);
         trace("SIZES private room with bots: " + bots);
         expect("a private room with bots has its two teams",bots.indexOf(team) >= 0 && bots.indexOf(players) < 0);
         var ownBots:String = room(win,Win,1002,true,["A;0","B","L;0","Z;10"]);
         trace("SIZES private room with bots, Z;10: " + ownBots);
         expect("a private own-sides match says 10 players and has no teams",ownBots.indexOf(players) >= 0 && ownBots.indexOf(team) < 0);
         expect("a private own-sides match: 9 BOT places after its member",count(ownBots,"BOT") - count(bots,"BOT") == 9);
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
            expect(what + ", Z;10: banner 1 / 10",own.indexOf("1 / 10") >= 0);
            expect(what + ", Z;10: tab 1/10",/1\/10$/.test(ownTab));
            expect(what + ", Z;10: no / 16 left in the window",own.indexOf("/ 16") < 0);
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
