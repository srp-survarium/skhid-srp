package
{
   import flash.display.DisplayObject;
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.KeyboardEvent;
   import flash.events.MouseEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;
   import flash.geom.Point;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.ui.Keyboard;
   import flash.utils.getQualifiedClassName;

   // A private room's Start and teams (docs/notes/rooms.md, the owner's of 2026-10-26) with the
   // lobby movie's own rooms window (survarium.rooms.RoomsWindow over the movie's bottom bar), told
   // room states as the server's answers (`S1;R`, lobby.md 2.16.3) through RoomsWindow.take:
   // - the owner of a private room waiting: Start, "Press Start when everyone is in.", a move
   //   button on every member (itself too: » on team 1, « on team 2), the two teams in two columns;
   // - a member of it: no Start, no move, "Waiting for the creator to start.";
   // - the owner of an open room: no Start, no move (its countdown starts it, its sides drawn);
   // - the owner of a private room playing its match: no Start, no move;
   // - a move told (the next state's `A;<sides>`): the member in the other column;
   // - a private room's info line has no size ("8 vs 8") and no max level, an open room's has both, the
   //   size in the list's words in every language;
   // - the list (`S1;L`): each room under its part's head (open rooms, with bots, with a PIN); what
   //   its match is and who may join it (newcomers in the match, or the next one); a private
   //   room's facts beside the list have no max level, an open room's do;
   // - the create window (New room): it opens with bots at the server's first size, or as the
   //   player's last room; with bots the modes and maps they play none of are greyed and out of
   //   the maps' count; "Only" leaves one mode; the weathers' heads tick a column; what a room
   //   still needs is said beside Create and Play now; "Only"'s tip covers nothing of its button;
   //   the versions' list closes on a press anywhere else;
   // - a press acts once, whether the game gives it to the control or to the window's content, and on
   //   what is drawn there, never on a row scrolled out of its box (checkPresses);
   // - all of it from the server's own rows too (server_rows.tsv), and a text for each reason of 18 to
   //   22 in every language;
   // - squads (docs/notes/squads.md, the owner's of 2026-10-31): a pair both in the room shows
   //   the match's squad icon (its frame by the pair's number) after each name, ours green and
   //   another's tan, in the room's view and the list's side panel; every name keeps its place
   //   with and without the icons; every language's texts fit with them (checkFit), and what stands
   //   side by side stands on one row by its letters (RowMeasure);
   // - a squad's soldier (in a squad, not its leader): the list's Join and New room greyed, its
   //   commander's not (it goes into no room on its own; the server refuses it too); the top bar's
   //   Play says "IN SQUAD" for the soldier, whole in every language, and PLAY for its leader.
   // - a room with bots with or without a PIN (the owner's of 2026-12-07): private either way
   //   (Start, moves), "BOT" or "BOT · PIN" on its info line, a PIN field to join it only with
   //   one; with bots the create window's PIN may stay empty;
   // - the match settings' "Player vs Bots": a line under PvP, whole in every language; a press opens
   //   the create window with bots chosen, whatever the last room was; greyed, its reason in its
   //   tip, for whom no room can be made and while matches with bots are off;
   // - a drop card (`matchTakesDropCard`): a private room's match takes none, a room with bots'
   //   (its `B` row) and an open room's do (docs/notes/drop_cards.md).
   // Prints "ROOMS ..." lines (trace) and ends with "ROOMS RESULT pass" or "ROOMS RESULT fail: ...".
   public class RoomsHarness extends Sprite
   {
      private static const STATE:int = 2060000001;

      private static const WHO:Array = ["Alice","Bob","Carol","Dave","Erin"];

      private var loader:Loader = new Loader();

      private var Win:*;

      private var win:Sprite;
      private var rowMeasure:RowMeasure;

      private var failures:Array = [];

      public function RoomsHarness()
      {
         var movie:String = loaderInfo.parameters.movie || "lobby_menu.swf";
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            finish("fail: " + e);
         });
         // the lobby's own root fails outside the game (no exe): only its classes are used
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
         });
         loader.load(new URLRequest(movie),new LoaderContext(false,new ApplicationDomain()));
      }

      // The maps the rooms name and draw (Maps, movie.json `derived`, which a check's build is given
      // empty): the rows of the levels the pools here name, as srp-lobby-tables makes them of the
      // game data ("level;weather;its configs' ui.map_name;its loading screen").
      private static const MAPS:Array = ["1;1;st_level_01_name;0", "1;2;st_level_01_name;6", "1;3;st_level_01_name;7",
         "2;1;st_level_02_name;1", "2;2;st_level_02_name;8", "2;3;st_level_02_name;9",
         "5;1;st_level_05_name;12", "5;2;st_level_05_name;13", "5;3;st_level_05_name;14",
         "7;1;st_level_07_name;18", "7;2;st_level_07_name;19", "7;3;st_level_07_name;20",
         "8;1;st_level_08_name;21", "8;3;st_level_08_name;23", "8;5;st_level_08_name;25",
         "10;1;st_level_10_name;2", "10;2;st_level_10_name;4", "10;3;st_level_10_name;3",
         "12;1;st_level_12_name;40", "13;1;st_level_13_name;29", "16;1;st_cs_mp_military_1_name;32"];

      private function loaded(e:Event) : void
      {
         var maps:Array = loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.rooms.Maps").maps;
         for each(var row:String in MAPS)
         {
            var cells:Array = row.split(";");
            maps.push({"level": int(cells[0]), "weather": int(cells[1]), "name": cells[2], "loading": int(cells[3])});
         }
         // The native placement adapter also initializes more of the lobby's
         // root. Keep that fixture separate from the lightweight rooms tests.
         if(loaderInfo.parameters.players == "1")
         {
            checkPlayerMenus();
            finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
            return;
         }
         // The vote's cards as the game lays them out at this stage's size (check.sh runs it at
         // the game's 1920x1080 and 1280x720).
         if(loaderInfo.parameters.cards == "1")
         {
            checkCardsAt();
            checkCreateAt();
            checkPresses();
            finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
            return;
         }
         var step:String = "the classes";
         try
         {
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            // The English texts, as the exe gives them (set_localization_data).
            step = "the texts";
            domain.getDefinition("survarium.data.LocalizationData").setData(HarnessText.DATA.english);
            Win = domain.getDefinition("survarium.rooms.RoomsWindow");
            // The bottom bar's symbol (its class survarium.controls.BottomPanel), as the
            // lobby has it: the window sits over it.
            step = "the bottom panel";
            var panel:* = new (domain.getDefinition("SrvBottomPanel") as Class)();
            panel.y = 700;
            step = "the rooms window";
            win = new Win(panel);
            Win.me = win;
            addChild(win);
         }
         catch(err:Error)
         {
            finish("fail: " + step + ": " + err);
            return;
         }
         if(loaderInfo.parameters.players == "asks")
         {
            checkAsks();
            finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
            return;
         }
         // 5 members; the asker the first (the owner) or the second.
         var seen:Object = check("private, owner, waiting", 1001, true, true, 0, "01010", true, 5,
            "Press Start when everyone is in.", false);
         if(seen != null && seen.alice != 0)
         {
            failures.push("Alice not on team 1 before the move");
         }
         // The owner moved Alice (herself) to team 2: the server's next state.
         seen = check("private, owner, Alice moved", 1001, true, true, 0, "11010", true, 5, null, false);
         if(seen != null && seen.alice != 1)
         {
            failures.push("Alice not on team 2 after the move");
         }
         check("private, member, waiting", 1002, true, false, 0, "01010", false, 0,
            "Waiting for the creator to start.", false);
         check("open, owner, waiting", 1003, false, true, 0, null, false, 0, "Waiting for players", true);
         check("private, owner, in match", 1004, true, true, 2, "01010", false, 0, null, false);
         check("open, waiting for next match after player limit", 1005, false, false, 2, null, false, 0,
            "This match has reached its player limit. You'll join the next match.", true, 7);
         // A room with bots and no PIN (its head's `pin` 0, its `B` row; the owner's of 2026-12-07):
         // still private, its owner's Start and moves, "BOT" and no "PIN" on its info line.
         check("bots without a PIN, owner, waiting", 1006, true, true, 0, "01010", true, 5,
            "Press Start when everyone is in.", false, 0, 0, ["B"]);
         check("bots with a PIN, owner, waiting", 1007, true, true, 0, "01010", true, 5,
            "Press Start when everyone is in.", false, 0, 1, ["B"]);
         checkStandingBots(1, 9);
         checkStandingBots(7, 9);
         checkStandingBots(11, 5);
         // Out of the room: the list. A private room of max level 0 (the server's for it) and an
         // open room of max level 1; the private one chosen (the first). Then an open room alone
         // under the same key, chosen too.
         tell(["S1;N;0;0;0"]);
         checkList("list, as it opens", ["S1;L;2;0","1001;2;0;10;3;0;0;0;1;Alice;0;17","1002;2;5;6;1;0;0;0;0;Bob;0;11"],
            {"Bob": "part_open", "Alice": "part_pin"}, true);
         // The first room shown was chosen; the first of every list from here on is.
         selectRow("1001");
         checkList("list, private chosen", ["S1;L;2;0","1001;2;0;10;3;0;0;0;1;Alice;0;17","1002;2;5;6;1;0;0;0;0;Bob;0;11"],
            {"Bob": "part_open", "Alice": "part_pin"}, false);
         checkChatKeys();
         checkList("list, open chosen", ["S1;L;1;0","1001;2;5;6;1;0;0;0;0;Bob;0;11"], {"Bob": "part_open"}, true);
         // A private room with bots and no PIN (`pin` 2): with the bots' rooms, no PIN field to join
         // it; with a PIN (`pin` 3): with the PINs', and its field.
         checkList("list, bots room chosen", ["S1;L;2;0","1001;2;0;8;3;0;0;0;2;Carol;0;17","1002;2;5;6;1;0;0;0;0;Bob;0;11"],
            {"Bob": "part_open", "Carol": "part_bots"}, false);
         if(pinField() != null)
            failures.push("list, bots room without a PIN: a PIN field");
         checkList("list, bots room with a PIN chosen", ["S1;L;2;0","1001;2;0;8;3;0;0;0;3;Carol;0;17","1002;2;5;6;1;0;0;0;0;Bob;0;11"],
            {"Bob": "part_open", "Carol": "part_pin"}, false);
         if(pinField() == null)
            failures.push("list, bots room with a PIN: no PIN field");
         // A `pin` field of no kind known: a PIN room's, never joined without its PIN.
         checkList("list, unknown kind chosen", ["S1;L;2;0","1001;2;0;10;3;0;0;0;7;Dave;0;17","1002;2;5;6;1;0;0;0;0;Bob;0;11"],
            {"Bob": "part_open", "Dave": "part_pin"}, false);
         checkNewcomers();
         checkSideStable();
         checkRoomView();
         checkShownOnly();
         checkQueueButton();
         checkPlayOffer();
         checkCreate();
         checkWindowOrder();
         checkPressedButtonRemoved();
         checkSquads();
         checkSoldier();
         checkInSquad();
         checkBotsLine();
         checkPistols();
         checkMission();
         checkFit();
         checkBigPool();
         checkDropCardRooms();
         finish(failures.length == 0 ? "pass" : "fail: " + failures.join("; "));
      }

      // FFA: Pistols (lobby mode 18, docs/notes/ffa-pistols.md; the fourth card of tellRoom plays
      // it): its card named by the dictionary's st_srp_mode_pistols in every language, in the FFA
      // colour, and the loading screen's icon its own frame (SrvGameModeIcons.forTwist: frame
      // 11, the bitmap GameModeIconPistols) for Free for All's, no other mode's.
      private function checkPistols() : void
      {
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var Loc:Object = domain.getDefinition("survarium.data.LocalizationData");
         var Text:Object = domain.getDefinition("survarium.rooms.RoomsText");
         var Look:Object = domain.getDefinition("survarium.rooms.RoomsLook");
         var Icons:Object = domain.getDefinition("SrvGameModeIcons");
         var frames:String = [Icons.forTwist(5, 18), Icons.forTwist(5, 14), Icons.forTwist(2, 18)].join();
         if(frames != "10,9,2")
            failures.push("pistols: the loading screen's frames " + frames + ", not 10,9,2");
         var icon:* = new (Icons as Class)();
         icon.gotoAndStop(11);
         var art:String = "none";
         for(var i:int = 0; i < icon.numChildren; i++)
            if(icon.getChildAt(i) is Bitmap && icon.getChildAt(i).visible)
               art = getQualifiedClassName(Bitmap(icon.getChildAt(i)).bitmapData);
         if(art != "GameModeIconPistols")
            failures.push("pistols: frame 11 shows " + art);
         for each(var mode:int in [8, 9, 10, 11, 14, 15, 16, 18, 19, 20])
            if(Look.modeColour(mode) != Look.YELLOW)
               failures.push("FFA vote tag for mode " + mode + " should be yellow");
         var named:int = 0;
         for each(var language:String in HarnessText.LANGUAGES)
         {
            var say:Object = HarnessText.DATA[language];
            Loc.setData(say);
            if(Text.modeName(18) != say.st_srp_mode_pistols)
               failures.push(language + ": mode 18 named " + Text.modeName(18));
            // The pool the cards name (checkFit's), then a room voting on them.
            tell(["S1;M;7;0","0;61;5;5;2;0","1;62;13;5;3;1","2;63;12;3;6;0","3;117;1;1;4;0","4;184;8;1;5;0",
               "5;12;7;1;8;0","6;300;1;1;13;0"]);
            tellRoom(1003, false, false, 3, null, 0, []);
            var texts:Array = [];
            walk(win,[],texts,0,0,[]);
            var card:Boolean = false;
            for each(var t:Object in texts)
               if(t.text == String(say.st_srp_mode_pistols).toUpperCase())
                  card = true;
            if(card)
               named++;
            else
               failures.push(language + ": no vote card named " + say.st_srp_mode_pistols);
         }
         Loc.setData(HarnessText.DATA.english);
         trace("ROOMS FFA: Pistols' card named in " + named + " of " + HarnessText.LANGUAGES.length
            + " languages, its icon " + art + ", its frames " + frames);
      }

      // A pool of 256 entries at most (every playable map: 219 in the live data): a create's one
      // text (RoomsWire.createText, the server's RoomCreate) of a 219-entry pool, every third entry
      // out, 8 v 8 with bots, read back entry by entry as the server reads it (its test has the same text: "S1C;B0042;6b",
      // 55 hex digits); and the window told 200 entries, a room's vote drawn with them.
      private function checkBigPool() : void
      {
         var Wire:Object = loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.rooms.RoomsWire");
         var count:int = 219;
         var picked:Array = [];
         var i:int;
         for(i = 0; i < count; i++)
            if(i % 3 != 0)
               picked.push(i);
         var text:String = Wire.createText("0042", true, 8, 0, picked);
         var bad:Array = [];
         var head:String = "S1C;B0042;";
         if(text.indexOf(head) != 0 || text.length != head.length + 55 + 2 || text.indexOf("S1C;B0042;6b") != 0
            || text.substr(-2) != ";8")
            bad.push("text " + text.substr(0, 20) + "... of " + text.length);
         var pool:String = text.substr(head.length, text.length - head.length - 2);
         for(i = 0; i < Wire.POOL_BITS; i++)
         {
            var k:int = i >> 2;
            var nibble:int = k < pool.length ? parseInt(pool.charAt(k), 16) : 0;
            if(((nibble >> (i & 3)) & 1) != (i < count && i % 3 != 0 ? 1 : 0))
               bad.push("entry " + i);
         }
         // Players alone name no size and no version; with bots the version is named when chosen.
         for each(var want:Array in [["1234", false, 0, 0, "S1C;P1234;1"], ["", true, 8, 0, "S1C;B;1;8"], ["", true, 8, 20, "S1C;B;1;8;20"]])
            if(Wire.createText(want[0], want[1], want[2], want[3], [0]) != want[4])
               bad.push(want[4] + ": " + Wire.createText(want[0], want[1], want[2], want[3], [0]));
         if(Wire.POOL_BITS < count || bad.length != 0)
            failures.push("a 219-entry pool's create: " + Wire.POOL_BITS + " bits, wrong: " + bad.slice(0, 5).join(", "));
         trace("ROOMS a 219-entry pool: one create request of " + text.length + " characters, every entry read back: "
            + (bad.length == 0 ? "yes" : "no"));
         count = 200;
         var rows:Array = ["S1;M;" + count + ";0"];
         for(i = 0; i < count; i++)
            rows.push(i + ";" + (61 + i % 30) + ";" + (1 + i % 8) + ";" + (1 + i % 3) + ";" + [2, 3, 4, 5, 6, 8, 13][i % 7] + ";0");
         if(!tell(rows))
            return;
         tellRoom(1003, false, false, 3, null, 0, []);
         var misses:Array = overlaps("a 200-entry pool, a room's vote");
         if(misses.length != 0)
            failures.push("a 200-entry pool: " + misses.join("; "));
      }

      // Real client sizes, all dictionaries, a full public room, the FFA-only
      // ballot and the one-row private layout. Check every click target as
      // well as the pictures, labels and clearance above the players.
      private function checkCardsAt() : void
      {
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var Loc:Object = domain.getDefinition("survarium.data.LocalizationData");
         var step:String = "the window";
         try
         {
            stage.align = StageAlign.TOP_LEFT;
            stage.scaleMode = StageScaleMode.NO_SCALE;
            Loc.setData(HarnessText.DATA.english);
            domain.getDefinition("MainScene").stage = this;
            Win = domain.getDefinition("survarium.rooms.RoomsWindow");
            var panel:* = new (domain.getDefinition("SrvBottomPanel") as Class)();
            panel.y = stage.stageHeight - panel.height + 13;
            addChild(panel);
            win = new Win(panel);
            Win.me = win;
            addChild(win);
         }
         catch(err:Error)
         {
            failures.push("cards: " + step + ": " + err);
            return;
         }
         var size:String = stage.stageWidth + "x" + stage.stageHeight;
         var shown:String = null;
         var shownEight:String = null;
         for each(var language:String in HarnessText.LANGUAGES)
         {
            var say:Object = HarnessText.DATA[language];
            Loc.setData(say);
            // The lobby's own room's eight: every free-for-all version (the owner's of 2026-12-08).
            var eight:Array = ["C;0;61;2;1;8","C;1;62;1;0;20","C;2;63;0;0;19","C;3;117;0;0;9","C;4;184;0;0;14",
               "C;5;12;0;0;18","C;6;300;0;0;10","C;7;43;0;0;11"];
            var normal:Array = ["C;0;61;2;0;2","C;1;62;1;0;3","C;2;63;0;0;6","C;3;117;0;0;4",
               "C;4;184;0;0;5","C;5;12;0;0;12","C;6;300;0;0;13","C;7;43;13;1;8"];
            var selectedLongMode:Array = normal.concat();
            selectedLongMode[1] = "C;1;62;14;1;3";
            selectedLongMode[7] = "C;7;43;0;0;8";
            var selectedFactionWars:Array = normal.concat();
            selectedFactionWars[2] = "C;2;63;14;1;21;1;4";
            selectedFactionWars[7] = "C;7;43;0;0;21;3;2";
            for each(var s:Array in [["public, full", false, false, 3, null, normal],
               ["public, long mode selected", false, false, 3, null, selectedLongMode],
               ["public, Faction Wars selected", false, false, 3, null, selectedFactionWars],
               ["private, owner", true, true, 0, "01010", null],
               ["FFA-only, vote of eight", false, false, 3, null, eight]])
            {
               var what:String = size + ", " + language + ", " + s[0];
               // The longest names: Vostok v0.11 (level 13) and the others of checkFit's pool.
               tell(["S1;M;8;0","0;61;5;1;2;0","1;62;13;1;3;1","2;63;12;1;6;0","3;117;1;1;4;0","4;184;8;1;5;0",
                  "5;12;7;1;8;0","6;300;1;1;13;0","7;43;16;1;8;0;0;0"]);
               tellRoom(1003, s[1], s[2], s[3], s[4], 0, [], s[5], s[5] == null ? WHO.length : 16);
               var expected:int = s[5] != null ? s[5].length : 4;
               win["layout"]();
               var k:Number = win.scaleX;
               var left:Number = win.x;
               var right:Number = win.x + (Win.DESIGN_W - Win.LEFT - Win.RIGHT) * k;
               var cells:Array = [];
               voteCards(win, cells);
               // Where each card is drawn (its frame too: 3 px for our vote) and its picture: the card.
               var boxes:Array = [];
               var pictures:Array = [];
               for each(var cell:Sprite in cells)
               {
                  boxes.push(cell.getBounds(stage));
                  pictures.push(cell.getChildAt(0).getBounds(stage));
               }
               // Keep the display order. A selected card's thicker outline
               // moves its bounds one pixel above its neighbours.
               var players:Rectangle = null;
               var texts:Array = [];
               walk(win,[],texts,0,0,[]);
               for each(var t:Object in texts)
                  if(t.text == String(say.st_srp_rooms_players).toUpperCase())
                     players = TextField(t.field).getBounds(stage);
               var bad:Array = [];
               if(s[5] == selectedFactionWars && !createText(String(say.st_srp_mode_faction_wars).toUpperCase()))
                  bad.push("missing full Faction Wars title");
               if(boxes.length != expected)
                  bad.push(boxes.length + " cards of " + expected);
               if(right > stage.stageWidth + 0.5 || win.y < 0)
                  bad.push("the window off the stage");
               for(var i:int = 0; i < boxes.length; i++)
               {
                  var b:Rectangle = boxes[i];
                  var hit:Sprite = cells[i];
                  checkEmblems(hit, s[5] != selectedFactionWars ? [] : i == 2 ? [1,4] : i == 7 ? [3,2] : [], bad);
                  if(hit.name != String(i) || hit.mouseChildren || !hit.buttonMode
                     || !hit.hitTestPoint(b.x + b.width / 2, b.y + b.height / 2, true))
                     bad.push("wrong click target on card " + i);
                  if(i % 4 != 0 && b.left <= boxes[i - 1].right)
                     bad.push("card " + i + " out of order");
                  if(expected == 8 && (b.height < 98 * k || (i >= 4 &&
                     (b.top < boxes[i - 4].bottom || Math.abs(b.x - boxes[i - 4].x) > 2 * k))))
                     bad.push("card " + i + " outside the two-row grid");
                  if(b.left < left + 8 * k || b.right > right - 8 * k || b.top < win.y || b.bottom > stage.stageHeight)
                     bad.push("card " + i + " " + b + " outside the window " + left + ".." + right);
                  for(var j:int = 0; j < i; j++)
                  {
                     var apart:Rectangle = Rectangle(boxes[j]).clone();
                     apart.inflate(4 * k, 4 * k);
                     if(apart.intersects(b))
                        bad.push("cards " + j + " and " + i + " meet");
                  }
                  var p:Rectangle = pictures[i];
                  if(Math.abs(p.width - Rectangle(pictures[0]).width) > 1 || Math.abs(p.height - Rectangle(pictures[0]).height) > 1)
                     bad.push("card " + i + " " + p.width + "x" + p.height + " not as card 0");
                  if(players == null || players.top < b.bottom)
                     bad.push("card " + i + " over the players' panel");
               }
               bad = bad.concat(overlaps(what));
               if(bad.length != 0)
                  failures.push(what + ": " + bad.join("; "));
               if(s[5] != null && shownEight == null && boxes.length > 0)
                  shownEight = boxes.length + " cards of " + Math.round(Rectangle(pictures[0]).width) + "x"
                     + Math.round(Rectangle(pictures[0]).height);
               else if(s[5] == null && shown == null && boxes.length > 0)
                  shown = boxes.length + " cards of " + Math.round(Rectangle(pictures[0]).width) + "x"
                     + Math.round(Rectangle(pictures[0]).height) + ", window scale " + k.toFixed(3);
            }
         }
         Loc.setData(HarnessText.DATA.english);
         trace("ROOMS cards at " + size + ": " + shown + "; " + shownEight + "; whole, apart and over the players in every language: "
            + (failures.length == 0 ? "yes" : "no"));
      }

      // Check the actual timeline frames, including team order, on each card.
      private static function checkEmblems(card:Sprite, expected:Array, bad:Array) : void
      {
         var seen:Array = [];
         var edge:Number = 0;
         for(var i:int = 0; i < card.numChildren; i++)
         {
            var icon:MovieClip = card.getChildAt(i) as MovieClip;
            if(icon == null || getQualifiedClassName(icon).indexOf("topFactionIcons_80") == -1)
               continue;
            seen.push(icon.currentFrame - 1);
            // The lightweight mixed-room fixture has no MainScene.stage, so the
            // window's global scale is zero. These timeline frames all start at
            // (0,0) and are unrotated direct children of the card.
            var box:Rectangle = new Rectangle(icon.x, icon.y, icon.width, icon.height);
            if(!icon.visible || box.height < 20 || box.left <= edge || box.top < 31 ||
               box.bottom > card.getChildAt(0).height - 49 || box.right > card.width - 56)
               bad.push("obscured faction emblem on card " + card.name + " " + box);
            edge = box.right;
         }
         if(seen.join() != expected.join())
            bad.push("card " + card.name + " shows factions " + seen + ", expected " + expected);
      }

      // The room view's vote cards under `at`: its sprites named by their card (RoomsRoom.render)
      // with the card's map drawn in them.
      private static function voteCards(at:DisplayObjectContainer, out:Array) : void
      {
         for(var i:int = 0; i < at.numChildren; i++)
         {
            var child:Sprite = at.getChildAt(i) as Sprite;
            if(child == null || !child.visible)
               continue;
            var pictured:Boolean = child.numChildren > 0 && child.getChildAt(0) is Bitmap;
            if(child.buttonMode && /^[0-9]$/.test(child.name) && pictured)
               out.push(child);
            else
               voteCards(child, out);
         }
      }

      // Ruffle draws the movie's embedded Calibri, yet not exactly as Scaleform lays it out: every
      // text must fit with this much of its width to spare.
      private static const FIT_MARGIN:Number = 0.05;

      // Why the server makes no room or no match, by its code, with the numbers it tells (the largest).
      private static const REASONS:Array = [[8, null], [9, null], [18, "X;99;99"], [19, null], [20, "X;3599;0"], [21, null], [22, "X;19;20"], [23, "X;20;19"]];

      // Every language (the dictionaries' texts, as the exe gives them): the list, a room in each
      // of its phases and hints, and the create window, each text on its line where it is drawn,
      // none running into another on the same line and none cut at its field's end. Prints a
      // "ROOMS OVERLAP" line for each miss.
      // The window told the offered missions, one on map 61 with `title` and a story of two pieces.
      private function tellMissions(title:String) : void
      {
         tell(["S1;Q;0","M;61;1;3;17;easy,normal,hard","T;" + title,"A;The scout found the stolen medicine. ",
            "A;Take it to the radio in the church before the others come for it."]);
      }

      // The window told a mission's room on map 61 of `members` of its 3 seats, at difficulty `level`.
      private function tellMission(owner:Boolean, phase:int, members:int, level:int) : void
      {
         var rows:Array = ["S1;R;1007;15;0;3;30;" + phase + ";0;" + (owner ? 1 : 0) + ";1;" + members + ";1007;0;63;1;0","C;0;61;0;0"];
         for(var i:int = 0; i < members; i++)
            rows.push(["P",i,15,i == 0 ? 1 : 0,i == (owner ? 0 : 1) ? 1 : 0,0,0,0,WHO[i]].join(";"));
         rows.push("M;" + level,"L;0");
         tell(rows);
      }

      // How many texts of the window are `value`.
      private function textsSaying(value:String) : int
      {
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         var n:int = 0;
         for each(var t:Object in texts)
            if(t.text == value)
               n++;
         return n;
      }

      // A mission's room (rooms.md, "Mission rooms"): its card, difficulties, players and free places,
      // the owner's way to take another out, no level or teams; the list's part and name for it; New
      // room's Mission choice where the server offers one.
      private function checkMission() : void
      {
         var say:Object = HarnessText.DATA.english;
         tell(["S1;N;0;0;0"]);
         tell(["S1;M;2;0;6.8;8;6.8;10","0;117;2;1;4;0;1;1","1;61;1;1;14;0;0;0"]);
         tellMissions("The courier");
         var kicks:Object = {};
         for each(var owner:Boolean in [false, true])
         {
            tellMission(owner,0,2,1);
            kicks[owner] = textsSaying("×");
         }
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         var said:Array = texts.map(function(t:Object, ... rest):String { return t.text; });
         if(said.indexOf("The courier") < 0)
            failures.push("mission room: no title");
         if(!said.some(function(text:String, ... rest):Boolean { return text.indexOf("up to 17 minutes  ·  1 to 3 players") >= 0; }))
            failures.push("mission room: no time and players");
         if(textsSaying(say.st_srp_rooms_free_place) != 1)
            failures.push("mission room of 2 in 3 seats: " + textsSaying(say.st_srp_rooms_free_place) + " free places");
         if(said.some(function(text:String, ... rest):Boolean
            { return text.indexOf(say.st_srp_rooms_level + " ") == 0 || text.indexOf(say.st_srp_rooms_team_1.toUpperCase()) == 0; }))
            failures.push("mission room: a level or a team");
         if(named(win,/^difficulty:/).length != 3)
            failures.push("mission room: not three difficulties");
         if(kicks[true] != kicks[false] + 1)
            failures.push("mission room: " + (kicks[true] - kicks[false]) + " to take out for its owner, not 1");
         trace("ROOMS mission room: " + said.join(" | "));
         // A free seat invites: whom the server says we may, each asked once it is not invited yet.
         tellMission(true,0,2,1);
         pressNamed("inviteSeat");
         tell(["S1;H;2","H;11;0;Bob","H;12;1;Carol"]);
         if(named(win,/^invite:/).length != 2 || textsSaying(say.st_srp_rooms_invited) != 1)
            failures.push("invite list: " + named(win,/^invite:/).length + " rows");
         pressButton(say.st_srp_rooms_back);
         if(named(win,/^invite:/).length != 0)
            failures.push("invite list: not shut by Back");
         // An invitation opens the window on it, with its mission, and a state without it takes it away.
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;0;0"]);
         Object(win).show(false);
         tell(["S1;N;0;0;0","V;5;60;61;Alice"]);
         var invitation:Array = [];
         walk(win,[],invitation,0,0,[]);
         var invite:Array = invitation.map(function(t:Object, ... rest):String { return t.text; });
         trace("ROOMS an invitation: " + invite.join(" | "));
         if(!Object(win).visible || invite.join().indexOf("Alice invites you to a mission") < 0 || invite.join().indexOf("The courier") < 0)
            failures.push("invitation: not shown with its mission");
         tell(["S1;N;0;0;0"]);
         if(textsSaying("Alice invites you to a mission") != 0)
            failures.push("invitation: stays after the server took it back");
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;1;0","2001;15;0;3;2;0;0;61;4;Alice;0;1"]);
         texts = [];
         walk(win,[],texts,0,0,[]);
         var row:Object = rowOf(texts,say.st_srp_rooms_mission + " · The courier");
         trace("ROOMS a mission's row: " + (row != null ? row.cells.join(", ") : "none"));
         if(row == null || textsSaying(say.st_srp_rooms_part_mission) != 1)
            failures.push("list: no mission's row or part");
         if(!pressButton(say.st_srp_rooms_new))
            return;
         pressNamed("bots:-1");
         if(named(win,/^mission:61$/).length != 1 || named(win,/^mode:/).length != 0)
            failures.push("New room: a mission's form without its mission, or with modes");
         if(buttonSaying(say.st_srp_rooms_play_now) != null)
            failures.push("New room: Play now for a mission");
         pressButton("Back");
         tell(["S1;Q;0"]);
         if(!pressButton(say.st_srp_rooms_new))
            return;
         tell(["S1;Q;0"]);
         if(named(win,/^bots:-1$/).length != 0)
            failures.push("New room: Mission offered with no mission");
         pressButton("Back");
      }

      private function checkFit() : void
      {
         var Loc:Object = loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.data.LocalizationData");
         var misses:Array = [];
         for each(var language:String in HarnessText.LANGUAGES)
         {
            var say:Object = HarnessText.DATA[language];
            Loc.setData(say);
            // The pool the cards and rows name: long map names, the longest weather (on the one map
            // that has it), every mode (the create window's ticks), all with bots; a size whose match
            // takes newcomers and one whose does not.
            tell(["S1;M;9;0;6.8;8;6;10","0;61;8;5;2;0;1","1;62;13;1;3;1;1","2;63;12;3;6;0;1","3;117;1;1;4;0;1","4;184;8;1;5;0;1",
               "5;12;7;1;8;0;1","6;300;1;1;13;0;1","7;710;1;1;21;0;1","8;301;1;1;12;0;1"]);
            var states:Array = [
               ["private, owner", 1001, true, true, 0, "01010", 0, []],
               ["private, member", 1002, true, false, 0, "01010", 0, []],
               ["open, waiting", 1003, false, false, 0, null, 0, []],
               ["open, vote", 1003, false, false, 3, null, 0, []],
               ["open, countdown", 1003, false, false, 1, null, 0, []],
               ["open, in match", 1003, false, false, 2, null, 0, []],
               ["open, joining in", 1003, false, false, 2, null, 0, ["J;25"]],
               ["open, kit unfit", 1003, false, false, 0, null, 1, []],
               ["open, gear unfit", 1003, false, false, 0, null, 2, []],
               ["open, squads", 1003, false, false, 0, null, 0, ["S;01122"]],
               ["open, squads, in match", 1003, false, false, 2, null, 0, ["S;01122"]],
               ["private, owner, squads", 1001, true, true, 0, "01010", 0, ["S;11220"]]];
            for(var why:int = 1; why <= 8; why++)
               states.push(["open, in match, why " + why, 1003, false, false, 2, null, 0, ["J;-1;" + why]]);
            for each(var s:Array in states)
            {
               tellRoom(s[1], s[2], s[3], s[4], s[5], s[6], s[7]);
               misses = misses.concat(overlaps(language + ", " + s[0]));
            }
            tell(["S1;M;9;0;6.8;8;6;10","0;61;8;5;2;0;1","1;62;13;1;3;1;1","2;63;12;3;6;0;1","3;117;1;1;4;0;1","4;184;8;1;5;0;1",
               "5;12;7;1;8;0;1","6;300;1;1;13;0;1","7;710;1;1;21;0;1","8;301;1;1;12;0;1"]);
            tellMissions("Кур'єр і загублені ліки з церкви");
            tellMission(true,0,2,1);
            misses = misses.concat(overlaps(language + ", mission with a free seat"));
            // Over a popup the page shows dimmed: what is looked for is a word cut.
            var cutOnly:Function = function(text:String, ... rest):Boolean { return text.indexOf(" cut: ") >= 0; };
            pressNamed("inviteSeat");
            tell(["S1;H;2","H;11;0;Сергій_Коваленко","H;12;1;xX_Very_Long_Nickname_Here_Xx"]);
            misses = misses.concat(overlaps(language + ", invite list").filter(cutOnly));
            tell(["S1;H;0"]);
            misses = misses.concat(overlaps(language + ", invite list, nobody").filter(cutOnly));
            pressButton(say.st_srp_rooms_back);
            tell(["S1;N;0;0;0"]);
            tell(["S1;L;0;0"]);
            tellMissions("The courier");
            tell(["S1;N;0;0;0","V;5;60;61;Сергій_Коваленко"]);
            misses = misses.concat(overlaps(language + ", invitation").filter(cutOnly));
            tell(["S1;N;0;0;0"]);
            for each(var mine:Boolean in [true, false])
            {
               tellMission(mine,0,3,2);
               misses = misses.concat(overlaps(language + ", mission, owner " + mine));
               tellMission(mine,2,1,0);
               misses = misses.concat(overlaps(language + ", mission in match, owner " + mine));
            }
            for each(var reason:Array in REASONS)
            {
               tellRoom(1001, true, true, 0, "01010", 0, reason[1] != null ? [reason[1]] : [], null, 5, reason[0]);
               misses = misses.concat(overlaps(language + ", private, not started " + reason[0]));
               tellRoom(1003, false, false, 3, null, 0, reason[1] != null ? [reason[1]] : [], null, 5, reason[0]);
               misses = misses.concat(overlaps(language + ", open, not started " + reason[0]));
            }
            // An open room of 10 a side (tellRoom) says so as the list and the create window do.
            var shown:Array = [];
            walk(win,[],shown,0,0,[]);
            if(!shown.some(function(t:Object, ... rest):Boolean { return t.text.indexOf(teamSize(language, 10)) >= 0; }))
               failures.push(language + ": the room does not say \"" + teamSize(language, 10) + "\"");
            // Out of the room: the list (a room in its match, any max level; one voting; a private one;
            // two mixed rooms, the longest players and free places a row shows: "11 (+5) / 16", 13 open).
            tell(["S1;N;0;0;0"]);
            tell(["S1;L;7;0","1001;15;0;10;20;2;754;61;0;Bob;0;0","1002;15;15;10;3;3;12;62;0;Carol;0;17","1003;10;0;10;5;0;0;63;1;Erin;0;15",
               "1004;14;15;8;11;2;905;61;0;Level 3;5;0","1005;9;10;8;3;3;11;62;0;Level 2;7;13",
               "1006;9;0;8;11;2;905;710;2;Dave;5;5;;0","1007;9;0;8;2;2;905;12;3;Alice;8;8;10;8"]);
            misses = misses.concat(overlaps(language + ", list"));
            // A full room's queue, ours: its Join is Leave queue.
            tell(["S1;L;1;0","1001;2;15;8;16;0;0;0;0;Bob;0;0"]);
            selectRow("1001");
            tell(["S1;N;0;1001;1"]);
            misses = misses.concat(overlaps(language + ", list, queued"));
            if(createText(say.st_srp_rooms_in_queue + ": 1 · Bob") == null)
               failures.push(language + ": the list does not say our place in a room's queue");
            tell(["S1;N;0;0;0"]);
            // Whatever the server refuses is said over the table (RoomCode, 2 to 23), in place of the queue
            // and for a time after: last of the list, and forgotten at the offers' Play.
            for(var code:int = 2; code <= 23; code++)
            {
               var numbers:Array = REASONS.filter(function(reason:Array, ... rest):Boolean { return reason[0] == code && reason[1] != null; });
               tell(["S1;N;" + code + ";0;0"].concat(numbers.length != 0 ? [numbers[0][1]] : []));
               misses = misses.concat(overlaps(language + ", list, refused " + code));
            }
            // The preset offer's three first buttons beside Switch and enter: Queue (Play that would
            // queue), Enter anyway, Exit (a full room's Queue, gear over its max).
            var offers:Array = [["st_srp_rooms_queue", "S1;O;1002;2;2;10;15;10;1", null],
               ["st_srp_rooms_enter_anyway", "S1;O;1002;1;2;8;5;10;0", null],
               ["st_srp_rooms_enter_empty", "S1;O;1002;2;2;10;15;10;2;7", null],
               ["st_srp_rooms_enter_empty", "S1;O;1003;1;2;14;5;15;3;16", null],
               ["st_srp_rooms_enter_empty", "S1;O;1002;4;0;0;15;5;3;16", null],
               ["st_srp_rooms_exit", "S1;O;1001;2;2;10;15;10;0", "1001;2;10;8;16;0;0;0;0;Bob;0;0"]];
            for each(var offer:Array in offers)
            {
               tell(["S1;N;0;0;0"]);
               if(offer[2] == null)
                  win["quickPlay"]();
               else
               {
                  tell(["S1;L;1;0", offer[2]]);
                  selectRow("1001");
                  pressLabel(say.st_srp_rooms_queue);
               }
               tell([offer[1]]);
               misses = misses.concat(cutButtons(language + ", offer, " + say[offer[0]]));
               pressLabel(say[offer[0]]);
            }
            tell(["S1;N;0;0;0"]);
            tell(["S1;L;3;0","1001;15;0;10;20;2;754;61;0;Bob;0;0","1002;15;15;10;3;3;12;62;0;Carol;0;17","1003;10;0;10;5;0;0;63;1;Erin;0;15"]);
            var buttons:Array = [];
            walk(win,[],[],0,0,buttons);
            for each(var b:* in buttons)
               if(b.label == say.st_srp_rooms_new)
               {
                  var ButtonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
                  b.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
                  // with bots, as it opens
                  misses = misses.concat(overlaps(language + ", create"));
                  pressNamed("bots:6");
                  misses = misses.concat(overlaps(language + ", create, 6 vs 6"));
                  // its versions' list lies over the rows above it: only what it cuts, and its own rows
                  pressNamed("versions:open");
                  misses = misses.concat(overlaps(language + ", create, versions").filter(function(text:String, ... rest):Boolean
                  {
                     return text.indexOf(" cut: ") >= 0 || text.indexOf("the middle of its box version") >= 0;
                  }));
                  pressNamed("versions:open");
                  pressNamed("maps:none");
                  misses = misses.concat(overlaps(language + ", create, no map"));
                  pressNamed("modes:none");
                  misses = misses.concat(overlaps(language + ", create, no mode"));
                  pressNamed("modes:all");
                  pressNamed("maps:all");
                  for each(var refused:Array in REASONS)
                  {
                     tell(["S1;N;" + refused[0] + ";0;0"].concat(refused[1] != null ? [refused[1]] : []));
                     misses = misses.concat(overlaps(language + ", create, refused " + refused[0]));
                  }
                  pressNamed("bots:0");
                  misses = misses.concat(overlaps(language + ", create, no bots"));
                  // a row for each mode of the pool, in Modes.tsv's order, all above the window's
                  // foot (its Create button; the window here is as low as it gets, RoomsWindow.MIN_H)
                  var ticks:Array = named(win, /^mode:/);
                  var modes:Array = [];
                  for each(var tick:* in ticks)
                     modes.push(tick.name.substr(5));
                  if(modes.join() != "2,3,6,21,4,5,12,8,13")
                     failures.push(language + ": the create window's modes " + modes.join());
                  var formButtons:Array = [];
                  walk(win,[],[],0,0,formButtons);
                  for each(var foot:* in formButtons)
                     if(foot.label == say.st_srp_rooms_create && (foot.parent != ticks[ticks.length - 1].parent
                        || ticks[ticks.length - 1].y + ticks[ticks.length - 1].height > foot.y))
                        failures.push(language + ": the create window's last mode reaches its foot");
               }
         }
         Loc.setData(HarnessText.DATA.english);
         for each(var miss:String in misses)
            trace("ROOMS OVERLAP " + miss);
         trace("ROOMS every language's texts fit their places: " + (misses.length == 0 ? "yes" : misses.length + " misses"));
         if(misses.length != 0)
            failures.push(misses.length + " texts overlap or are cut (ROOMS OVERLAP lines)");
      }

      // The window told room `key`'s state: its cards, five members (the asker the first when it
      // is the owner, else the second, its kit or gear unfit by `fit`), the teams and `extra` rows.
      // `cards`: its `C` rows (none: four on maps 61, 62, 63 and 184); `code`: why its match did not start.
      private function tellRoom(key:int, pin:Boolean, owner:Boolean, phase:int, teams:String, fit:int, extra:Array,
         cards:Array = null, members:int = 5, code:int = 0) : void
      {
         var size:int = members == 16 ? 8 : 10;
         var names:Array = [["S1","R",key,15,pin ? 0 : 15,size,30,phase,754,owner ? 1 : 0,cards == null ? 5 : cards.length,members,key,pin ? 1 : 0,63,pin ? 1 : 2,code].join(";")];
         names = names.concat(cards != null ? cards : ["C;0;61;2;1","C;1;62;1;0","C;2;63;0;0","C;3;184;0;0;18"]);
         for(var i:int = 0; i < members; i++)
         {
            var me:Boolean = owner ? i == 0 : i == 1;
            names.push(["P",i,15,i == 0 ? 1 : 0,me ? 1 : 0,phase == 2 && !me ? 1 : 0,me ? fit : 0,0,i < WHO.length ? WHO[i] : "Member" + i].join(";"));
         }
         if(teams != null)
            names.push("A;" + teams);
         names.push("L;0");
         var rows:Array = [];
         for(var r:int = 0; r < names.concat(extra).length; r++)
            rows.push({"place":STATE + r, "nickname":names.concat(extra)[r]});
         try
         {
            Win.take(rows);
         }
         catch(err:Error)
         {
            failures.push(key + ": " + err.message);
         }
      }

      // The squad icons in the window (RoomsLook.squadIcon: the hud's squad_icon frames, the
      // classes SquadIcon1..5): each one's frame, where it is and its tint.
      private function squadTags(texts:Array) : Array
      {
         var tags:Array = [];
         findIcons(win, 0, 0, tags);
         return tags;
      }

      private static function findIcons(at:DisplayObject, x:Number, y:Number, tags:Array) : void
      {
         if(!at.visible)
            return;
         var icon:Bitmap = at as Bitmap;
         if(icon != null && icon.bitmapData != null)
         {
            var kind:String = getQualifiedClassName(icon.bitmapData);
            if(kind.indexOf("SquadIcon") == 0)
               tags.push({"text":kind.substr(9), "x":x + at.x, "y":y + at.y, "colour":icon.transform.colorTransform.color,
                  "w":icon.width});
            return;
         }
         var box:DisplayObjectContainer = at as DisplayObjectContainer;
         if(box == null)
            return;
         for(var i:int = 0; i < box.numChildren; i++)
            findIcons(box.getChildAt(i), x + at.x, y + at.y, tags);
      }

      // Where each of WHO's names is drawn (its field's place, and its text's right end).
      private static function namePlaces(texts:Array) : Object
      {
         var at:Object = {};
         for each(var t:Object in texts)
         {
            // The owner's name with its tag: "Alice  (owner)".
            var name:String = String(t.text).split("  (")[0];
            if(WHO.indexOf(name) >= 0)
               at[name] = {"x":t.x, "y":t.y, "right":t.x + 2 + t.field.textWidth};
         }
         return at;
      }

      // The tags `tags` against the names: `want` gives each name's tag ("" none) and whether it
      // is ours (green, 0xB3EA97) or another's (tan, 0x9D7E57); each right of its name, on its
      // line; and every name where `plain` had it.
      private function checkTags(what:String, texts:Array, plain:Object, want:Object) : void
      {
         var names:Object = namePlaces(texts);
         var tags:Array = squadTags(texts);
         var said:Array = [];
         for(var who:String in want)
         {
            var name:Object = names[who];
            if(name == null || plain[who] == null)
            {
               failures.push(what + ": " + who + " not shown");
               continue;
            }
            if(name.x != plain[who].x || name.y != plain[who].y)
               failures.push(what + ": " + who + " moved with the squad icons");
            var tag:Object = null;
            for each(var t:Object in tags)
               if(t.x >= name.right - 1 && t.x <= name.right + 30 && Math.abs(t.y - name.y) < 12)
                  tag = t;
            var expected:Array = want[who];
            said.push(who + " " + (tag != null ? tag.text + "/" + tag.colour.toString(16) : "-"));
            if(expected[0] == "")
            {
               if(tag != null)
                  failures.push(what + ": " + who + " has a squad icon");
               continue;
            }
            if(tag == null || tag.text != expected[0])
            {
               failures.push(what + ": " + who + "'s squad icon " + expected[0] + " missing");
               continue;
            }
            var green:Boolean = (tag.colour >> 8 & 0xFF) > (tag.colour >> 16 & 0xFF);
            if(green != expected[1])
               failures.push(what + ": " + who + "'s tag is not " + (expected[1] ? "ours (green)" : "another's (tan)"));
         }
         trace("ROOMS " + what + ": " + said.join(", "));
      }

      // Which rooms' matches take a drop card (LobbyMenu.fill_victory_screen greys the slot of
      // the others): a room with bots pays as Play vs Bots, its PIN notwithstanding.
      private function checkDropCardRooms() : void
      {
         var cases:Array = [["private", true, [], false], ["private with bots", true, ["B"], true],
            ["open", false, [], true], ["bots without a PIN", false, ["B"], true]];
         for each(var c:Array in cases)
         {
            tellRoom(1001, c[1], true, 0, c[1] ? "00110" : null, 0, c[2]);
            if(Win.me.matchTakesDropCard != c[3])
               failures.push("drop card: " + c[0] + " room's match " + (c[3] ? "would take none" : "would take a card"));
         }
      }

      private function checkSquads() : void
      {
         tell(["S1;M;3;0","0;61;5;5;2;0","1;62;13;5;3;1","2;63;12;3;6;0"]);
         // The room's view: Bob (the asker) and Carol a pair, Dave and Erin another.
         var want:Object = {"Alice":["",false], "Bob":["1",true], "Carol":["1",true], "Dave":["2",false], "Erin":["2",false]};
         var texts:Array = [];
         tellRoom(1003, false, false, 0, null, 0, []);
         walk(win,[],texts,0,0,[]);
         var plain:Object = namePlaces(texts);
         texts = [];
         tellRoom(1003, false, false, 0, null, 0, ["S;01122"]);
         walk(win,[],texts,0,0,[]);
         checkTags("squads in the room", texts, plain, want);
         // A private room's two teams, its owner Alice: Alice and Bob a pair on team 1.
         texts = [];
         tellRoom(1001, true, true, 0, "00110", 0, []);
         walk(win,[],texts,0,0,[]);
         plain = namePlaces(texts);
         texts = [];
         tellRoom(1001, true, true, 0, "00110", 0, ["S;11220"]);
         walk(win,[],texts,0,0,[]);
         checkTags("squads in a private room", texts, plain,
            {"Alice":["1",true], "Bob":["1",true], "Carol":["2",false], "Dave":["2",false], "Erin":["",false]});
         // The list's side panel, its room chosen: the members' list (`S1;G`) with the marks.
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;1;0","1003;2;15;8;5;0;0;0;0;Alice;0;11"]);
         var rows:Array = [];
         walk(win,[],[],0,0,[]);
         findRows(win, rows);
         for each(var row:Sprite in rows)
            if(row.name == "1003")
               row.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN));
         var members:Function = function(marks:Array):Array
         {
            var names:Array = ["S1;G;1003;5"];
            for(var i:int = 0; i < WHO.length; i++)
            {
               names.push(["P",i,15,i == 0 ? 1 : 0,i == 1 ? 1 : 0,0,0,0,0,11 + i,marks[i]].join(";"));
               names.push(WHO[i]);
            }
            tell(names);
            var seen:Array = [];
            walk(win,[],seen,0,0,[]);
            return seen;
         };
         plain = namePlaces(members([0,0,0,0,0]));
         checkTags("squads in the list's side panel", members([0,1,1,2,2]), plain, want);
      }

      // A squad's soldier goes into no room on its own (squads.md): Join and New room greyed in
      // the list; its commander's are not.
      private function checkSoldier() : void
      {
         var Info:Object = loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.controls.PlayerInfo");
         var lit:Function = function(soldier:Boolean):Array
         {
            Info.isInSquad = true;
            Info.commander = !soldier;
            tell(["S1;N;0;0;0"]);
            tell(["S1;L;1;0","1003;2;15;8;5;0;0;0;0;Alice;0;11"]);
            var buttons:Array = [];
            walk(win,[],[],0,0,buttons);
            var join:* = null;
            var make:* = null;
            for each(var b:* in buttons)
            {
               if(b.label == "Join")
                  join = b;
               if(b.label == HarnessText.DATA.english.st_srp_rooms_new)
                  make = b;
            }
            return [join != null && join.enabled, make != null && make.enabled, join != null && make != null];
         };
         var soldier:Array = lit(true);
         var leader:Array = lit(false);
         Info.isInSquad = false;
         Info.commander = true;
         tell(["S1;N;0;0;0"]);
         trace("ROOMS a soldier's Join " + (soldier[0] ? "lit" : "greyed") + ", New room " + (soldier[1] ? "lit" : "greyed")
            + "; its commander's Join " + (leader[0] ? "lit" : "greyed") + ", New room " + (leader[1] ? "lit" : "greyed"));
         if(!soldier[2] || !leader[2])
            failures.push("soldier: the list's Join or New room not found");
         else if(soldier[0] || soldier[1] || !leader[0] || !leader[1])
            failures.push("soldier: Join and New room must be greyed for a soldier only");
      }

      // The top bar's Play (the lobby's StatusPanel, its symbol SrvTopMenuContainer): a soldier's
      // greyed Play says "In squad", in a room or its queue it is the rooms' Leave ("Leave room",
      // "Leave queue", lit); each in capitals (as the game's PLAY), whole in every language;
      // its leader's is the game's own PLAY.
      private function checkInSquad() : void
      {
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var Info:Object = domain.getDefinition("survarium.controls.PlayerInfo");
         var Loc:Object = domain.getDefinition("survarium.data.LocalizationData");
         var panel:*;
         try
         {
            panel = new (domain.getDefinition("SrvTopMenuContainer") as Class)();
         }
         catch(err:Error)
         {
            failures.push("in squad: the top bar: " + err);
            return;
         }
         if(panel.right_corner.btnShowDailyMessage.visible)
            failures.push("daily progress strip still visible");
         var btn:* = panel.playBtn;
         btn.label = "PLAY";
         btn.validateNow();
         var said:Array = [];
         // What Play says and what of it fits: `key`'s text in capitals.
         var fits:Function = function(what:String, language:String, key:String):void
         {
            btn.validateNow();
            var want:String = String(HarnessText.DATA[language][key]).toUpperCase();
            var field:TextField = btn.textField as TextField;
            said.push(what + " " + language + " " + btn.label + (field != null ? " " + Math.round(field.textWidth) + "/" + Math.round(field.width - 4) : ""));
            if(btn.label != want)
               failures.push(what + ", " + language + ": Play says " + btn.label + ", not " + want);
            else if(field == null || field.textWidth * (1 + FIT_MARGIN) > field.width - 4)
               failures.push(what + ", " + language + ": \"" + btn.label + "\" does not fit Play");
         };
         for each(var language:String in HarnessText.LANGUAGES)
         {
            Loc.setData(HarnessText.DATA[language]);
            Info.isInSquad = true;
            Info.commander = false;
            panel.showRoomsPlay(false,false,false,false,false,"");
            fits("in squad", language, "st_srp_play_in_squad");
            if(btn.enabled)
               failures.push("in squad, " + language + ": Play lit for a soldier");
            Info.commander = true;
            panel.showRoomsPlay(false,false,false,false,true,"");
            if(btn.label != "PLAY")
               failures.push("in squad, " + language + ": the leader's Play says " + btn.label);
            Info.isInSquad = false;
            panel.showRoomsPlay(true,false,false,false,true,Loc.getName("st_srp_rooms_leave_room"));
            fits("leave room", language, "st_srp_rooms_leave_room");
            panel.showRoomsPlay(false,true,false,false,true,Loc.getName("st_srp_rooms_leave_queue"));
            fits("leave queue", language, "st_srp_rooms_leave_queue");
            if(!btn.enabled)
               failures.push("leave queue, " + language + ": Play greyed");
            panel.showRoomsPlay(false,false,false,false,true,"");
            if(btn.label != "PLAY")
               failures.push(language + ": Play out of the room says " + btn.label);
         }
         Info.isInSquad = false;
         Loc.setData(HarnessText.DATA.english);
         trace("ROOMS Play: " + said.join(", "));
      }

      // The match settings' "Player vs Bots" (survarium.gsearch.MatchMakingSettings): its place, its
      // text in every language, what a press opens after a last room of either kind, and who may not.
      private function checkBotsLine() : void
      {
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var Info:Object = domain.getDefinition("survarium.controls.PlayerInfo");
         var Loc:Object = domain.getDefinition("survarium.data.LocalizationData");
         // Made and laid out before its texts come, as in the game.
         Loc.setData(null);
         var settings:* = new (domain.getDefinition("SrvTopMenuContainer") as Class)().matchSettings;
         settings.dispatchEvent(new Event(Event.RENDER));
         var line:* = settings.getChildByName("botsGame");
         if(line == null)
         {
            failures.push("match settings: no Player vs Bots");
            return;
         }
         var btn:* = line.checkBoxTrainingBattle;
         var order:Array = [settings.pvpGame, line, settings.freeGame, settings.clanGame, settings.trainingGame];
         for(var i:int = 1; i < order.length; i++)
            if(order[i].y != int(order[i - 1].y + order[i - 1].sectionBack.height))
               failures.push("match settings: line " + i + " at " + order[i].y + ", not under the one before it");
         var said:Array = [];
         for each(var language:String in HarnessText.LANGUAGES)
         {
            Loc.setData(HarnessText.DATA[language]);
            settings.updateBots();
            btn.validateNow();
            var field:TextField = btn.textField as TextField;
            // The field is drawn narrower than it is, by its own scale (its button's undoes it).
            var room:Number = field.width / field.scaleX - 4;
            said.push(language + " " + btn.label + " " + Math.round(field.textWidth) + "/" + Math.round(room));
            if(btn.label != String(HarnessText.DATA[language].st_srp_pvb_title).toUpperCase() || field.textWidth * (1 + FIT_MARGIN) > room)
               failures.push("match settings, " + language + ": \"" + btn.label + "\" is not whole");
         }
         Loc.setData(HarnessText.DATA.english);
         trace("ROOMS match settings: " + said.join(", "));
         var ButtonEvent:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         var press:Function = function():void
         {
            Object(win).show(false);
            settings.updateBots();
            btn.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
         };
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;1", "1;117;2;1;4;0;1"]);
         for each(var last:Array in [["players alone", "S1;F;1;8;1;0;30;;0042", 8], ["bots, 6 a side", "S1;F;1;8;1;0;30;;;6;0", 6]])
         {
            tell([last[1], "E;0;3"]);
            press();
            if(!win.visible)
               failures.push("match settings: a press opens no rooms window");
            createForm("Player vs Bots, last room of " + last[0], last[2], 0, "2 / 2", null);
         }
         Info.isInSquad = true;
         Info.commander = false;
         press();
         trace("ROOMS match settings, a soldier: " + (btn.enabled ? "lit" : "greyed") + ", \"" + btn.data.name + "\"");
         if(btn.enabled || win.visible || String(HarnessText.DATA.english.st_srp_rooms_code_17).indexOf(btn.data.name) != 0)
            failures.push("match settings: Player vs Bots for a soldier");
         Info.isInSquad = false;
         Info.commander = true;
         settings.updateBots();
         if(!btn.enabled || btn.data.name != HarnessText.DATA.english.st_srp_pvb_hint)
            failures.push("match settings: Player vs Bots greyed after the squad");
         // Matches with bots off: no map of the list is theirs.
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;0", "1;117;2;1;4;0;0"]);
         btn.enabled = true;
         Object(win).show(false);
         btn.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
         trace("ROOMS match settings, bots off: " + (btn.enabled ? "lit" : "greyed") + ", \"" + btn.data.name + "\"");
         if(btn.enabled || win.visible || btn.data.name != HarnessText.DATA.english.st_srp_pvb_off)
            failures.push("match settings: Player vs Bots with bots off");
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;1", "1;117;2;1;4;0;1"]);
         settings.updateBots();
         if(!btn.enabled)
            failures.push("match settings: Player vs Bots greyed after bots are on");
         Object(win).show(true);
      }

      // The list's rows (their sprites are named by their rooms' keys).
      private static function findRows(at:DisplayObject, rows:Array) : void
      {
         var box:DisplayObjectContainer = at as DisplayObjectContainer;
         if(box == null)
            return;
         if(box is Sprite && Sprite(box).buttonMode && /^\d+$/.test(box.name))
            rows.push(box);
         for(var i:int = 0; i < box.numChildren; i++)
            findRows(box.getChildAt(i), rows);
      }

      // Every button `what` shows whose label its field cuts.
      private function cutButtons(what:String) : Array
      {
         var buttons:Array = [];
         walk(win,[],[],0,0,buttons);
         var misses:Array = [];
         for each(var b:* in buttons)
         {
            // Drawn as the next frame draws it; the label counter-scaled to the button's size
            // (its own width, unscaled, is what its text gets).
            b.validateNow();
            var label:TextField = b.textField as TextField;
            var room:Number = label != null ? label.width / label.scaleX - 4 : 0;
            if(label != null && label.textWidth * (1 + FIT_MARGIN) > room)
               misses.push(what + ": button \"" + b.label + "\" cut: " + Math.round(label.textWidth) + " in " + Math.round(room));
         }
         return misses;
      }

      // What `what` shows: every shown text's drawn extent (its alignment in its field, the margin
      // added), a single-line one cut at its field's end, and any two on one line that meet; every
      // button's label cut (cutButtons); what is off its row (RowMeasure).
      private function overlaps(what:String) : Array
      {
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         if(rowMeasure == null)
            rowMeasure = new RowMeasure(loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.rooms.RoomsLook") as Class);
         var misses:Array = cutButtons(what).concat(rowMeasure.off(win).map(function(off:String, ... rest):String
         {
            return what + ": " + off;
         }));
         var spans:Array = [];
         for each(var t:Object in texts)
         {
            var f:TextField = t.field as TextField;
            if(f.text == "" || f.type == "input")
               continue;
            var w:Number = f.textWidth * (1 + FIT_MARGIN);
            // Cut by its field, or to it (RoomsLook.fitName: its dots; the harness's names are short).
            if(!f.wordWrap && (w > f.width - 4 || f.text.charAt(f.text.length - 1) == "…"))
               misses.push(what + ": \"" + f.text + "\" cut: " + Math.round(f.textWidth) + " in " + Math.round(f.width - 4));
            // What shows of it: a field clips its line (a cut one is a miss above).
            w = Math.min(w, f.width - 4);
            var align:String = f.getTextFormat().align;
            var left:Number = t.x + 2;
            if(align == "right")
               left = t.x + f.width - 2 - w;
            else if(align == "center")
               left = t.x + (f.width - w) / 2;
            spans.push({"text":f.text, "left":left, "right":left + w, "top":t.y + 2, "bottom":t.y + 2 + f.textHeight});
         }
         for(var i:int = 0; i < spans.length; i++)
            for(var j:int = i + 1; j < spans.length; j++)
            {
               var a:Object = spans[i];
               var c:Object = spans[j];
               var high:Number = Math.min(a.bottom, c.bottom) - Math.max(a.top, c.top);
               if(high > 0.3 * Math.min(a.bottom - a.top, c.bottom - c.top) && a.left < c.right + 2 && c.left < a.right + 2)
                  misses.push(what + ": \"" + a.text + "\" meets \"" + c.text + "\"");
            }
         return misses;
      }

      private function checkStandingBots(humans:int, bots:int):void
      {
         var voting:Boolean = humans == 1;
         var names:Array = [["S1","R",1008,2,15,8,30,voting ? 3 : 2,124,0,8,humans,1008,0,0,1,0,bots,4].join(";")];
         if(voting)
         {
            var maps:Array = [219,67,73,79,86,92,98,104];
            var pool:Array = ["S1;M;8;0"];
            for(var c:int = 0; c < maps.length; c++)
            {
               var mode:int = c == 0 ? 6 : c == 3 || c == 7 ? 21 : 2;
               pool.push([c,maps[c],c + 1,1,mode,0,c < 4 ? 1 : 0].join(";"));
               names.push(["C",c,maps[c],0,0,mode].join(";") + (c == 3 ? ";2;1" : c == 7 ? ";4;3" : ""));
            }
            tell(pool);
         }
         for(var i:int = 0; i < humans; i++)
            names.push(["P",i,2,i == 0 ? 1 : 0,i == 0 ? 1 : 0,voting ? 0 : 1,0,0,"Player" + i].join(";"));
         names.push(voting ? "L;0" : "L;61");
         tell(names);
         if(voting)
         {
            var cards:Array = [];
            voteCards(win,cards);
            trace("ROOMS standing BOT vote cards " + cards.length);
            if(cards.length != 8)
               failures.push("standing BOT vote showed " + cards.length + " of 8 cards");
            for each(var tile:Sprite in cards)
            {
               checkEmblems(tile, tile.name == "3" ? [2,1] : tile.name == "7" ? [4,3] : [], failures);
               var labels:Array = [];
               walk(tile, [], labels, 0);
               var expected:String = int(tile.name) < 4 ? "WITH BOTS" : "PvP";
               if(!labels.some(function(t:*, ... rest):Boolean { return t.text == expected; }))
                  failures.push("mixed vote card " + tile.name + " missing " + expected);
               if(int(tile.name) == 0 && !labels.some(function(t:*, ... rest):Boolean {
                  return t.text == "PROTECTIVE DEVICE: BLACKOUT";
               }))
                  failures.push("mixed vote missing the Blackout bot card");
            }
            if(cards.length == 8 && cards[4].y >= cards[0].y)
               failures.push("mixed vote must put PvP maps above bot maps");
            var waiting:Array = names.concat();
            waiting[0] = "S1;R;1008;2;15;8;30;0;0;0;8;1;1009;0;0;1;0;0;4";
            tell(waiting);
            var hints:Array = [];
            walk(win, [], hints, 0);
            if(!hints.some(function(t:*, ... rest):Boolean { return t.text == HarnessText.DATA.english.st_srp_rooms_vote_bots; }))
               failures.push("mixed vote missing the solo hint");
            tell(names);
         }
         var texts:Array = [];
         walk(win,[],texts,0);
         var shown:int = 0;
         for each(var field:Object in texts)
            if(field.text == "BOT")
               shown++;
         trace("ROOMS standing BOT " + humans + " humans, " + shown + " bots");
         if(shown != bots)
            failures.push("standing BOT with " + humans + " humans showed " + shown + " of " + bots + " bots");
      }

      // The selected room's footer owns its queue action; there is no
      // duplicate cancellation button above the list.
      private function checkQueueButton():void
      {
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;1;0", "1001;2;15;8;16;0;0;0;0;QueueDemo01;0;0"]);
         queueButton("before queue", "Queue", false);
         tell(["S1;N;0;1001;1"]);
         queueButton("queued", "Leave queue", true);
         // The selected room may show a free seat before admission runs.
         tell(["S1;L;1;0", "1001;2;15;8;15;0;0;0;0;QueueDemo01;0;1"]);
         queueButton("queued while a place frees", "Leave queue", true);
         tell(["S1;L;1;0", "1001;2;15;8;16;0;0;0;0;QueueDemo01;0;0"]);
         tell(["S1;N;0;0;0"]);
         queueButton("queue cancelled", "Queue", false);
         // Same 8 v 8. Four more roster indices are available in the first case.
         tell(["S1;L;1;0", "1001;2;15;8;7;2;124;61;0;BOT;9;4"]);
         queueButton("standing BOT with replacements", "Join", false);
         tell(["S1;L;1;0", "1001;2;15;8;11;2;124;61;0;BOT;5;0"]);
         queueButton("standing BOT at roster limit", "Queue", false);
      }

      // Play's preset offer (presets.md, the owner's of 2026-10-30): Play that would queue is
      // offered a room of the other bracket as a Join of it is (the same popup and text), its
      // first button "Queue" (Play as it is) beside "Switch and enter"; Play into the room it
      // takes keeps "Enter anyway". The first button closes the popup.
      private function checkPlayOffer():void
      {
         playOffer("Play would queue, gear over a lower room", "S1;O;1002;2;2;10;15;10;1", "Queue",
            "Your gear 3 is over the room's max level 2. Loadout 2 is level 2.");
         playOffer("Play would queue, a higher room", "S1;O;1003;1;2;14;5;15;1", "Queue",
            "Room max level 3, your gear 1. Loadout 2 is level 3.");
         playOffer("Play would enter an empty room, lower gear", "S1;O;1002;2;2;10;15;10;2;7", "Enter empty room",
            "Your gear 3 is over the room's max level 2. Loadout 2 is level 2.");
         playOffer("Play would enter an empty room, full higher room", "S1;O;1003;1;2;14;5;15;3;16", "Enter empty room",
            "Room max level 3, your gear 1. Loadout 2 is level 3.", null, "Switch and queue");
         playOffer("No saved loadout fits", "S1;O;1002;4;0;0;15;5;3;16", "Enter empty room",
            "Your gear is level 3. You can change it in the lobby for a room capped at level 1.", null, "Lobby");
         playOffer("Play into its room", "S1;O;1002;1;2;8;5;10;0", "Enter anyway",
            "Room max level 2, your gear 1. Loadout 2 is level 2.");
         // A full room's Queue (the owner's of 2026-11-01): Join's offer, its first button "Queue"
         // (the queue as it is) for a higher loadout, "Exit" for gear over the max.
         playOffer("Queue of a full room, a higher loadout", "S1;O;1001;1;2;15;10;15;0", "Queue",
            "Room max level 3, your gear 2. Loadout 2 is level 3.", "1001;2;15;8;16;0;0;0;0;QueueDemo01;0;0");
         playOffer("Queue of a full room, gear over its max", "S1;O;1001;2;2;10;15;10;0", "Exit",
            "Your gear 3 is over the room's max level 2. Loadout 2 is level 2.", "1001;2;10;8;16;0;0;0;0;QueueDemo01;0;0");
      }

      // Play pressed, or (`full`, a full room's list row) that room's Queue in the list; then the
      // server's offer `row`.
      private function playOffer(what:String, row:String, first:String, why:String, full:String = null, accept:String = "Switch and enter"):void
      {
         tell(["S1;N;0;0;0"]);
         try
         {
            if(full == null)
               win["quickPlay"]();
            else
               pressQueue(full);
         }
         catch(err:Error)
         {
            failures.push(what + ": " + (full == null ? "Play" : "Queue") + ": " + err.message);
            return;
         }
         tell([row]);
         var buttons:Array = [];
         var texts:Array = [];
         walk(win,[],texts,0,0,buttons);
         var sw:* = null;
         var left:* = null;
         for each(var b:* in buttons)
            if(b.label == accept)
               sw = b;
         for each(b in buttons)
            if(sw != null && b.label == first && b.y == sw.y && b.x < sw.x)
               left = b;
         var said:Boolean = texts.some(function(t:*, ... rest):Boolean
         {
            return t.text == why;
         });
         trace("ROOMS " + what + ": " + (left != null ? left.label : "no " + first) + " | "
            + (sw != null ? sw.label : "no Switch and enter") + (said ? "" : " (text missing)"));
         if(sw == null || left == null)
         {
            failures.push(what + ": expected " + first + " beside Switch and enter");
            return;
         }
         if(!said)
            failures.push(what + ": the popup does not say '" + why + "'");
         var ButtonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         left.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
         buttons = [];
         walk(win,[],[],0,0,buttons);
         for each(b in buttons)
            if(b.label == accept)
               failures.push(what + ": the popup stays after " + first);
      }

      // The list's row of room `key` chosen.
      private function selectRow(key:String):void
      {
         var rows:Array = [];
         findRows(win, rows);
         for each(var row:Sprite in rows)
            if(row.name == key)
               row.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN));
      }

      // The window's button labelled `label` pressed.
      private function pressLabel(label:String):void
      {
         var buttons:Array = [];
         walk(win,[],[],0,0,buttons);
         for each(var b:* in buttons)
            if(b.label == label)
            {
               var ButtonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               b.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
               return;
            }
         failures.push("no " + label + " button");
      }

      // The list of the one full room `full`, its Queue pressed.
      private function pressQueue(full:String):void
      {
         tell(["S1;L;1;0", full]);
         var buttons:Array = [];
         walk(win,[],[],0,0,buttons);
         for each(var b:* in buttons)
            if(b.label == "Queue")
            {
               var ButtonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               b.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
               return;
            }
         throw new Error("no Queue button");
      }

      private function queueButton(what:String, expected:String, enabled:Boolean):void
      {
         var buttons:Array = [];
         walk(win,[],[],0,0,buttons);
         var actions:Array = buttons.filter(function(b:*, ... rest):Boolean
         {
            return b.label == "Join" || b.label == "Queue" || b.label == "Leave queue";
         });
         if(actions.length != 1 || actions[0].label != expected)
            failures.push(what + ": expected one " + expected + " button");
         else if(enabled && !actions[0].enabled)
            failures.push(what + ": leaving the queue is disabled");
         else if(actions[0].y < 100)
            failures.push(what + ": queue action is above the room list");
         trace("ROOMS " + what + ": " + actions.length + " action(s), "
            + (actions.length ? actions[0].label : "missing"));
      }

      private function checkPlayerMenus():void
      {
         try
         {
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            var Lobby:Object = domain.getDefinition("LobbyMenu");
            var Menu:Object = domain.getDefinition("survarium.controls.SrvContextMenu");
            var Player:Object = domain.getDefinition("survarium.controls.PlayerInfo");
            var Friends:Object = domain.getDefinition("survarium.friends.FriendsMenu");
            var friends:Object = new (domain.getDefinition("SrvFriendsMenuReskin") as Class)();
            Menu.registerStage(stage,this);
            Menu.setPatternt(new (domain.getDefinition("ContextPattern") as Class)());
            Player.nickname = "Alice";
            Player.commander = true;
            Player.isSquadFull = false;
            friends.setPlayers([]);
            friends.setPlayers([],false);
            // The menu's names, from the second entry on: the friend action, the two mute entries that
            // change Bob's state (the server's ignore list: every muted player, a <muted> one's id with
            // bit 31), then message and squad.
            var names:Function = function():String
            {
               var items:Object = Menu.getInstance().contextList.list.dataProvider;
               var out:Array = [];
               for(var i:int = 1; i < items.length; i++)
                  out.push(items[i].name);
               return out.join("|");
            };
            var self:RoomsHarness = this;
            var menuFor:Function = function(what:String, want:String):void
            {
               Lobby.showPlayerInfoMenu("Bob",17,0,self);
               var got:String = names();
               trace("ROOMS player menu, " + what + ": " + got);
               if(got != want)
                  failures.push("player menu, " + what + ": " + got + ", not " + want);
            };
            menuFor("a stranger not muted", "#add_to_friends|#st_srp_hud_mute_hide|#st_srp_hud_mute_mask|#send_message|#invite_to_squad");
            friends.setPlayers([{id:123,name:"Bob",status:0}]);
            friends.setPlayers([{id:456,name:"Bob"}],false);
            menuFor("a friend hidden", "#remove_from_friends|#st_srp_hud_mute_mask|#st_srp_hud_unmute|#send_message|#invite_to_squad");
            if(Friends.getFriend("Bob").id != 123 || Friends.getIgnoredPlayer("Bob").id != 456)
               failures.push("the pushed friend and ignore lists' ids");
            friends.setPlayers([{id:uint(456 | 0x80000000),name:"Bob"}],false);
            menuFor("a friend shown as <muted>", "#remove_from_friends|#st_srp_hud_mute_hide|#st_srp_hud_unmute|#send_message|#invite_to_squad");
            friends.setPlayers([]);
            friends.setPlayers([],false);
            menuFor("unmuted, no longer a friend", "#add_to_friends|#st_srp_hud_mute_hide|#st_srp_hud_mute_mask|#send_message|#invite_to_squad");
            Player.commander = false;
            Lobby.showPlayerInfoMenu("Bob",17,0,this);
            if(Menu.getInstance().contextList.list.dataProvider.length != 5)
               failures.push("non-commander can invite to squad");
            Player.commander = true;
            Player.isSquadFull = true;
            Lobby.showPlayerInfoMenu("Bob",17,0,this);
            if(Menu.getInstance().contextList.list.dataProvider.length != 5)
               failures.push("full squad can invite another player");
            Lobby.showPlayerInfoMenu("Alice",17,0,this);
            if(Menu.getInstance().contextList.list.dataProvider.length != 1)
               failures.push("own player menu has social actions");
            Menu.hide();
            Lobby.showPlayerInfoMenu("",17,0,this);
            if(Menu.visisble)
               failures.push("empty player name opened a menu");
            Player.isSquadFull = false;
            trace("ROOMS player menu: friend/remove, the two mute entries of each state, message, squad guards and self");
         }
         catch(err:Error)
         {
            failures.push("player menus: " + err.getStackTrace());
         }
      }

      // Exercise the lobby's actual recurring layer adjustment. Background
      // panels may be re-added, but only opening a window changes its priority.
      private function checkWindowOrder():void
      {
         try
         {
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            var lobby:Object = loader.content;
            lobby.squadList = new (domain.getDefinition("survarium.friends.SquadList") as Class)();
            lobby.chat = null;
            var room:Sprite = new Sprite();
            var history:Sprite = new Sprite();
            lobby.addChild(room);
            lobby.addChild(history);
            for(var i:int = 0; i < 3; i++)
            {
               lobby.addChild(lobby.squadList);
               lobby.layerRoomsWindow(room);
               if(lobby.getChildIndex(lobby.squadList) >= lobby.getChildIndex(room))
                  failures.push("Squad covered the room");
               if(lobby.getChildIndex(history) <= lobby.getChildIndex(room))
                  failures.push("History opened last was covered by a room frame");
            }
            lobby.setChildIndex(room,lobby.numChildren - 1);
            lobby.layerRoomsWindow(room);
            if(lobby.getChildIndex(room) <= lobby.getChildIndex(history))
               failures.push("room reopened last did not stay above History");
            lobby.setChildIndex(history,lobby.numChildren - 1);
            lobby.layerRoomsWindow(room);
            if(lobby.getChildIndex(history) <= lobby.getChildIndex(room))
               failures.push("History reopened last did not stay above room");
            trace("ROOMS most recently opened window stays on top across side-panel updates");
            // The notifications that come up by themselves (a match's report
            // after the results) stay over the room, however it came up.
            var popups:Object = new (domain.getDefinition("SrvNotificationList") as Class)();
            var before:Object = lobby.notificationListTemp;
            lobby.notificationListTemp = popups;
            lobby.addChild(popups);
            for(i = 0; i < 3; i++)
            {
               lobby.setChildIndex(room,lobby.numChildren - 1);
               lobby.layerRoomsWindow(room);
               if(lobby.getChildIndex(popups) <= lobby.getChildIndex(room))
                  failures.push("a match's report popped up under the room");
            }
            lobby.removeChild(popups);
            lobby.notificationListTemp = before;
            trace("ROOMS the notifications that pop up stay over the room");
            // Use the production modal-order owner with lightweight results;
            // the full victory screen requires the game's player dictionaries.
            var Layers:Object = domain.getDefinition("survarium.rooms.RoomLayers");
            var results:Sprite = new Sprite();
            var dimmer:Sprite = new Sprite();
            lobby.addChild(dimmer);
            lobby.addChild(results);
            lobby.setChildIndex(room,lobby.numChildren - 1);
            for(i = 0; i < 3; i++)
            {
               Layers.belowResults(room,results,dimmer);
               lobby.addChild(lobby.squadList);
               lobby.layerRoomsWindow(room);
               if(lobby.getChildIndex(room) >= lobby.getChildIndex(dimmer) || lobby.getChildIndex(room) >= lobby.getChildIndex(results))
                  failures.push("late room state covered match results or their dimmer");
            }
            results.visible = false;
            lobby.setChildIndex(room,lobby.numChildren - 1);
            Layers.belowResults(room,results,dimmer);
            if(lobby.getChildIndex(room) <= lobby.getChildIndex(results))
               failures.push("closed results still constrained room order");
            trace("ROOMS post-match results stay above late room state until closed");
         }
         catch(err:Error)
         {
            failures.push("window order: " + err);
         }
      }

      // The window told an answer, a row a field list.
      private function tell(names:Array) : Boolean
      {
         var rows:Array = [];
         for(var r:int = 0; r < names.length; r++)
         {
            rows.push({
               "place":STATE - 1 + r,
               "nickname":names[r]
            });
         }
         try
         {
            Win.take(rows);
         }
         catch(err:Error)
         {
            failures.push(names[0] + ": " + err.message);
            return false;
         }
         return true;
      }

      // The row of the list whose room is `name`: its cells' texts and its sprite's place in the
      // window (the chosen room's name beside the list is in no row).
      private static function rowOf(texts:Array, name:String) : Object
      {
         for each(var t:Object in texts)
         {
            if(t.text != name || !(t.parent is Sprite) || !Sprite(t.parent).buttonMode)
               continue;
            var cells:Array = [];
            for each(var u:Object in texts)
               if(u.parent == t.parent)
                  cells.push(u.text);
            return {"cells": cells, "y": t.y - t.field.y};
         }
         return null;
      }

      // The list told `names`: each room of `parts` (its name to its part's text) under that
      // part's head, the last head above it, and the chosen room's facts with a "Max level" when
      // `factsMax`.
      private function checkList(what:String, names:Array, parts:Object, factsMax:Boolean) : void
      {
         if(!tell(names))
         {
            return;
         }
         var say:Object = HarnessText.DATA.english;
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         var said:Array = [];
         for(var name:String in parts)
         {
            var row:Object = rowOf(texts,name);
            var head:Object = null;
            for each(var t:Object in texts)
               if([say.st_srp_rooms_part_open, say.st_srp_rooms_part_bots, say.st_srp_rooms_part_pin].indexOf(t.text) >= 0
                  && row != null && t.y < row.y && (head == null || t.y > head.y))
                  head = t;
            said.push((head != null ? head.text : "no head") + " [" + (row != null ? row.cells.join(", ") : "no row") + "]");
            if(head == null || head.text != say["st_srp_rooms_" + parts[name]])
               failures.push(what + ": " + name + " under " + (head != null ? head.text : "no head"));
         }
         var facts:Boolean = createText(say.st_srp_rooms_max) != null;
         trace("ROOMS " + what + ": " + said.join(", ") + ", facts " + (facts ? "with" : "without") + " Max level");
         if(facts != factsMax)
         {
            failures.push(what + ": the facts' Max level " + (factsMax ? "missing" : "shown"));
         }
      }

      // What a row says of a newcomer, by its last field (`to play`: how many would play if they came
      // now): free places in the match, or the next match where it takes members and none of them
      // now; a full room neither. A server without the field: its free places.
      private function checkNewcomers() : void
      {
         var rows:Array = [["Mid", "8;3;2;905;61;2;Mid;13;13;;4", "4 open"], ["Next", "8;3;2;905;61;2;Next;13;13;;0", "joins next match"],
            ["Full", "8;16;2;905;61;0;Full;0;0;;0", "0 open"], ["Old", "8;3;2;905;61;0;Old;13;5", "5 open"],
            ["Alone", "8;2;2;905;61;2;Alone;8;8;10;8", "8 open"]];
         tell(["S1;L;" + rows.length + ";0"].concat(rows.map(function(row:Array, i:int, ... rest):String
         {
            return (1001 + i) + ";2;15;" + row[1];
         })));
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         var said:Array = [];
         for each(var want:Array in rows)
         {
            var row:Object = rowOf(texts, want[0]);
            said.push(row != null ? row.cells.join(", ") : "no row");
            if(row == null || row.cells.indexOf(want[2]) < 0)
               failures.push("newcomers: " + want[0] + " without \"" + want[2] + "\"");
         }
         trace("ROOMS newcomers: [" + said.join("], [") + "]");
      }

      // The room's own view (the owner's of 2026-10-29): a vote card's mode tag as wide as its name,
      // also after the same card showed a longer one; no vote hint line, none in the banner either
      // (the owner's of 2026-10-30); in its match, the map and
      // mode it is played on (the `L` row) under the banner's hint, whole.
      private function checkRoomView() : void
      {
         var tagOf:Function = function(text:String):Object
         {
            var found:Array = [];
            walk(win,[],found,0,0,[]);
            for each(var t:Object in found)
               if(t.text == text)
               {
                  var cell:* = t.parent;
                  var tag:* = cell.getChildAt(cell.getChildIndex(t.field) - 1);
                  return {"tag": tag.width, "text": t.field.textWidth};
               }
            return null;
         };
         tell(["S1;M;2;0","0;61;5;5;3;0","1;710;1;1;21;0"]);
         tellRoom(1003, false, false, 3, null, 0, [], ["C;0;61;2;1;3","C;1;710;1;0;21"]);
         if(tagOf("PROTECTIVE DEVICE: FACTION WARS") == null)
            failures.push("missing Faction Wars vote card");
         // Card 1 (map 62): Blackout first, then the plain protective device.
         tell(["S1;M;2;0","0;61;5;5;3;0","1;62;13;5;6;0"]);
         tellRoom(1003, false, false, 3, null, 0, []);
         var long:Object = tagOf("PROTECTIVE DEVICE: BLACKOUT");
         tell(["S1;M;2;0","0;61;5;5;3;0","1;62;13;5;2;0"]);
         tellRoom(1003, false, false, 3, null, 0, []);
         var short:Object = tagOf("PROTECTIVE DEVICE");
         // Free for all (mode 8, docs/notes/ffa.md): its card (the third, map 63) names it.
         tell(["S1;M;3;0","0;61;5;5;3;0","1;62;13;5;2;0","2;63;12;3;8;0"]);
         tellRoom(1003, false, false, 3, null, 0, []);
         var ffa:Object = tagOf("FREE FOR ALL");
         // Artifact Hunt (mode 13, artefact_hunt.md): the same card names it.
         tell(["S1;M;3;0","0;61;5;5;3;0","1;62;13;5;2;0","2;63;12;3;13;0"]);
         tellRoom(1003, false, false, 3, null, 0, []);
         var hunt:Object = tagOf("ARTIFACT HUNT");
         trace("ROOMS vote card tag: long " + (long != null ? long.tag + " for " + long.text : "none")
            + ", then short " + (short != null ? short.tag + " for " + short.text : "none")
            + ", free for all " + (ffa != null ? ffa.tag + " for " + ffa.text : "none")
            + ", artifact hunt " + (hunt != null ? hunt.tag + " for " + hunt.text : "none"));
         if(long == null || short == null || ffa == null || hunt == null)
            failures.push("vote card tags not found");
         else if(short.tag > short.text + 20 || long.tag > long.text + 20 || ffa.tag > ffa.text + 20
            || hunt.tag > hunt.text + 20)
            failures.push("a vote card's mode tag is wider than its name (" + short.tag + " for " + short.text + ")");
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         for each(var t:Object in texts)
         {
            if(String(t.text).indexOf("Most votes wins") >= 0)
               failures.push("the vote hint line is still shown");
            if(String(t.text).indexOf("click a card") >= 0)
               failures.push("the banner's vote hint is still shown");
         }
         // In its match on map 62: the map and mode line, not cut.
         tellRoom(1003, false, false, 2, null, 0, ["L;62"]);
         var line:String = null;
         texts = [];
         walk(win,[],texts,0,0,[]);
         for each(var u:Object in texts)
            if(String(u.text).indexOf(" · Protective Device") > 0)
               line = u.text;
         trace("ROOMS in its match, the banner's map line: " + line);
         if(line == null || line.indexOf("…") >= 0)
            failures.push("in its match: no whole map and mode line in the banner (" + line + ")");
      }

      // The chosen room beside the list keeps one layout through its vote: with no card ahead
      // (map 0) and with one (map 61), its name, "Map chosen by vote" or the map's line, and its
      // facts at the same heights (the owner's of 2026-10-29: the card flipped between two).
      private function checkSideStable() : void
      {
         tell(["S1;M;1;0","0;61;5;5;2;0"]);
         var heights:Function = function(map:int):Object
         {
            tell(["S1;L;1;0","1001;8;10;8;9;3;32;" + map + ";0;Kosztinpeter;0;7"]);
            var texts:Array = [];
            walk(win,[],texts,0,0,[]);
            var at:Object = {};
            for each(var t:Object in texts)
               if(t.text == "Kosztinpeter" || t.text == "State" || t.text == "Players" || t.text == "Map chosen by vote")
                  at[t.text] = Math.max(at[t.text] != null ? at[t.text] : -1, t.y);
            return at;
         };
         var none:Object = heights(0);
         var leading:Object = heights(61);
         trace("ROOMS side card, no map: name " + none["Kosztinpeter"] + ", players " + none["Players"] + ", state " + none["State"]
            + ", by vote " + none["Map chosen by vote"] + "; a map ahead: name " + leading["Kosztinpeter"] + ", players "
            + leading["Players"] + ", state " + leading["State"]);
         if(none["Map chosen by vote"] == null)
            failures.push("side card without a map: no \"Map chosen by vote\"");
         for each(var key:String in ["Kosztinpeter", "Players", "State"])
            if(none[key] == null || none[key] != leading[key])
               failures.push("side card: " + key + " moves with the map (" + none[key] + " / " + leading[key] + ")");
      }

      // A map only an open room's card shows (a free-for-all played with a twist only: Military
      // Warehouses, maps_dict 43, level 16; the owner, 2026-11-27: "they don't get an icon in room
      // voting", "it is just empty"): the pool lists it after the private ones, `offered` 0, and
      // its card, an FFA: Racket, is drawn with its map's picture, name and weather. Told the pool
      // without it (what the server sent before), the card has no picture, no name, no mode.
      private function checkShownOnly() : void
      {
         var offered:Array = ["0;61;5;5;3;0;0;1","1;62;13;5;2;0;0;1","2;63;12;3;8;0;0;1"];
         var cards:Array = ["C;0;61;2;1;3","C;1;62;1;0;2","C;2;43;0;0;9","C;3;63;0;0;8"];
         var drawn:Function = function(pool:Array):Object
         {
            tell(["S1;M;" + pool.length + ";0"].concat(pool));
            tellRoom(1003, false, false, 3, null, 0, [], cards);
            var cells:Array = [];
            voteCards(win, cells);
            var card:Sprite = null;
            for each(var cell:Sprite in cells)
               if(cell.name == "2")
                  card = cell;
            // The picture's middle: the map's, not the empty card's colour (RoomsLook.mapRender).
            var middle:int = -1;
            if(card != null)
            {
               var picture:BitmapData = Bitmap(card.getChildAt(0)).bitmapData;
               middle = picture.getPixel(picture.width / 2, picture.height / 2);
            }
            var texts:Array = [];
            walk(win,[],texts,0,0,[]);
            var named:Boolean = false;
            var moded:Boolean = false;
            for each(var t:Object in texts)
            {
               named = named || String(t.text).indexOf("Military") == 0;
               moded = moded || t.text == "FFA: RACKET";
            }
            return {"cards": cells.length, "pictured": card != null, "middle": middle, "named": named, "moded": moded};
         };
         var before:Object = drawn(offered);
         var now:Object = drawn(offered.concat(["3;43;16;1;8;0;0;0"]));
         trace("ROOMS a map only shown (Military Warehouses, FFA: Racket): pool without it " + before.cards
            + " pictured cards, its card named " + before.named + "; with it " + now.cards + " pictured cards, its picture "
            + now.pictured + " (middle 0x" + uint(now.middle).toString(16) + "), named " + now.named + ", " + (now.moded ? "FFA: RACKET" : "no mode"));
         if(before.cards != 3 || before.pictured || before.named)
            failures.push("a map only shown: the pool without it drew its card (" + before.cards + " cards)");
         if(now.cards != 4 || !now.pictured || now.middle == 0x05080B || !now.named || !now.moded)
            failures.push("a map only shown: its card not drawn (" + now.cards + " cards, picture " + now.pictured
               + ", middle 0x" + uint(now.middle).toString(16) + ", named " + now.named + ", mode " + now.moded + ")");
      }

      // The create window laid out as the game's, after checkCardsAt: "Only"'s tip opens beside its
      // button and inside the window, in every language.
      private function checkCreateAt() : void
      {
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var Loc:Object = domain.getDefinition("survarium.data.LocalizationData");
         var tips:Sprite = new Sprite();
         domain.getDefinition("scaleform.clik.controls.ToolTip").tipContainer = tips;
         addChild(tips);
         Loc.setData(HarnessText.DATA.english);
         Object(win).show(true);
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;1", "1;117;2;1;4;0;1"]);
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;0;0"]);
         if(!pressButton(HarnessText.DATA.english.st_srp_rooms_new))
            return;
         win["layout"]();
         var widest:int = 0;
         for each(var language:String in HarnessText.LANGUAGES)
         {
            Loc.setData(HarnessText.DATA[language]);
            // Drawn anew by a press on the choice it has.
            pressNamed("bots:8");
            var only:Sprite = named(win, /^only:4$/)[0];
            var tip:* = Sprite(only.getChildAt(only.numChildren - 1)).getChildAt(0);
            tip.showNow();
            var button:Rectangle = only.getBounds(this);
            var at:Rectangle = tips.numChildren == 1 ? tips.getChildAt(0).getBounds(this) : new Rectangle();
            widest = Math.max(widest, at.width);
            if(at.width < 20 || button.width < 20 || at.intersects(button) || !win.getBounds(this).containsRect(at))
               failures.push("create, " + language + ": Only's tip at " + at + ", its button " + button);
            tip.hideNow();
         }
         trace("ROOMS create: Only's tip beside its button, up to " + widest + " wide");
         removeChild(tips);
         Loc.setData(HarnessText.DATA.english);
      }

      // A press as the game may give it, with the window laid out as the game's: the button going down, then the click that
      // ends it, each to the content or to the control there by then (the press may have drawn it anew). Ruffle gives both to
      // the control, so the events are sent here.
      private static const DELIVERIES:Array = [["content", "control"], ["content", "content"], ["control", "control"]];

      // The names of what is drawn to be pressed; a room's row is named by its key.
      private static const PRESSED:RegExp = /^((bots|modes?|only|onlyMap|versions?|maps?|weather|tile|scroll):|\d+$)/;

      private function get content() : DisplayObjectContainer
      {
         return win.getChildAt(1) as DisplayObjectContainer;
      }

      private function pressAt(at:Point, delivery:Array) : void
      {
         sendMouse(delivery[0], at, [MouseEvent.MOUSE_DOWN]);
         sendMouse(delivery[1], at, [MouseEvent.MOUSE_UP, MouseEvent.CLICK]);
      }

      private function sendMouse(receiver:String, at:Point, events:Array) : void
      {
         var to:DisplayObject = receiver == "control" ? controlAt(at) : null;
         if(to == null)
            to = content;
         var here:Point = to.globalToLocal(at);
         for each(var event:String in events)
            to.dispatchEvent(new MouseEvent(event,true,false,here.x,here.y));
      }

      private function pressMiddle(name:String, delivery:Array) : void
      {
         var found:Array = named(win, new RegExp("^" + name + "$"));
         if(found.length == 1)
            pressAt(middle(found[0]), delivery);
         else
            failures.push("a press on " + name + ": " + found.length + " drawn");
      }

      private function middle(control:DisplayObject) : Point
      {
         var at:Rectangle = control.getBounds(stage);
         return new Point(at.x + at.width / 2, at.y + at.height / 2);
      }

      // The window's named control drawn at a point of the stage, the last one there; a button of the game's hears the
      // mouse from its first frame on.
      private function controlAt(at:Point) : DisplayObject
      {
         var found:DisplayObject = null;
         for each(var control:DisplayObject in named(win, PRESSED))
            if(control.getBounds(stage).containsPoint(at) && showsAt(control, at))
               found = control;
         if(found != null && "label" in found)
            Object(found).validateNow();
         return found;
      }

      // Not a row of a scrolled box where its mask hides it.
      private function showsAt(control:DisplayObject, at:Point) : Boolean
      {
         for(var up:DisplayObject = control; up != null && up != win; up = up.parent)
            if(up.mask != null && !up.mask.getBounds(stage).containsPoint(at))
               return false;
         return true;
      }

      private function mapsCounted() : String
      {
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         for each(var t:Object in texts)
            if(String(t.text).indexOf("MAPS: ") == 0)
               return String(t.text).substr(6);
         return "none";
      }

      private function checkPresses() : void
      {
         pressEveryMap();
         pressHiddenRows();
         pressScrollBar();
         pressVersions();
         pressBesideVersions();
         ownPresses("create");
         pressListRoom();
         pressButton("Back");
         ownPresses("list");
         tellRoom(1003, false, false, 3, null, 0, [], ["C;0;61;2;1;8","C;1;117;1;0;4"]);
         ownPresses("vote");
         tellRoom(1001, true, true, 0, "01010", 0, []);
         ownPresses("room");
      }

      // The create window anew, over these maps of the server's.
      private function openCreate(pool:Array) : void
      {
         tell(["S1;M;" + pool.length + ";0;6.8;8;6.8;10"].concat(pool));
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;0;0"]);
         if(!pressButton("Back") || !pressButton(HarnessText.DATA.english.st_srp_rooms_new))
            failures.push("presses: the create window does not open");
      }

      // Each press acts once, whoever gets it: none of the maps, one picture alone, a weather, a map's name (out, then in),
      // a map alone, a mode (out, then in).
      private function pressEveryMap() : void
      {
         var pool:Array = [];
         for each(var level:int in [1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 25, 26, 29, 31, 32])
            for each(var weather:int in [1, 3, 2])
               pool.push([pool.length, 60 + pool.length, level, weather, 4, 0, 1].join(";"));
         openCreate(pool);
         for each(var delivery:Array in DELIVERIES)
            pressSteps(delivery, [["maps:none", "0 / 48"], ["tile:2_3", "1 / 48"], ["tile:2_3", "0 / 48"], ["tile:2_3", "1 / 48"],
               ["weather:1", "17 / 48"], ["map:2", "15 / 48"], ["map:2", "18 / 48"], ["onlyMap:3", "3 / 48"], ["map:3", "0 / 48"],
               ["onlyMap:3", "3 / 48"], ["mode:4", "0 / 0"], ["mode:4", "3 / 48"], ["maps:all", "48 / 48"]]);
      }

      // Presses each [name, the maps counted after it]; `before` each one, when given, the control it follows on.
      private function pressSteps(delivery:Array, steps:Array, before:String = null) : void
      {
         var got:Array = [];
         for each(var step:Array in steps)
         {
            if(before != null)
               pressMiddle(before, delivery);
            pressMiddle(step[0], delivery);
            var counted:String = mapsCounted();
            got.push(step[0] + " " + counted);
            if(counted != step[1])
               failures.push("a press given to the " + delivery.join(", its click to the ") + ": " + step[0] + " leaves " + counted + ", not " + step[1]);
         }
         trace("ROOMS presses, down to the " + delivery[0] + ", the click to the " + delivery[1] + ": " + got.join(", "));
      }

      // Scrolled row by row: a weather's head takes its own press, not a picture hidden behind it; the foot's strip and
      // the header none for a hidden row.
      private function pressHiddenRows() : void
      {
         pressNamed("maps:none");
         var over:int = 0;
         var strayed:Array = [];
         for(var turn:int = 0; turn < 12; turn++)
         {
            for each(var head:String in ["weather:1", "weather:2"])
            {
               var at:Point = middle(named(win, new RegExp("^" + head + "$"))[0]);
               for each(var row:DisplayObject in named(win, /^(tile|map|onlyMap):/))
                  if(row.getBounds(stage).containsPoint(at))
                     over++;
               pressAt(at, DELIVERIES[0]);
               var on:String = mapsCounted();
               pressAt(at, DELIVERIES[0]);
               if(on != "16 / 48" || mapsCounted() != "0 / 48")
                  strayed.push(head + " after " + turn + " turns: " + on + ", " + mapsCounted());
            }
            for each(var hidden:DisplayObject in named(win, /^(tile|map|onlyMap):/))
            {
               var where:Point = middle(hidden);
               if(hidden.stage == null || controlAt(where) != null || !win.getBounds(stage).containsPoint(where) || onButton(where))
                  continue;
               over++;
               pressAt(where, DELIVERIES[1]);
               if(mapsCounted() != "0 / 48")
               {
                  strayed.push(hidden.name + " hidden after " + turn + " turns: " + mapsCounted());
                  pressNamed("maps:none");
               }
            }
            win.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_WHEEL,true,false,0,0,null,false,false,false,false,-1));
         }
         trace("ROOMS presses over " + over + " hidden rows: " + (strayed.length == 0 ? "none taken by them" : strayed.slice(0, 4).join("; ")));
         if(over < 20 || strayed.length != 0)
            failures.push("a scrolled-out row: " + over + " pressed over, " + strayed.length + " taken: " + strayed.slice(0, 4).join("; "));
      }

      private function onButton(at:Point) : Boolean
      {
         var buttons:Array = [];
         walk(win,[],[],0,0,buttons);
         return buttons.some(function(b:DisplayObject, ... rest):Boolean { return b.getBounds(stage).containsPoint(at); });
      }

      // The bar's thumb, dragged from a press the content got, let go anywhere.
      private function pressScrollBar() : void
      {
         var before:Boolean = stage.hasEventListener(MouseEvent.MOUSE_MOVE);
         sendMouse("content", middle(named(win, /^scroll:thumb$/)[0]), [MouseEvent.MOUSE_DOWN]);
         var dragged:Boolean = stage.hasEventListener(MouseEvent.MOUSE_MOVE);
         stage.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP,true));
         var after:Boolean = stage.hasEventListener(MouseEvent.MOUSE_MOVE);
         trace("ROOMS presses, the scroll bar: " + (dragged ? "dragged" : "not dragged") + (after ? ", never let go" : ""));
         if(before || !dragged || after)
            failures.push("the scroll bar's thumb: listened before " + before + ", dragged " + dragged + ", after " + after);
      }

      // The versions' list opened and one chosen: its box names it, the list is gone and no map is touched.
      private function pressVersions() : void
      {
         openCreate(["0;61;1;1;8;0;1", "1;117;2;1;4;0;1"]);
         var chosen:Array = [];
         for each(var delivery:Array in DELIVERIES)
            for each(var version:Array in [["version:9", "FFA: Racket"], ["version:0", HarnessText.DATA.english.st_srp_rooms_version_any]])
            {
               pressMiddle("versions:open", delivery);
               var open:int = named(win, /^version:/).length;
               pressMiddle(version[0], delivery);
               var shown:Array = [];
               walk(named(win, /^versions:open$/)[0], [], shown, 0);
               chosen.push(shown[0].text);
               if(open != 9 || shown[0].text != version[1] || named(win, /^version:/).length != 0 || mapsCounted() != "2 / 2")
                  failures.push("a press on " + version[0] + " given to the " + delivery.join() + ": " + open + " listed, then \"" + shown[0].text
                     + "\", " + named(win, /^version:/).length + " still listed, maps " + mapsCounted());
            }
         trace("ROOMS presses, a version: " + chosen.join(", "));
      }

      // Beside the open list a press closes it and is still the press of what it is on.
      private function pressBesideVersions() : void
      {
         for each(var delivery:Array in DELIVERIES)
         {
            pressSteps(delivery, [["tile:1_1", "1 / 2"], ["maps:all", "2 / 2"], ["weather:1", "0 / 2"], ["maps:all", "2 / 2"],
               ["maps:none", "0 / 2"], ["map:2", "1 / 2"], ["maps:all", "2 / 2"]], "versions:open");
            if(named(win, /^version:/).length != 0)
               failures.push("a press beside the open versions, given to the " + delivery.join() + ", leaves them open");
         }
      }

      // A room of the list, chosen by one press, joined by two: without its PIN that is refused in words.
      private function pressListRoom() : void
      {
         for each(var delivery:Array in DELIVERIES)
         {
            pressButton("Back");
            tell(["S1;L;1;0", "1001;15;0;8;1;0;0;61;1;Alice;0;0;0;0"]);
            var joins:Array = [];
            for(var press:int = 0; press < 2; press++)
            {
               pressMiddle("1001", delivery);
               joins.push(createText(HarnessText.DATA.english.st_srp_rooms_pin_4_digits) != null);
            }
            trace("ROOMS presses, a room of the list, given to the " + delivery.join() + ": a join after one press " + joins[0] + ", after two " + joins[1]);
            if(joins[0] || !joins[1])
               failures.push("a room of the list pressed, given to the " + delivery.join() + ": a join after one press " + joins[0] + ", after two " + joins[1]);
            // Out of the create window again the list asks for no PIN.
            pressButton(HarnessText.DATA.english.st_srp_rooms_new);
         }
      }

      // A control that hears the mouse by itself is made past the one place for it (survarium.rooms.Presses): none does but
      // the game's own buttons and tips.
      private function ownPresses(view:String) : void
      {
         var own:Array = [];
         var ToolTip:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.controls.ToolTip") as Class;
         var look:Function = function(at:DisplayObjectContainer):void
         {
            for(var i:int = 0; i < at.numChildren; i++)
            {
               var part:DisplayObject = at.getChildAt(i);
               if("label" in part || part is ToolTip)
                  continue;
               if(part.hasEventListener(MouseEvent.MOUSE_DOWN) || part.hasEventListener(MouseEvent.CLICK))
                  own.push(part.name);
               if(part is DisplayObjectContainer)
                  look(DisplayObjectContainer(part));
            }
         };
         look(content);
         if(own.length != 0)
            failures.push(view + ": controls with a press of their own: " + own.join(", "));
      }

      // The room window as a player with no last room opens it, and what each choice does.
      private function checkCreate() : void
      {
         // Blackout on level 1 (the bots play it), Team Deathmatch on level 2 in the evening (they do not).
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;219;1;1;6;0;1", "1;120;2;3;4;0;0"]);
         if(!pressButton(HarnessText.DATA.english.st_srp_rooms_new))
            return;
         // With bots at the server's first size: ready to be made, no PIN needed.
         createForm("create, as it opens", 8, 2, "1 / 1", null);
         pressNamed("bots:6");
         createForm("create, 6 vs 6", 6, 2, "1 / 1", null);
         typePin("12");
         createForm("create, with bots, a short PIN", 6, 2, "1 / 1", "st_srp_rooms_pin_4_digits");
         typePin("1234");
         createForm("create, with bots, a PIN", 6, 2, "1 / 1", null);
         // Players alone: every mode and map, a PIN needed.
         pressNamed("bots:0");
         createForm("create, no bots, a PIN", 0, 0, "2 / 2", null);
         typePin("");
         createForm("create, no bots, no PIN", 0, 0, "2 / 2", "st_srp_rooms_need_pin");
         typePin("1234");
         // "Only" a mode: the maps it is not played on are greyed; the mode off again: none left.
         pressNamed("only:4");
         createForm("create, only Team Deathmatch", 0, 1, "1 / 1", null);
         pressNamed("mode:4");
         createForm("create, no mode", 0, 2, "0 / 0", "st_srp_rooms_need_mode");
         pressNamed("modes:all");
         createForm("create, every mode", 0, 0, "2 / 2", null);
         // The maps: one picture, a map's whole row, a weather's column, all of them.
         pressNamed("tile:1_1");
         createForm("create, a picture out", 0, 0, "1 / 2", null);
         pressNamed("map:2");
         createForm("create, no map", 0, 0, "0 / 2", "st_srp_rooms_need_map");
         pressNamed("weather:3");
         createForm("create, the evenings", 0, 0, "1 / 2", null);
         pressNamed("weather:3");
         createForm("create, no evening", 0, 0, "0 / 2", "st_srp_rooms_need_map");
         pressNamed("maps:all");
         createForm("create, every map", 0, 0, "2 / 2", null);
         Object(win).show(false);
         if(stage.focus != null && win.contains(stage.focus))
            failures.push("hidden room still owns text focus");
         Object(win).show(true);
         checkVersions();
         checkLastRoom();
         checkReasons();
         checkServerRows();
      }

      // What each reason of the server's says, with the numbers its rows carry (server_rows.tsv).
      private static const SERVER_REASONS:Object = {
         "18": "The most bot matches at a time are already running (5/5), try again in a minute",
         "19": "Bots cannot play this map now. Pick another.",
         "20": "Inactive in a bot match. New room with bots in 4:05.",
         "21": "The match could not be made. Try again.",
         "22": "Can play now: 1, needed: 2.",
         "23": "Can play now: 4, most in this mission: 3."
      };

      // The rows the server writes itself (server_rows.tsv: a test of survarium holds the file to them), read by
      // the window: the pool's sizes and how many play a free-for-all; the last
      // room's bots and version; why no match started, beside Create and in the room, whose cards and
      // members are read past the reason's numbers; whom a match in the list takes.
      private function checkServerRows() : void
      {
         var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
         var Loc:Object = domain.getDefinition("survarium.data.LocalizationData");
         var Text:Object = domain.getDefinition("survarium.rooms.RoomsText");
         var say:Object = HarnessText.DATA.english;
         var rows:Object = ServerRows.ROWS;
         var opened:Function = function(form:String):void
         {
            Win.take(rows["out.0"]);
            tell(["S1;L;0;0"]);
            Win.take(rows[form]);
            pressButton(say.st_srp_rooms_new);
         };
         Win.take(rows["pool"]);
         tell(["S1;F;0;8;1;0;30;;;0;0", "E;0;31"]);
         tell(["S1;L;0;0"]);
         pressButton(say.st_srp_rooms_new);
         createForm("server's rows, no last room", 8, 1, "2 / 2", null);
         var sizes:Array = named(win, /^bots:/).map(function(box:Sprite, ... rest):String { return box.name; });
         if(sizes.join() != "bots:0,bots:6,bots:8" || createText("10 players") == null)
            failures.push("server's rows: the pool's sizes read as " + sizes.join() + ", a free-for-all's 10 players " + (createText("10 players") != null));
         pressButton("Back");
         opened("form.bots");
         createForm("server's rows, last room with bots", 6, 1, "1 / 2", null);
         var version:Array = [];
         walk(named(win, /^versions:open$/)[0], [], version, 0);
         if(pinField().text != "0042" || version[0].text != Text.modeName(18))
            failures.push("server's rows, last room with bots: PIN " + pinField().text + ", version " + version[0].text);
         pressButton("Back");
         opened("form.players");
         createForm("server's rows, last room of players alone", 0, 0, "2 / 2", "st_srp_rooms_need_pin");
         pressButton("Back");
         // Nothing missing: a reason is said beside Create.
         opened("form.bots");
         var said:Array = [];
         for(var code:int = 18; code <= 23; code++)
         {
            Win.take(rows["out." + code]);
            var out:Boolean = createText(SERVER_REASONS[code]) != null;
            Win.take(rows["in.0"]);
            Win.take(rows["in." + code]);
            var cards:Array = [];
            voteCards(win, cards);
            var inside:Boolean = createText(SERVER_REASONS[code]) != null;
            var members:Boolean = createText("Bob") != null && createText("Carol") != null;
            said.push(code + (out ? " said" : " not said") + " beside Create," + (inside ? " said" : " not said") + " in the room, " + cards.length + " cards");
            if(!out || !inside || cards.length != 4 || !members)
               failures.push("server's rows, reason " + said[said.length - 1] + (members ? "" : ", no Bob or Carol"));
            Win.take(rows["out.0"]);
            tell(["S1;L;0;0"]);
            pressButton(say.st_srp_rooms_new);
            // Its numbers, in every language.
            var numbers:Array = rows["out." + code].length > 1 ? String(rows["out." + code][1].nickname).split(";") : ["X", "0", "0"];
            for each(var language:String in HarnessText.LANGUAGES)
            {
               Loc.setData(HarnessText.DATA[language]);
               var text:String = Text.codeText(code, int(numbers[1]), int(numbers[2]));
               if(text.length < 5 || text.indexOf("#") >= 0 || text.indexOf("%") >= 0 || language != "english" && text == SERVER_REASONS[code])
                  failures.push("reason " + code + ", " + language + ": \"" + text + "\"");
            }
            Loc.setData(say);
         }
         trace("ROOMS server's rows, reasons: " + said.join("; "));
         pressButton("Back");
         Win.take(rows["list"]);
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         var takes:Array = [rowOf(texts, "Alice"), rowOf(texts, "Dave")].map(function(row:Object, ... rest):String
         {
            return row != null ? row.cells.join(", ") : "no row";
         });
         trace("ROOMS server's rows, the list: [" + takes.join("], [") + "]");
         if(takes[0].indexOf("4 open") < 0 || takes[1].indexOf("joins next match") < 0)
            failures.push("server's rows, the list: " + takes.join("; "));
      }

      // Why no room or no match was made is told once: said beside Create, or in the room, and still
      // there at the next states; gone once the room starts its match.
      private function checkReasons() : void
      {
         var shows:Function = function(what:String, text:String, want:Boolean):void
         {
            if((createText(text) != null) != want)
               failures.push(what + (want ? ": does not say \"" : ": still says \"") + text + "\"");
         };
         var pause:String = "Inactive in a bot match. New room with bots in 4:05.";
         var limit:String = "The most bot matches at a time are already running (5/5), try again in a minute";
         tell(["S1;M;1;0;6.8;8;6.8;10", "0;61;1;1;8;0;1"]);
         tell(["S1;N;0;0;0"]);
         if(!pressButton("Back") || !pressButton(HarnessText.DATA.english.st_srp_rooms_new))
            return;
         tell(["S1;N;20;0;0", "X;245;0"]);
         shows("create refused", pause, true);
         tell(["S1;N;0;0;0"]);
         shows("create refused, the next state", pause, true);
         tellRoom(1001, true, true, 0, "01010", 0, []);
         shows("in a room made after it", pause, false);
         tellRoom(1001, true, true, 0, "01010", 0, ["X;5;5"], null, 5, 18);
         shows("a match not started", limit, true);
         tellRoom(1001, true, true, 0, "01010", 0, []);
         shows("a match not started, the next state", limit, true);
         tellRoom(1001, true, true, 2, "01010", 0, []);
         shows("the match started", limit, false);
         // An open room tries again after its countdown: told in its vote.
         tellRoom(1003, false, false, 3, null, 0, ["X;5;5"], null, 5, 18);
         shows("an open room's match not started, its vote", limit, true);
         tell(["S1;N;0;0;0"]);
         shows("out of the room", limit, false);
         trace("ROOMS reasons: beside Create and in the room, kept over the next state");
      }

      // What the window asks the server for (the test copy records its ExternalInterface calls):
      // Create the room as chosen, Play now its Start too, once, when the room is there; none for a
      // room refused, or for one made by Create after it.
      private function checkAsks() : void
      {
         var say:Object = HarnessText.DATA.english;
         var asked:Array = loader.contentLoaderInfo.applicationDomain.getDefinition("HarnessExternal").calls;
         // The create a test of survarium reads as this room.
         var room:String = "find_players " + ServerRows.ROWS["create"][0].nickname;
         var start:String = "request_players_range " + loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.rooms.RoomsWire").START + " 1";
         Object(win).show(true);
         // Opened before the server's pool is in: nothing to choose yet, then as any first room.
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;0;0"]);
         if(!pressButton(say.st_srp_rooms_new))
            return;
         createForm("create, no pool yet", 0, 0, "0 / 0", "st_srp_pvb_checking");
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;1", "1;117;2;1;4;0;1"]);
         createForm("create, opened before the pool", 8, 0, "2 / 2", null);
         if(!pressButton("Back"))
            return;
         for each(var step:Array in [["Create", say.st_srp_rooms_create, false, [room]], ["Play now", say.st_srp_rooms_play_now, false, [room, start]],
            ["Play now, refused", say.st_srp_rooms_play_now, true, [room]], ["Create after it", say.st_srp_rooms_create, false, [room]]])
         {
            tell(["S1;N;0;0;0"]);
            tell(["S1;L;0;0"]);
            if(!pressButton(say.st_srp_rooms_new))
               return;
            // One mode of the two, in one version.
            pressNamed("only:8");
            pressNamed("versions:open");
            pressNamed("version:20");
            asked.length = 0;
            pressButton(step[1]);
            // The room's state comes again and again while it waits.
            tell(step[2] ? ["S1;N;6;0;0"] : ["S1;N;0;0;0"]);
            for(var again:int = 0; again < 2; again++)
               tellRoom(1001, true, true, 0, "01010", 0, ["B"]);
            var said:Array = asked.filter(function(call:String, ... rest):Boolean
            {
               return call.indexOf("find_players") == 0 || call == start;
            });
            trace("ROOMS " + step[0] + " asks: " + said.join(", "));
            if(said.join() != step[3].join())
               failures.push(step[0] + " asks \"" + said.join() + "\", not \"" + step[3].join() + "\"");
         }
         // A vote and the owner's move of a member: asked once a press.
         tellRoom(1003, false, false, 3, null, 0, [], ["C;0;61;2;1;8","C;1;117;1;0;4"]);
         var cards:Array = [];
         voteCards(win, cards);
         askedOnce(asked, "a vote", cards[1], wire("VOTE") + 1, wire("VOTE") + 2);
         tellRoom(1001, true, true, 0, "01010", 0, []);
         askedOnce(asked, "a member's move", named(win, /^»0$/)[0], wire("MOVE"), wire("MOVE") + wire("MEMBERS_MAX") * wire("KICK_CHECKS"));
         tell(["S1;N;0;0;0"]);
         tell(["S1;L;0;0"]);
         asked.length = 0;
         if(!pressButton(say.st_srp_rooms_new))
            return;
         tellMissions("The courier");
         pressNamed("bots:-1");
         pressButton(say.st_srp_rooms_create);
         var missionAsks:Array = asked.filter(function(call:String, ... rest):Boolean { return call.indexOf("find_players") == 0; });
         trace("ROOMS a mission's room asks: " + missionAsks.join(", "));
         if(missionAsks.join() != "find_players S1M;L;en,find_players S1M;N;61")
            failures.push("a mission's room asks \"" + missionAsks.join() + "\"");
         tellMission(true,0,1,1);
         askedOnce(asked, "a difficulty", named(win, /^difficulty:2$/)[0], wire("LEVEL") + 2, wire("LEVEL") + 3);
         askedOnce(asked, "the invite list", named(win, /^inviteSeat$/)[0], wire("INVITEES"), wire("INVITEES") + 1);
         tell(["S1;H;1","H;11;0;Bob"]);
         asked.length = 0;
         pressNamed("invite:0");
         if(asked.filter(function(call:String, ... rest):Boolean { return call.indexOf("find_players") == 0; }).join() != "find_players S1M;I;11")
            failures.push("an invite asks \"" + asked.join() + "\"");
         pressButton(say.st_srp_rooms_back);
         tell(["S1;N;0;0;0"]);
         for each(var answer:Array in [[say.st_srp_rooms_accept, "ACCEPT", 5], [say.st_srp_rooms_decline, "DECLINE", 6]])
         {
            tell(["S1;N;0;0;0","V;" + answer[2] + ";60;61;Alice"]);
            asked.length = 0;
            pressButton(answer[0]);
            var answered:String = "request_players_range " + (wire(answer[1]) + answer[2]) + " 1";
            trace("ROOMS " + answer[0] + " asks: " + asked.join(", "));
            if(asked.indexOf(answered) < 0)
               failures.push(answer[0] + " does not ask " + answered);
         }
         checkStays();
      }

      // One whole press on `control` asks the server once for a start from `least` to `most`.
      private function askedOnce(asked:Array, what:String, control:DisplayObject, least:int, most:int) : void
      {
         asked.length = 0;
         if(control != null)
            for each(var event:String in [MouseEvent.MOUSE_DOWN, MouseEvent.MOUSE_UP, MouseEvent.CLICK])
               control.dispatchEvent(new MouseEvent(event));
         var said:Array = asked.filter(function(call:String, ... rest):Boolean
         {
            var start:int = int(call.split(" ")[1]);
            return start >= least && start < most;
         });
         trace("ROOMS " + what + " asks: " + said.join(", "));
         if(said.length != 1)
            failures.push(what + " asks " + said.length + " times: " + said.join(", "));
      }

      // New room, or the match settings' line, pressed in a room or in the queue of one takes nothing away before Create or Play
      // now: nothing is asked but how things stand, and the window stays through the next states. A
      // create refused in a room is over: a room made by hand later is not started for it.
      private function checkStays() : void
      {
         var say:Object = HarnessText.DATA.english;
         var fromList:Function = function():void
         {
            pressButton(say.st_srp_rooms_new);
         };
         stays("New room in a room", function():void { tellRoom(1001, true, true, 0, "01010", 0, []); }, function():void
         {
            pressNamed("allRooms");
            fromList();
         });
         stays("New room in a queue", function():void { tell(["S1;N;0;1003;2"]); }, function():void
         {
            tell(["S1;L;0;0"]);
            fromList();
         });
         var line:Function = function():void
         {
            Object(win).newRoomWithBots();
         };
         stays("Player vs Bots in a room", function():void { tellRoom(1001, true, true, 0, "01010", 0, []); }, line);
         stays("Player vs Bots in an open room", function():void { tellRoom(1003, false, false, 0, null, 0, []); }, line);
         stays("Player vs Bots in a queue", function():void { tell(["S1;N;0;1003;2"]); }, line);
         var asked:Array = loader.contentLoaderInfo.applicationDomain.getDefinition("HarnessExternal").calls;
         tellRoom(1001, true, true, 0, "01010", 0, []);
         pressNamed("allRooms");
         fromList();
         pressButton(say.st_srp_rooms_play_now);
         tellRoom(1001, true, true, 0, "01010", 0, [], null, 5, 5);
         asked.length = 0;
         tellRoom(1002, true, true, 0, "01010", 0, ["B"]);
         if(asked.join().indexOf("request_players_range " + wire("START")) >= 0)
            failures.push("a create refused in a room starts the next room's match");
         tell(["S1;N;0;0;0"]);
      }

      private function wire(name:String) : int
      {
         return loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.rooms.RoomsWire")[name];
      }

      private function stays(what:String, where:Function, open:Function) : void
      {
         var asked:Array = loader.contentLoaderInfo.applicationDomain.getDefinition("HarnessExternal").calls;
         tell(["S1;N;0;0;0"]);
         where();
         asked.length = 0;
         open();
         where();
         where();
         // New room also asks for the offered missions, which changes nothing.
         var looks:Array = ["sound_play ", "find_players S1M;L;"];
         for each(var name:String in ["STATE", "LIST", "POOL", "SETTINGS", "FRIEND_ROOMS"])
            looks.push("request_players_range " + wire(name) + " ");
         var said:Array = asked.filter(function(call:String, ... rest):Boolean
         {
            return !looks.some(function(look:String, ... more):Boolean { return call.indexOf(look) == 0; });
         });
         trace("ROOMS " + what + ": asks " + asked.join(", "));
         if(said.length != 0 || named(win, /^bots:8$/).length != 1)
            failures.push(what + ": asks " + said.join() + ", " + named(win, /^bots:8$/).length + " window");
         tell(["S1;N;0;0;0"]);
      }

      // A free-for-all's version, with bots only: a list of its own, any first; the one chosen stays
      // through the choices round it.
      private function checkVersions() : void
      {
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;1", "1;117;2;1;4;0;1"]);
         var shown:Function = function():String
         {
            var box:Array = named(win, /^versions:open$/);
            if(box.length != 1)
               return null;
            var texts:Array = [];
            walk(box[0], [], texts, 0);
            return texts[0].text;
         };
         if(shown() != null)
            failures.push("create, no bots: a free-for-all's version is asked");
         pressNamed("bots:8");
         var first:String = shown();
         pressNamed("versions:open");
         var all:Array = [];
         for each(var row:Sprite in named(win, /^version:/))
            all.push(row.name.substr(8));
         pressNamed("version:20");
         pressNamed("bots:6");
         var chosen:String = shown();
         trace("ROOMS create, free-for-all versions " + all.join() + ": " + first + ", then " + chosen);
         // One roulette of the three, 16 as the server keeps it.
         if(first != "Any" || all.sort(Array.NUMERIC).join() != "0,8,9,10,11,16,18,19,20"
            || chosen != loader.contentLoaderInfo.applicationDomain.getDefinition("survarium.rooms.RoomsText").modeName(20))
            failures.push("create: free-for-all versions " + all.join() + ", " + first + ", then " + chosen);
         if(named(win, /^version:/).length != 0)
            failures.push("create: the versions' list stays open");
         // No map of the pool has it: the server refuses the pool, and the window says why.
         tell(["S1;N;8;0;0"]);
         if(createText(HarnessText.DATA.english.st_srp_rooms_version_no_map) == null)
            failures.push("create: a version no chosen map has is refused without a word");
      }

      // The window opened as the player's last room (`S1;F`): its PIN pretyped, a press on the field
      // putting the caret after its digits; its bots and its free-for-all's version. A server
      // without these two fields: a room of players alone. No last room: with bots.
      private function checkLastRoom() : void
      {
         openedAs("last room, players alone", "S1;F;1;8;1;0;30;;0042", 0, "0042", null);
         var field:TextField = pinField();
         if(field != null)
         {
            field.setSelection(0,0);
            field.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN));
            field.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP));
            if(field.selectionBeginIndex != 4 || field.selectionEndIndex != 4)
               failures.push("create: a press on the PIN puts the caret at " + field.selectionBeginIndex + ", not after its digits");
         }
         openedAs("last room, players alone, no PIN kept", "S1;F;1;8;1;0;30;", 0, "", "st_srp_rooms_need_pin");
         openedAs("last room, with bots", "S1;F;1;8;1;0;30;;;6;20", 6, "", null);
         openedAs("last room, a size no longer offered", "S1;F;1;8;1;0;30;;;10;0", 8, "", null);
         openedAs("no last room", "S1;F;0;8;1;0;30;", 8, "", null);
         // Matches with bots off: no map of theirs, so no size to choose, whatever the last room was.
         tell(["S1;M;2;0;6.8;8;6.8;10", "0;61;1;1;8;0;0", "1;117;2;1;4;0;0"]);
         openedAs("last room, with bots, now off", "S1;F;1;8;1;0;30;;0042;6;0", 0, "0042", null);
         if(named(win, /^bots:/).length != 1)
            failures.push("create, bots off: " + named(win, /^bots:/).length + " choices of bots, not 1");
         // A map only an open room's card shows (checkShownOnly): no row, out of the maps' count.
         tell(["S1;M;3;0", "0;61;1;1;2;0;0;1", "1;117;2;1;4;0;0;1", "2;43;16;1;8;0;0;0"]);
         if(named(win, /^map:/).length != 2)
            failures.push("create: a map only shown has a row");
         // The same map offered (the server's since 2026-11-27: a private room plays its
         // free-for-all plain): its row.
         tell(["S1;M;3;0", "0;61;1;1;2;0;0;1", "1;117;2;1;4;0;0;1", "2;43;16;1;8;0;0;1"]);
         if(named(win, /^map:/).length != 3 || createText("Military Warehouses") == null)
            failures.push("create: Military Warehouses offered has no row");
      }

      private function openedAs(what:String, form:String, bots:int, pin:String, missing:String) : void
      {
         tell([form, "E;0;3"]);
         if(!pressButton("Back") || !pressButton(HarnessText.DATA.english.st_srp_rooms_new))
            return;
         createForm(what, bots, 0, "2 / 2", missing);
         var field:TextField = pinField();
         if(field == null || field.text != pin)
            failures.push(what + ": PIN \"" + (field != null ? field.text : "no field") + "\", not \"" + pin + "\"");
      }

      // The room window as drawn: the bots' size chosen (0: none), `greyed` lines (a mode, a map), the
      // maps' count, and what the room still needs (a text's key, null for nothing: Create lit, Play
      // now too with bots).
      private function createForm(what:String, bots:int, greyed:int, maps:String, missing:String) : void
      {
         var texts:Array = [];
         var buttons:Array = [];
         walk(win,[],texts,0,0,buttons);
         var chosen:Array = [];
         for each(var box:Sprite in named(win, /^bots:/))
         {
            var label:Array = [];
            walk(box, [], label, 0);
            if(label[0].field.textColor == 0xFFFFFF)
               chosen.push(box.name.substr(5));
         }
         var grey:int = 0;
         var counted:String = "";
         for each(var t:Object in texts)
         {
            if(t.parent.alpha < 1)
               grey++;
            if(String(t.text).indexOf("MAPS: ") == 0)
               counted = String(t.text).substr(6);
         }
         var lit:Array = [];
         for each(var b:* in buttons)
            if(["Create", "Play now"].indexOf(b.label) >= 0)
               lit.push(b.label + (b.enabled ? "" : " greyed"));
         var want:Array = [];
         for each(var button:String in bots != 0 ? ["Create", "Play now"] : ["Create"])
            want.push(button + (missing != null ? " greyed" : ""));
         trace("ROOMS " + what + ": bots " + chosen.join() + ", maps " + counted + ", " + grey + " greyed, " + lit.join(", "));
         if(chosen.join() != String(bots))
            failures.push(what + ": bots " + chosen.join() + ", not " + bots);
         if(grey != greyed || counted != maps)
            failures.push(what + ": " + grey + " greyed lines, not " + greyed + "; maps " + counted + ", not " + maps);
         if(lit.join() != want.join())
            failures.push(what + ": " + lit.join() + ", not " + want.join());
         if(missing != null && createText(HarnessText.DATA.english[missing]) == null)
            failures.push(what + ": does not say \"" + HarnessText.DATA.english[missing] + "\"");
      }

      // The window's drawn controls named so, in the order drawn.
      private static function named(at:DisplayObjectContainer, name:RegExp) : Array
      {
         var found:Array = [];
         for(var i:int = 0; i < at.numChildren; i++)
         {
            var child:DisplayObject = at.getChildAt(i);
            if(name.test(child.name))
               found.push(child);
            else if(child is DisplayObjectContainer)
               found = found.concat(named(DisplayObjectContainer(child), name));
         }
         return found;
      }

      // Presses the window's control of that name: a button of the game's, or a drawn one.
      private function pressNamed(name:String) : void
      {
         var found:Array = named(win, new RegExp("^" + name + "$"));
         if(found.length != 1)
         {
            failures.push("create: " + found.length + " controls " + name);
            return;
         }
         var ButtonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         found[0].dispatchEvent("label" in found[0] ? new ButtonEvent(ButtonEvent["CLICK"]) : new MouseEvent(MouseEvent.MOUSE_DOWN));
      }

      // Presses the window's button labelled `label`.
      private function pressButton(label:String) : Boolean
      {
         var b:* = buttonSaying(label);
         if(b == null)
         {
            failures.push("create: no " + label + " button");
            return false;
         }
         var ButtonEvent:Class = loader.contentLoaderInfo.applicationDomain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         b.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
         return true;
      }

      // The window's button labelled `label`, or null.
      private function buttonSaying(label:String) : *
      {
         var buttons:Array = [];
         walk(win,[],[],0,0,buttons);
         for each(var b:* in buttons)
            if(b.label == label)
               return b;
         return null;
      }

      // A CLIK button taken off the stage while it is pressed and dragged off (a list drawn anew
      // under the mouse): its release, which the stage hears, ends the press. Button.handleReleaseOutside
      // took its listener off its own `stage`, null by then: "#1009 ... Button/handleReleaseOutside()"
      // in the game's console at each such release (the owner's, 2026-12-16), the listener left on
      // the stage. (Ruffle logs a listener's error and goes on: the listener still there tells.)
      private function checkPressedButtonRemoved() : void
      {
         var made:* = new (loader.contentLoaderInfo.applicationDomain.getDefinition("SrvButtonSkinned") as Class)();
         made.label = "Pressed";
         addChild(made);
         made.validateNow();
         var before:Boolean = stage.hasEventListener(MouseEvent.MOUSE_UP);
         made.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN));
         made.dispatchEvent(new MouseEvent(MouseEvent.ROLL_OUT,false,false,0,0,null,false,false,false,true));
         var pressed:Boolean = stage.hasEventListener(MouseEvent.MOUSE_UP);
         removeChild(made);
         stage.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_UP));
         var after:Boolean = stage.hasEventListener(MouseEvent.MOUSE_UP);
         if(before || !pressed || after)
            failures.push("a pressed button taken off the stage: the stage hears a release " + before + " before the press, "
               + pressed + " while pressed, " + after + " after the release");
         trace("ROOMS a pressed button taken off the stage: its release ends the press: " + (!before && pressed && !after ? "yes" : "no"));
      }

      // The selected room requires a PIN. A leaked Enter would show the
      // missing-PIN message. Enter from the PIN itself must still show it.
      private function checkChatKeys() : void
      {
         Object(win).show(true);
         var pin:TextField = pinField();
         if(!pin)
         {
            failures.push("chat keys: missing PIN input");
            return;
         }
         var warning:String = HarnessText.DATA.english.st_srp_rooms_pin_4_digits;
         var input:* = new (loader.contentLoaderInfo.applicationDomain.getDefinition("TextInputSkinnedChat") as Class)();
         addChild(input);
         var chat:TextField = input.textField;
         stage.focus = chat;
         chat.text = "hello";
         chat.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_DOWN,true,false,0,Keyboard.ENTER));
         chat.text = "";
         stage.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_DOWN,true,false,0,Keyboard.ENTER));
         stage.focus = null;
         chat.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_DOWN,true,false,0,Keyboard.ENTER));
         input.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_DOWN,true,false,0,Keyboard.ENTER));
         removeChild(input);
         if(createText(warning) || pinField() != pin)
            failures.push("chat Enter reached the rooms list");
         stage.focus = pin;
         pin.dispatchEvent(new KeyboardEvent(KeyboardEvent.KEY_DOWN,true,false,0,Keyboard.ENTER));
         if(!createText(warning))
            failures.push("Enter in the PIN field did not try to join");
         stage.focus = null;
      }

      // The PIN field is the only input in the list or create window.
      private function pinField() : TextField
      {
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         for each(var t:Object in texts)
            if(t.field.type == "input")
               return t.field as TextField;
         return null;
      }

      // Two teams of `size` each, in a language's words ("8 vs 8").
      private static function teamSize(language:String, size:int) : String
      {
         return HarnessText.DATA[language].st_srp_pvb_team_size.replace("%1$s", size).replace("%2$s", size);
      }

      // The create window's text `text`, if it shows it.
      private function createText(text:String) : Object
      {
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         for each(var t:Object in texts)
            if(t.text == text)
               return t;
         return null;
      }

      // The create window's PIN field (its one input) given `pin`, as typed.
      private function typePin(pin:String) : void
      {
         var texts:Array = [];
         walk(win,[],texts,0,0,[]);
         for each(var t:Object in texts)
         {
            if(t.field.type == "input")
            {
               var old:TextField = t.field as TextField;
               old.text = pin;
               stage.focus = old;
               old.setSelection(pin.length,pin.length);
               old.addEventListener(Event.REMOVED_FROM_STAGE,function(e:Event):void
               {
                  if(stage.focus == old)
                     failures.push("PIN input removed while still owning focus");
               });
               try
               {
                  t.field.dispatchEvent(new Event(Event.CHANGE));
                  var active:TextField = stage.focus as TextField;
                  if(active == null || active.stage == null || active.text != pin || active.selectionEndIndex != pin.length)
                     failures.push("PIN redraw did not transfer text/selection to the attached input");
               }
               catch(err:Error)
               {
                  failures.push("PIN redraw: " + err);
               }
               return;
            }
         }
         failures.push("create: no PIN field");
      }

      // The window told a state of room `key`; its buttons and texts read back: what it says of
      // Alice's column ({alice: 0 left, 1 right, -1 not found}), or null when it could not.
      // `pin`: a private room (a PIN, or bots); `headPin` the head's `pin` field when not as `pin`
      // (-1), `extra` rows after its members (a `B`).
      private function check(what:String, key:int, pin:Boolean, owner:Boolean, phase:int, teams:String,
         start:Boolean, moves:int, hint:String, sizes:Boolean, joinWhy:int = 0, headPin:int = -1, extra:Array = null) : Object
      {
         var size:int = pin ? 10 : 6;
         var headField:int = headPin >= 0 ? headPin : pin ? 1 : 0;
         var head:String = ["S1","R",key,0,0,size,30,phase,0,owner ? 1 : 0,5,5,key,headField,0,pin ? 1 : 2,0].join(";");
         var names:Array = [head,"C;0;61;0;0","C;1;63;0;0","C;2;65;0;0","C;3;117;0;0"];
         for(var i:int = 0; i < WHO.length; i++)
         {
            // P;<i>;<gear>;<owner>;<me>;<in match>;<fit>;<away>;<name>
            var me:Boolean = owner ? i == 0 : i == 1;
            names.push(["P",i,0,i == 0 ? 1 : 0,me ? 1 : 0,phase == 2 && !(me && joinWhy != 0) ? 1 : 0,0,0,WHO[i]].join(";"));
         }
         if(teams != null)
         {
            names.push("A;" + teams);
         }
         if(extra != null)
            names = names.concat(extra);
         names.push("L;0");
         if(joinWhy != 0) names.push("J;-1;" + joinWhy);
         var rows:Array = [];
         for(var r:int = 0; r < names.length; r++)
         {
            rows.push({
               "place":STATE + r,
               "nickname":names[r]
            });
         }
         try
         {
            Win.take(rows);
         }
         catch(err:Error)
         {
            failures.push(what + ": " + err.message);
            return null;
         }
         var labels:Array = [];
         var texts:Array = [];
         walk(win,labels,texts,0);
         var info:String = "";
         var aliceX:Number = NaN;
         var team2X:Number = NaN;
         var texts1:Array = [];
         for each(var t:Object in texts)
         {
            texts1.push(t.text);
            if(t.text.indexOf("Level ") == 0)
            {
               info = t.text;
               if(info.indexOf("Pool ") >= 0 || info.indexOf("code ") >= 0)
                  failures.push(what + ": room header shows pool or code");
            }
            if(t.text.indexOf("Teams are drawn when the match starts.") >= 0)
               failures.push(what + ": automatic team assignment hint is visible");
            if(t.text.indexOf("Alice") == 0)
            {
               aliceX = t.x;
            }
            if(t.text.indexOf("TEAM 2") == 0)
            {
               team2X = t.x;
            }
         }
         var count:Function = function(label:String):int
         {
            // A game button's label, or a row's small button's text.
            return labels.concat(texts1).filter(function(each:String, ... rest):Boolean
            {
               return each == label;
            }).length;
         };
         var moved:int = count("»") + count("«");
         trace("ROOMS " + what + ": buttons [" + labels.join(", ") + "], moves " + (count("»") + count("«")) + ", info \"" + info + "\", Alice at " + int(aliceX)
            + ", team 2 at " + int(team2X));
         if((labels.indexOf("Start") >= 0) != start)
         {
            failures.push(what + ": Start " + (start ? "missing" : "shown"));
         }
         if(moved != moves)
         {
            failures.push(what + ": " + moved + " move buttons, not " + moves);
         }
         if(teams != null && moves > 0 && (count("»") != countOf(teams,"0") || count("«") != countOf(teams,"1")))
         {
            failures.push(what + ": » and « not as the teams " + teams);
         }
         if(hint != null && texts1.indexOf(hint) < 0)
         {
            failures.push(what + ": no \"" + hint + "\"");
         }
         if(info == "")
         {
            failures.push(what + ": no info line");
         }
         if((info.indexOf(teamSize("english", size)) >= 0) != sizes)
         {
            failures.push(what + ": its size " + (sizes ? "missing" : "shown"));
         }
         // Its marks: BOT with a `B` row, PIN with the head's `pin`.
         var bots:Boolean = extra != null && extra.indexOf("B") >= 0;
         if((info.indexOf("BOT") >= 0) != bots || (info.indexOf("PIN") >= 0) != (headField != 0))
            failures.push(what + ": info line marks \"" + info + "\"");
         // A private room has no max level either (the owner's of 2026-10-26).
         if((info.indexOf("Max level") >= 0) != !pin)
         {
            failures.push(what + ": max level " + (pin ? "shown" : "missing"));
         }
         if(teams != null && isNaN(team2X))
         {
            failures.push(what + ": no team columns");
         }
         return {"alice":isNaN(aliceX) || isNaN(team2X) ? -1 : (aliceX + 1 >= team2X - 34 ? 1 : 0)};
      }

      private static function countOf(text:String, digit:String) : int
      {
         return text.split(digit).length - 1;
      }

      // The labels of the buttons (CLIK: a `label`; the buttons themselves into `buttons`) and
      // the texts (with their x and y in the window, their field and its parent) under `at`,
      // shown ones only; `x` and `y` those of its parent in the window (unscaled: the window is
      // scaled to a stage the game sizes).
      private function walk(at:DisplayObject, labels:Array, texts:Array, x:Number, y:Number = 0, buttons:Array = null) : void
      {
         if(!at.visible)
         {
            return;
         }
         if(at is TextField)
         {
            texts.push({
               "text":TextField(at).text,
               "x":x + at.x,
               "y":y + at.y,
               "field":at,
               "parent":at.parent
            });
            return;
         }
         try
         {
            var label:* = Object(at)["label"];
            if(label is String && label != "")
            {
               labels.push(label);
               if(buttons != null)
               {
                  buttons.push(at);
               }
               return;
            }
         }
         catch(err:Error)
         {
         }
         var box:DisplayObjectContainer = at as DisplayObjectContainer;
         if(box == null)
         {
            return;
         }
         for(var i:int = 0; i < box.numChildren; i++)
         {
            walk(box.getChildAt(i),labels,texts,x + at.x,y + at.y,buttons);
         }
      }

      private function finish(result:String) : void
      {
         trace("ROOMS RESULT " + result);
      }
   }
}
