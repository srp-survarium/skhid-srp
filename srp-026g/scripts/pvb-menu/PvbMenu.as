package
{
   import flash.display.DisplayObjectContainer;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.events.Event;
   import flash.events.TextEvent;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // The lobby movie's own match settings outside the game (the top bar's, their Player vs Bots menus made
   // as the game makes them), told what the server tells them, for the harnesses of those menus
   // (RoomSizesHarness, PvbMenuHarness, PvbMenuShots).
   // Dispatches Event.COMPLETE once the menus are laid out, or TextEvent.TEXT_INPUT with what failed.
   public class PvbMenu extends Sprite
   {
      public static const STATUS:int = 2050000000;

      public var loader:Loader = new Loader();

      public var domain:ApplicationDomain;

      // the top bar, its match settings and their Player vs Bots section
      public var status:*;

      public var settings:*;

      public var section:DisplayObjectContainer;

      // the size, mode and map menus
      public var menus:Array = [];

      private var frames:int = 0;

      private var tag:String;

      // `tag`: the first word of the lines it traces.
      public function PvbMenu(movie:String, tag:String)
      {
         this.tag = tag;
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         loader.contentLoaderInfo.addEventListener("ioError",function(e:Event):void
         {
            failed(String(e));
         });
         // the lobby's own root fails outside the game (no exe): its parts are made here
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
            if(frames > 0)
               trace(tag + " error " + e.error);
         });
         loader.load(new URLRequest(movie),new LoaderContext(false,new ApplicationDomain()));
      }

      private function failed(why:String) : void
      {
         dispatchEvent(new TextEvent(TextEvent.TEXT_INPUT,false,false,why));
      }

      private function loaded(e:Event) : void
      {
         var step:String = "the classes";
         try
         {
            domain = loader.contentLoaderInfo.applicationDomain;
            addChild(loader);
            step = "the top bar";
            status = new (domain.getDefinition("SrvTopMenuContainer") as Class)();
            loader.content["statusPanel"] = status;
            DisplayObjectContainer(loader.content).addChild(status);
            settings = status.matchSettings;
            // The match settings wire their bot-match menus on a render this stage does not give,
            // and take their texts after it (with texts first, their constructor stops at them).
            settings.dispatchEvent(new Event(Event.RENDER));
            // The levels' names' keys, which the movie has from the game data it ships with.
            step = "the levels";
            for(var level:int = 1; level <= 8; level++)
               domain.getDefinition("survarium.rooms.Maps").maps.push({"level":level,"weather":1,"name":"st_level_0" + level + "_name","loading":0});
            step = "the texts";
            text("english");
            section = settings.getChildByName("pvbGame") as DisplayObjectContainer;
            var Dropdown:Class = domain.getDefinition("scaleform.clik.controls.DropdownMenu") as Class;
            for(var i:int = 0; section != null && i < section.numChildren; i++)
            {
               if(section.getChildAt(i) is Dropdown)
                  menus.push(section.getChildAt(i));
            }
         }
         catch(err:Error)
         {
            failed(step + ": " + err);
            return;
         }
         if(menus.length < 3)
         {
            failed("the match settings have no bot-match menus (" + section + ", " + menus.length + ")");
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
         dispatchEvent(new Event(Event.COMPLETE));
      }

      public function text(language:String) : void
      {
         domain.getDefinition("survarium.data.LocalizationData").setData(HarnessText.DATA[language]);
      }

      // The status as the server answers it: the header, a row a map.
      public function tell(header:String, maps:Array) : void
      {
         answer(STATUS,header,maps,null);
      }

      // An answer at `start`: a header, then a row a map at its place in the menu (`places`; null: 1, 2, ...).
      public function answer(start:int, header:String, maps:Array, places:Array) : void
      {
         var rows:Array = [{"nickname":header,"place":start,"ranking":0,"ranking_diff":0}];
         for(var i:int = 0; i < maps.length; i++)
            rows.push({"nickname":maps[i],"place":STATUS + (places == null ? 1 + i : places[i]),"ranking":0,"ranking_diff":0});
         domain.getDefinition("survarium.gsearch.MatchMakingSettings").pvbTake(rows);
      }

      // A menu's rows (their labels) and the one chosen: "a, b, [c]".
      public function shown(menu:*) : String
      {
         var out:Array = [];
         var rows:* = menu.dataProvider;
         for(var i:int = 0; rows != null && i < rows.length; i++)
            out.push(i == menu.selectedIndex ? "[" + rows[i].label + "]" : String(rows[i].label));
         return out.join(", ");
      }

      public function hint() : String
      {
         return section["checkBoxTrainingBattle"].data.name;
      }

      // The menus as the player sees them, and the radio's hint.
      public function state() : String
      {
         return "sizes " + shown(menus[0]) + " | modes " + shown(menus[1]) + " | maps " + shown(menus[2])
            + " | hint " + hint();
      }

      // A row chosen in a menu, as the player chooses it (the menu's index change).
      public function choose(menu:*, at:int) : void
      {
         var ListEvent:Class = domain.getDefinition("scaleform.clik.events.ListEvent") as Class;
         menu.selectedIndex = at;
         menu.dispatchEvent(new ListEvent("listIndexChange",true,false,at));
      }

      // The row with the id (a mode's number, a map's id), false when the menu has none.
      public function chooseId(menu:*, id:int) : Boolean
      {
         var rows:* = menu.dataProvider;
         for(var i:int = 0; i < rows.length; i++)
         {
            if(int(rows[i].id) == id)
            {
               choose(menu,i);
               return true;
            }
         }
         return false;
      }

      public function chooseMode(mode:int) : Boolean
      {
         return chooseId(menus[1],mode);
      }
   }
}
