package
{
   import flash.display.DisplayObject;
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // The lobby's top bar as the lobby movie draws it, for a screenshot (shots.sh): the movie's own
   // root and top bar (StatusPanel) on a stage of the game's size (MainScene.stage is the movie's
   // root here), in a language's texts, told it is offline (the root's srp_offline, as the exe
   // tells it, exe patch 389, before the bar's first layout) when `offline` is 1; with `search` 1
   // the match search shown under Play as a bot match's is; with `notices` 1 the server's notices
   // (the replay link, maintenance, admin) shown under the player panel too. Traces "SHOT ready"
   // once drawn, "SHOT fail: ..." on an error.
   public class OfflineShots extends Sprite
   {
      private var loader:Loader = new Loader();

      public function OfflineShots()
      {
         stage.align = StageAlign.TOP_LEFT;
         stage.scaleMode = StageScaleMode.NO_SCALE;
         loader.contentLoaderInfo.addEventListener(Event.INIT,this.loaded);
         // the lobby's own root fails outside the game (no exe): its parts are made here
         loader.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR,function(e:UncaughtErrorEvent):void
         {
            e.preventDefault();
         });
         loader.load(new URLRequest("lobby_menu.swf"),new LoaderContext(false,new ApplicationDomain()));
      }

      private function loaded(e:Event) : void
      {
         var p:Object = loaderInfo.parameters;
         var step:String = "the texts";
         var status:*;
         try
         {
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            domain.getDefinition("survarium.data.LocalizationData").setData(HarnessText.DATA[p.language || "english"]);
            var lobby:* = loader.content;
            domain.getDefinition("MainScene").stage = lobby;
            addChild(loader);
            step = "the top bar";
            status = new (domain.getDefinition("SrvTopMenuContainer") as Class)();
            lobby.statusPanel = status;
            lobby.addChild(status);
            if(p.offline == "1")
            {
               step = "srp_offline";
               lobby.srp_offline();
            }
         }
         catch(err:Error)
         {
            trace("SHOT fail: " + step + ": " + err);
            return;
         }
         var frames:int = 0;
         addEventListener(Event.ENTER_FRAME,function wait(f:Event):void
         {
            // the match search once the bar laid itself out (its first frames)
            if(frames == 5 && p.search == "1")
            {
               status.show_match_making(true);
            }
            // the server's notices under it: the replay link, a maintenance and an admin notice
            if(frames == 5 && p.notices == "1")
            {
               status.showVideoTutorialLink(true);
               status.set_info_label("Maintenance in 10 minutes","10:00");
               status.set_admin_label("Admin","A message from the server's admin.");
            }
            if(++frames == 30)
            {
               removeEventListener(Event.ENTER_FRAME,wait);
               trace("SHOT ready " + stage.stageWidth + "x" + stage.stageHeight);
            }
         });
      }
   }
}
