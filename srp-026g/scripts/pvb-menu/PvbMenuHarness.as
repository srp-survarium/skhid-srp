package
{
   import flash.display.Bitmap;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.TextEvent;
   import flash.text.TextField;
   import flash.utils.getTimer;
   import flash.utils.getQualifiedClassName;

   // The Player vs Bots menu's modes and maps in the lobby movie (PvbMenu), which are the server's rows:
   // - the mode menu lists the modes the rows have, in their order, each named, the versions of a
   //   free-for-all's map's row (`F;<id>;<level>;<modes>;...`) each a mode; the map menu only the maps
   //   the mode chosen has;
   // - a mode the movie does not know is not listed, and no map of it is under the batteries;
   // - Free for All's sizes and hint for each version, the team mode's own again after it;
   // - Play asks for the choice: a version by its number, a map of two teams with none, and presses
   //   the game's Play on the server's `ok` (with the exe's calls recorded, HarnessExternal);
   // - the loading screen of the match it starts: the version's own icon, whatever the rooms' poll says
   //   meanwhile, until the game leaves the lobby or a room's match is made instead;
   // - a list longer than one answer: the next page asked for, the list shown kept till the last is in, then every map
   //   in the menu's order; an answer to an older ask ignored; a server that has no pages, its list after 6 s; the
   //   first list of all at once; a list that is no full answer asks for nothing more;
   // - a version the next status has not (the player's level changed): the free-for-all on that map;
   //   Roulette by another band's number: Roulette still;
   // - every language: each mode's name inside a row of the menu;
   // - the base commit's movie (`old`), if it knows no `F` row: as without those rows. One that does
   //   shows the first page of a longer list as a list of its own, if it knows no pages.
   // Prints "MENU ..." lines (trace) and ends with "MENU RESULT pass" or "MENU RESULT fail: ...".
   public class PvbMenuHarness extends Sprite
   {
      public static const HEADER:String = "B1;0;15;15;6.8;8;61;0;5;8.10;10";

      // Two teams: Rudnya and Cologne in the batteries, timed, Team Deathmatch, Research, Blackout, Faction Wars.
      public static const TEAMS:Array = ["61;1;2;5","62;1;3;5","67;2;2;5","117;1;4;5","120;2;4;5","145;1;5;5","219;1;6;5",
         "220;1;6;5;3","724;1;21;5"];

      // Each player alone: two maps of every version, one of all but the plain mode, one of Racket alone.
      public static const ALONE:Array = ["F;46;1;8.20.19.9.16.18.10.11;5","F;47;2;8.20.19.9.16.18.10.11;5","F;43;5;9.16.18.10.11;5",
         "F;60;6;9;5"];

      private static const VERSIONS:Array = [8,20,19,9,16,18,10,11];

      private static const RACKET:int = 9;

      private static const ARMS_RACE:int = 20;

      private static const SALOON:int = 10;

      // Free for All's `ui.icon` (its configs'), and each version's own icon over it.
      private static const FFA_ICON:int = 5;

      private static const ICONS:Object = {
         "8":"GameModeIconFreeForAll",
         "9":"GameModeIconRacket",
         "10":"GameModeIconSaloon",
         "11":"GameModeIconSaloonWinchester",
         "16":"GameModeIconRoulette",
         "18":"GameModeIconPistols",
         "19":"GameModeIconCatchTheBattery",
         "20":"GameModeIconArmsRace"
      };

      private var menu:PvbMenu;

      private var menus:Array;

      private var failures:Array = [];

      public function PvbMenuHarness()
      {
         menu = new PvbMenu(loaderInfo.parameters.movie || "lobby_menu.swf","MENU");
         menu.addEventListener(TextEvent.TEXT_INPUT,function(e:TextEvent):void
         {
            finish("fail: " + e.text);
         });
         menu.addEventListener(Event.COMPLETE,this.ready);
         addChild(menu);
      }

      private function ready(e:Event) : void
      {
         menus = menu.menus;
         try
         {
            if(loaderInfo.parameters.old == "1")
               checkOld();
            else
            {
               checkFirst();
               checkModes();
               checkUnknown();
               checkSizes();
               checkPlay();
               checkIcons();
               checkGone();
               checkLanguages();
               checkPages();
               return;
            }
         }
         catch(err:Error)
         {
            failures.push("threw: " + err + " " + err.getStackTrace());
         }
         done();
      }

      private function done() : void
      {
         finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
      }

      // The maps of a full status, a header and 254: Team Deathmatch's 200, then the batteries' 54. Two maps of
      // Artifact Hunt stand between them in the menu, at the places 201 and 202.
      private static function full() : Array
      {
         var out:Array = [];
         for(var i:int = 0; i < 254; i++)
            out.push((400 + i) + ";" + (1 + i % 8) + ";" + (i < 200 ? 4 : 2) + ";5");
         return out;
      }

      private static function fullPlaces() : Array
      {
         var out:Array = [];
         for(var i:int = 0; i < 254; i++)
            out.push(i < 200 ? i + 1 : i + 3);
         return out;
      }

      private static const HUNTS:Array = ["300;1;13;5","301;1;13;5;3"];

      private static const HUNT_PLACES:Array = [201,202];

      private static const PAGE:int = PvbMenu.STATUS + 1000;

      private static const ASKED:String = "request_players_range 2050001000 255";

      // What the menu asked for since the last look.
      private function calls() : String
      {
         var External:* = menu.domain.getDefinition("HarnessExternal");
         var out:Array = [];
         for each(var call:String in External.calls)
         {
            // its own poll of the status
            if(call != "request_players_range 2050000000 255")
               out.push(call);
         }
         External.calls = [];
         return out.join("|");
      }

      // The first list of all shows as far as it came.
      private function checkFirst() : void
      {
         calls();
         menu.answer(PvbMenu.STATUS,HEADER,full(),fullPlaces());
         same("the first list shows at once",ids(1),"4 2");
         same("and the next page is asked for",calls(),ASKED);
         menu.answer(PAGE,"B3;1",HUNTS,HUNT_PLACES);
         same("the whole list, in the menu's order",ids(1),"4 13 2");
         same("nothing more is asked for",calls(),"");
         menu.chooseMode(2);
      }

      private function checkPages() : void
      {
         menu.tell(HEADER,TEAMS.concat(ALONE));
         menu.chooseMode(ARMS_RACE);
         menu.chooseMode(2);
         calls();
         var before:String = menu.state();
         menu.tell(HEADER,full().slice(1));
         same("a list of 253 maps is whole",calls() + ids(1),"4 2");
         menu.tell(HEADER,TEAMS.concat(ALONE));
         same("a short list again",calls() + menu.state(),before);
         // Two pages after a full status: the list shown stays till the last is in.
         menu.answer(PvbMenu.STATUS,HEADER,full(),fullPlaces());
         same("a full list asks for its next page",calls(),ASKED);
         same("and leaves the list shown",menu.state(),before);
         menu.answer(PAGE + 1000,"B3;2",HUNTS,HUNT_PLACES);
         same("a page not waited for changes nothing",calls() + menu.state(),before);
         var second:Array = [];
         var places:Array = [];
         for(var i:int = 0; i < 254; i++)
         {
            second.push((700 + i) + ";" + (1 + i % 8) + ";5;5");
            places.push(257 + i);
         }
         menu.answer(PAGE,"B3;1",second,places);
         same("a full page asks for the one after it",calls(),"request_players_range 2050002000 255");
         same("and leaves the list shown too",menu.state(),before);
         menu.answer(PAGE + 1000,"B3;2",HUNTS,HUNT_PLACES);
         same("the last page: every mode in the menu's order",calls() + ids(1),"4 13 2 5");
         menu.chooseMode(13);
         same("the maps of the last page",ids(2),"300 301");
         menu.chooseId(menus[2],301);
         menu.chooseMode(5);
         same("the maps of the page between",ids(2).split(" ").length + " " + ids(2).split(" ")[253],"254 953");
         menu.chooseMode(13);
         menu.chooseId(menus[2],301);
         // The next poll: what is chosen on a later page stays chosen, before its page is in and after.
         menu.answer(PvbMenu.STATUS,HEADER,full(),fullPlaces());
         same("the map chosen stays while its page is on the way",ids(2).split(" ")[menus[2].selectedIndex],"301");
         menu.answer(PAGE,"B3;1",HUNTS,HUNT_PLACES);
         same("and after it",ids(1) + " " + ids(2).split(" ")[menus[2].selectedIndex],"4 13 2 301");
         menu.answer(PAGE,"B3;1",HUNTS,HUNT_PLACES);
         same("a page come twice changes nothing",ids(1) + " " + ids(2),"4 13 2 300 301");
         // A list that ends with a full answer: the page after it is a header alone.
         calls();
         menu.answer(PvbMenu.STATUS,HEADER,full(),null);
         menu.answer(PAGE,"B3;1",[],[]);
         same("a header alone ends the list",calls() + " " + ids(1),ASKED + " 4 2");
         // A server from before the pages answers a full list and nothing after it.
         menu.tell(HEADER,TEAMS.concat(ALONE));
         menu.chooseMode(2);
         calls();
         menu.answer(PvbMenu.STATUS,HEADER,full(),null);
         same("no answer to the page: the list shown stays",calls() + " " + menu.state(),ASKED + " " + before);
         var at:int = getTimer();
         addEventListener(Event.ENTER_FRAME,function(e:Event):void
         {
            var waited:int = getTimer() - at;
            if(waited < 5000 && ids(1) == "4 2")
               failures.push("the page given up after " + waited + " ms");
            else if(waited < 8000 && ids(1) != "4 2")
               return;
            removeEventListener(Event.ENTER_FRAME,arguments.callee);
            same("and after 6 s it is what came",ids(1),"4 2");
            done();
         });
      }

      private function same(what:String, got:String, want:String) : void
      {
         trace("MENU " + what + ": " + got + (got == want ? "" : " (NOT " + want + ")"));
         if(got != want)
            failures.push(what + ": " + got + ", not " + want);
      }

      private function ids(at:int) : String
      {
         var out:Array = [];
         var rows:* = menus[at].dataProvider;
         for(var i:int = 0; i < rows.length; i++)
            out.push(rows[i].id);
         return out.join(" ");
      }

      private function checkModes() : void
      {
         menu.tell(HEADER,TEAMS.concat(ALONE));
         trace("MENU modes: " + menu.shown(menus[1]));
         same("the modes are the rows', in their order",ids(1),"2 3 4 5 6 21 " + VERSIONS.join(" "));
         var RoomsText:* = menu.domain.getDefinition("survarium.rooms.RoomsText");
         var rows:* = menus[1].dataProvider;
         for(var i:int = 0; i < rows.length; i++)
         {
            // The batteries' and Team Deathmatch's names are the game's own, which this stage has not.
            if(rows[i].id != 2 && rows[i].id != 4)
               same("mode " + rows[i].id + " by its name",rows[i].label,RoomsText.modeName(rows[i].id));
         }
         for each(var version:int in VERSIONS)
         {
            menu.chooseMode(version);
            same("the maps of mode " + version,ids(2),version == 8 || version == 19 || version == ARMS_RACE ? "46 47" : (version == RACKET ? "46 47 43 60" : "46 47 43"));
         }
         menu.chooseMode(2);
         same("the batteries' maps",ids(2),"61 67");
      }

      private function checkUnknown() : void
      {
         menu.tell(HEADER,TEAMS.concat(["800;3;22;5","F;46;1;8.22.7;5","F;47;2;22;5","F;48","X;1;2;3;4"]));
         same("a mode the movie has not is not listed",ids(1),"2 3 4 5 6 21 8");
         same("nor its map under the batteries",ids(2),"61 67");
         menu.chooseMode(8);
         same("nor a map whose versions it has not",ids(2),"46");
         menu.chooseMode(2);
      }

      private function checkSizes() : void
      {
         menu.tell(HEADER,TEAMS.concat(ALONE));
         menu.chooseId(menus[0],6);
         var before:String = menu.state();
         for each(var version:int in VERSIONS)
         {
            menu.chooseMode(version);
            same("mode " + version + "'s sizes",menu.shown(menus[0]),"8 players, [10 players]");
            same("mode " + version + "'s hint",menu.hint(),HarnessText.DATA.english["st_srp_pvb_hint_ffa"]);
         }
         menu.chooseMode(2);
         same("the batteries again",menu.state(),before);
         menu.chooseId(menus[0],8);
      }

      // The choice asked for by a press on Play: its start; the server's `ok` presses the game's Play.
      private function asked() : String
      {
         var External:* = menu.domain.getDefinition("HarnessExternal");
         var ButtonEvent:Class = menu.domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         var play:* = menu.settings.playContainer.playBtn;
         External.calls = [];
         play.dispatchEvent(new ButtonEvent("buttonClick",true,true));
         var words:Array = String(External.calls.join("|")).split(" ");
         if(words[0] != "request_players_range")
            return "no request: " + External.calls.join("|");
         var start:int = int(words[1]);
         External.calls = [];
         // mode x 100000 + size x 1000 + map
         var size:int = int(start % 100000 / 1000);
         var ok:String = "B2;ok;" + size + ";" + start % 1000;
         menu.domain.getDefinition("survarium.gsearch.MatchMakingSettings").pvbTake([{"nickname":ok,"place":start,"ranking":0,"ranking_diff":0}]);
         return start + " " + External.calls.join("|");
      }

      private function checkPlay() : void
      {
         var ButtonEvent:Class = menu.domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         var LocalizationData:* = menu.domain.getDefinition("survarium.data.LocalizationData");
         menu.settings.playContainer.playBtn.label = LocalizationData.getName("Play");
         menu.section["checkBoxTrainingBattle"].dispatchEvent(new ButtonEvent("buttonClick",true,true));
         same("Play on the batteries: no mode's number, as before",asked(),"2051008061 play_button_clicked");
         menu.chooseMode(21);
         same("Play on Faction Wars: the same",asked(),"2051008724 play_button_clicked");
         menu.chooseMode(8);
         same("Play on the free-for-all: its number",asked(),"2051810046 play_button_clicked");
         menu.chooseMode(RACKET);
         menu.chooseId(menus[2],43);
         menu.chooseId(menus[0],8);
         same("Play on Racket, 8 players, on its map",asked(),"2051908043 play_button_clicked");
         menu.chooseMode(ARMS_RACE);
         same("Play on Arms Race",asked(),"2053008046 play_button_clicked");
         menu.chooseId(menus[0],10);
         menu.chooseMode(2);
      }

      // The loading screen's icon of a match on a map of Free for All's config, as the game opens it.
      private function loadingIcon() : String
      {
         menu.loader.content["set_mm_level"]("","",FFA_ICON);
         var icon:* = menu.loader.content["lobbyGameLoad"].levelLabel.modeIcon;
         for(var i:int = 0; i < icon.numChildren; i++)
         {
            if(icon.getChildAt(i) is Bitmap && icon.getChildAt(i).visible)
               return getQualifiedClassName(Bitmap(icon.getChildAt(i)).bitmapData);
         }
         return "none of srp's";
      }

      private function checkIcons() : void
      {
         var Load:* = menu.domain.getDefinition("survarium.gsearch.LobbyGameLoad");
         var lobby:* = menu.loader.content;
         // The lobby's root, which fails outside the game before it makes the loading screen.
         lobby["lobbyGameLoad"] = new (menu.domain.getDefinition("SrvLobbyGameLoad") as Class)();
         // the last choice of checkPlay played
         lobby["show_loading_screen"](false);
         menu.tell(HEADER,TEAMS.concat(ALONE));
         same("the icon with no match chosen",loadingIcon(),"GameModeIconFreeForAll");
         for each(var version:int in VERSIONS)
         {
            menu.chooseMode(version);
            asked();
            // the rooms' poll of a player in no room
            Load.twist = 0;
            same("mode " + version + "'s icon",loadingIcon(),ICONS[version]);
         }
         menu.chooseMode(RACKET);
         asked();
         lobby["show_loading_screen"](false);
         same("the icon after the lobby is left",loadingIcon(),"GameModeIconFreeForAll");
         asked();
         Load.twist = SALOON;
         same("a room's match made after a Play refused",loadingIcon(),ICONS[SALOON]);
         asked();
         Load.twist = SALOON;
         same("Racket against bots while the room's match plays on",loadingIcon(),ICONS[RACKET]);
         menu.chooseMode(2);
         asked();
         Load.twist = 0;
         same("no version's icon after a choice of two teams",loadingIcon(),"GameModeIconFreeForAll");
         lobby["show_loading_screen"](false);
      }

      private function checkGone() : void
      {
         menu.tell(HEADER,TEAMS.concat(ALONE));
         menu.chooseMode(ARMS_RACE);
         menu.chooseId(menus[2],47);
         menu.tell(HEADER,TEAMS.concat(ALONE));
         same("the next status keeps the version and its map",menus[1].selectedIndex + " " + menus[2].selectedIndex,"7 1");
         menu.tell(HEADER,TEAMS.concat(["F;46;1;8.9.14;5","F;47;2;8.9.14;5"]));
         same("a version gone: the free-for-all",ids(1).split(" ")[menus[1].selectedIndex],"8");
         same("on the same map",ids(2).split(" ")[menus[2].selectedIndex],"47");
         menu.chooseMode(14);
         menu.tell(HEADER,TEAMS.concat(ALONE));
         same("Roulette of another band: Roulette",ids(1).split(" ")[menus[1].selectedIndex],"16");
         same("on the same map",ids(2).split(" ")[menus[2].selectedIndex],"47");
         menu.tell(HEADER,TEAMS);
         same("every version gone: a map that is offered",ids(1).split(" ")[menus[1].selectedIndex] + " " + ids(2).split(" ")[menus[2].selectedIndex],"2 61");
      }

      // Each mode's name inside a row of the open menu (its width less the text's margins).
      private function checkLanguages() : void
      {
         var field:TextField = menus[1].textField as TextField;
         var room:int = menus[1].menuWidth - 20;
         menu.tell(HEADER,TEAMS.concat(ALONE));
         for each(var language:String in HarnessText.LANGUAGES)
         {
            menu.text(language);
            menu.settings.pvbHookLocal();
            var widest:int = 0;
            var rows:* = menus[1].dataProvider;
            for(var i:int = 0; i < rows.length; i++)
            {
               if(rows[i].id == 2 || rows[i].id == 4)
                  continue;
               field.text = rows[i].label;
               widest = Math.max(widest,int(field.textWidth));
               if(String(rows[i].label).length == 0 || field.textWidth > room)
                  failures.push(language + ": \"" + rows[i].label + "\", " + int(field.textWidth) + " of " + room);
            }
            trace("MENU " + language + ": the widest mode " + widest + " of " + room);
         }
         menu.text("english");
         menu.settings.pvbHookLocal();
      }

      private function checkOld() : void
      {
         if(Object(menu.domain.getDefinition("survarium.gsearch.MatchMakingSettings")).hasOwnProperty("PVB_MODE_STEP"))
         {
            if(Object(menu.domain.getDefinition("survarium.gsearch.MatchMakingSettings")).hasOwnProperty("PVB_PAGE_STEP"))
            {
               trace("MENU the base's movie knows the pages itself: nothing to compare");
               return;
            }
            menu.answer(PvbMenu.STATUS,HEADER,full(),null);
            var whole:String = menu.state();
            trace("MENU an old movie: modes " + menu.shown(menus[1]) + ", " + menus[2].dataProvider.length + " maps");
            menu.answer(PvbMenu.STATUS,HEADER,TEAMS,null);
            menu.answer(PvbMenu.STATUS,HEADER,full(),fullPlaces());
            same("an old movie with a longer list's first page",menu.state(),whole);
            return;
         }
         menu.tell(HEADER,TEAMS);
         var before:String = menu.state();
         trace("MENU an old movie: " + before);
         menu.tell(HEADER,TEAMS.concat(ALONE));
         same("an old movie with the versions' rows",menu.state(),before);
      }

      private function finish(result:String) : void
      {
         trace("MENU RESULT " + result);
      }
   }
}
