package
{
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.MouseEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // A private room's window as the lobby draws it, for a screenshot (shots.sh): the lobby
   // movie's own RoomsWindow over its bottom bar, on a stage of the game's size (the movie's
   // MainScene.stage is this harness), told one room state through RoomsWindow.take.
   // Parameters: movie, members (1 to 20), owner (1: the asker owns the room), teams (a digit a
   // member, its team), phase (0 waiting, 2 in match, 3 the vote), squads, pool (the match pool's
   // `S1;M` rows, "|" between them: what the cards and the create window name), view ("create": the
   // create window over the list instead of a room; "open": an open room of 8 v 8, max level 15;
   // "level": a permanent level room's, its BOT and PvP rows, the first four cards the bots'),
   // cards (the room's `C` rows, "|" between them;
   // none: four on maps 61, 63, 117 and 65). view "mission": a mission's room of 3 seats on map 61 at
   // Normal; "mission-new": New room with Mission chosen; "mission-list": the list with a mission's
   // room; "mission-invite": the mission room's invite list; "mission-invited": an invitation to us;
   // for all of these `cards` is the missions' `S1;Q` rows. Traces "SHOT ready" once drawn.
   public class RoomsShots extends Sprite
   {
      private static const STATE:int = 2060000001;

      private static const NAMES:Array = ["PocketTest1","Bob","Сергій_Коваленко","Dave","xX_Very_Long_Nickname_Here_Xx",
         "Erin","Frank","Grace","Heidi","Ivan","Judy","Kim","Leo","Mallory","Niaj","Olivia","Peggy","Rupert",
         "Sybil","Trent"];

      private var loader:Loader = new Loader();

      public function RoomsShots()
      {
         // The stage as the game's: its whole size, from the top left.
         stage.align = StageAlign.TOP_LEFT;
         stage.scaleMode = StageScaleMode.NO_SCALE;
         var movie:String = loaderInfo.parameters.movie || "lobby_menu.swf";
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
         });
         loader.load(new URLRequest(movie),new LoaderContext(false,new ApplicationDomain()));
      }

      private function loaded(e:Event) : void
      {
         var p:Object = loaderInfo.parameters;
         var count:int = int(p.members || 1);
         var owner:Boolean = p.owner != "0";
         var phase:int = int(p.phase || 0);
         var teams:String = p.teams || "";
         try
         {
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            // The texts as the exe gives them (set_localization_data), English unless `language`.
            var said:Object = HarnessText.DATA[p.language || "english"];
            domain.getDefinition("survarium.data.LocalizationData").setData(said);
            var Scene:* = domain.getDefinition("MainScene");
            Scene.stage = this;
            var Win:* = domain.getDefinition("survarium.rooms.RoomsWindow");
            var panel:* = new (domain.getDefinition("SrvBottomPanel") as Class)();
            panel.y = stage.stageHeight - panel.height + 13;
            addChild(panel);
            var win:* = new Win(panel);
            Win.me = win;
            addChild(win);
            // The match pool the cards and the create window name (`S1;M` rows, "|" between them).
            if(p.pool)
               take(Win, String(p.pool).split("|"), STATE - 1);
            var mission:Boolean = String(p.view).indexOf("mission") == 0;
            if(mission)
               take(Win, String(p.cards).split("|"), STATE - 1);
            if(p.view == "mission-invited")
            {
               win.show(true);
               take(Win, ["S1;N;0;0;0"], STATE - 1);
               take(Win, ["S1;L;0;0"], STATE - 1);
               take(Win, ["S1;N;0;0;0","V;5;60;61;Alice"], STATE - 1);
               win.layout();
               ready(win);
               return;
            }
            if(p.view == "mission-list")
            {
               win.show(true);
               take(Win, ["S1;N;0;0;0"], STATE - 1);
               take(Win, ["S1;L;2;0","1001;15;0;3;2;0;0;61;4;Alice;0;1","1002;15;15;10;3;3;12;61;0;Bob;0;17"], STATE - 1);
               win.layout();
               ready(win);
               return;
            }
            // The create window, out of the room: the list, then its New room pressed.
            if(p.view == "create" || p.view == "mission-new")
            {
               win.show(true);
               take(Win, ["S1;N;0;0;0"], STATE - 1);
               take(Win, ["S1;L;1;0","1001;15;0;10;20;2;754;61;0;Bob;0;0"], STATE - 1);
               var ButtonEvent:Class = domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
               var buttons:Array = [];
               labelled(win, buttons);
               for each(var b:* in buttons)
                  if(b.label == said.st_srp_rooms_new)
                     b.dispatchEvent(new ButtonEvent(ButtonEvent["CLICK"]));
               if(mission)
               {
                  take(Win, String(p.cards).split("|"), STATE - 1);
                  press(win, "bots:-1");
               }
               win.layout();
               ready(win);
               return;
            }
            // view "open": an open room as the lobby's own ("FFA-only": 8 v 8, max level 15, no PIN,
            // no teams); else a private one.
            var level:Boolean = p.view == "level";
            var open:Boolean = p.view == "open" || level;
            var head:String = (level ? ["S1","R",4242,15,15,8,30,phase,12,0,24,count,99,0,0,1,0,10 - count,4]
               : open ? ["S1","R",4242,15,15,8,30,phase,12,0,24,count,99,0,0,2,0]
               : ["S1","R",4242,7,0,10,30,phase,0,owner ? 1 : 0,24,count,99,1,0,1,0]).join(";");
            if(mission)
               head = ["S1","R",4242,15,0,3,30,phase,0,owner ? 1 : 0,1,count,99,0,0,1,0].join(";");
            var names:Array = [head].concat(mission ? ["C;0;61;0;0","M;1"] : p.cards ? String(p.cards).split("|")
               : ["C;0;61;1;0","C;1;63;0;0","C;2;117;0;0","C;3;65;0;0"]);
            for(var i:int = 0; i < count; i++)
            {
               // P;<i>;<gear>;<owner>;<me>;<in match>;<fit>;<away>;<name>
               var me:Boolean = owner ? i == 0 : i == 1;
               names.push(["P",i,4 + i % 9,i == 0 ? 1 : 0,me ? 1 : 0,phase == 2 ? 1 : 0,i == 3 ? 1 : 0,i == 6 ? 1 : 0,NAMES[i]].join(";"));
               if(teams.length <= i)
               {
                  teams += String(i % 2);
               }
            }
            if(!open && !mission)
               names.push("A;" + teams);
            // Squads' marks (`S;<marks>`), a character a member.
            if(p.squads)
               names.push("S;" + p.squads);
            names.push("L;0");
            var rows:Array = [];
            for(var r:int = 0; r < names.length; r++)
            {
               rows.push({
                  "place":STATE + r,
                  "nickname":names[r]
               });
            }
            Win.take(rows);
            if(p.view == "mission-invite")
            {
               press(win, "inviteSeat");
               take(Win, ["S1;H;2","H;11;0;Bob","H;12;1;Carol"], STATE - 1);
            }
            win.layout();
         }
         catch(err:Error)
         {
            trace("SHOT fail: " + err);
            return;
         }
         ready(win);
      }

      // The server's rows `names`, as RoomsWindow.take is given them, from place `first` on.
      private static function take(Win:*, names:Array, first:int) : void
      {
         var rows:Array = [];
         for(var r:int = 0; r < names.length; r++)
            rows.push({"place":first + r, "nickname":names[r]});
         Win.take(rows);
      }

      // Every visible display object of `at` with a label (the window's buttons).
      private static function labelled(at:*, out:Array) : void
      {
         if(!at.visible)
            return;
         try
         {
            if(at["label"] is String && at["label"] != "")
               out.push(at);
         }
         catch(err:Error)
         {
         }
         if(at is DisplayObjectContainer)
            for(var i:int = 0; i < at.numChildren; i++)
               labelled(at.getChildAt(i), out);
      }

      // A press on the control named `name`, as the window hears it.
      private static function press(at:*, name:String) : void
      {
         if(at is DisplayObjectContainer)
            for(var i:int = at.numChildren - 1; i >= 0; i--)
            {
               var child:* = at.getChildAt(i);
               if(child.name == name)
                  child.dispatchEvent(new MouseEvent(MouseEvent.MOUSE_DOWN, true));
               else
                  press(child, name);
            }
      }

      // "SHOT ready" once `win` was drawn for 20 frames.
      private function ready(win:*) : void
      {
         var frames:int = 0;
         addEventListener(Event.ENTER_FRAME,function wait(f:Event):void
         {
            if(++frames == 20)
            {
               removeEventListener(Event.ENTER_FRAME,wait);
               trace("SHOT ready " + stage.stageWidth + "x" + stage.stageHeight + " window scale " + win.scaleX);
            }
         });
      }
   }
}
