package
{
   import flash.display.Loader;
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.UncaughtErrorEvent;
   import flash.net.URLRequest;
   import flash.system.ApplicationDomain;
   import flash.system.LoaderContext;

   // The lobby's main screen as the lobby movie draws it, for a screenshot (shots.sh): the movie's own
   // top bar (StatusPanel), its tabs (TopMenu) and the bottom bar (BottomPanel) on a stage of the
   // game's size (MainScene.stage is the movie's root here), in a language's texts, filled as the exe
   // fills them (a player of level 37, his faction, his silver, the players and matches online, the
   // chat's tabs, a friend online). `offline` 1: told it is offline (srp_offline); `notices` 1: the
   // server's notices under the player panel; `tab` a tab chosen (its index). Traces "SHOT ready"
   // once drawn, "SHOT fail: ..." on an error.
   public class MainScreenShots extends Sprite
   {
      private var loader:Loader = new Loader();

      private static const PLAY:Object = {english:"PLAY",russian:"В БОЙ",polish:"GRAJ",hungarian:"JÁTÉK"};

      private static const LEVEL:Object = {english:"LEVEL",russian:"УРОВЕНЬ",polish:"POZIOM",hungarian:"SZINT"};

      public function MainScreenShots()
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
         var status:*, top:*, bottom:*;
         try
         {
            var domain:ApplicationDomain = loader.contentLoaderInfo.applicationDomain;
            var language:String = p.language || "english";
            var texts:Object = {};
            for(var key:String in HarnessText.DATA[language])
            {
               texts[key] = HarnessText.DATA[language][key];
            }
            for(key in HarnessText.STOCK[language])
            {
               texts[key] = HarnessText.STOCK[language][key];
            }
            // the game's own words for Play and the level (its dictionaries', not in srp's)
            texts["Play"] = PLAY[language];
            texts["LEVEL"] = LEVEL[language];
            var lobby:* = loader.content;
            domain.getDefinition("MainScene").stage = lobby;
            domain.getDefinition("MainScene").scaleFactor = 1;
            addChild(loader);
            step = "the top icons";
            var Icons:Class = domain.getDefinition("survarium.data.IconContainer") as Class;
            var sheet:* = new (domain.getDefinition("LobbyMenu_TopPanelIcons") as Class)();
            new Icons("topIcons",91,91,sheet.bitmapData,false,0,2,2);
            step = "the tabs";
            top = new (domain.getDefinition("SrvTopMenu") as Class)();
            lobby.topMenu = top;
            // as LobbyMenu makes them (0.21's 100 wide tabs; today's movie 125)
            top.tabPage.buttonWidth = p.tabWidth ? int(p.tabWidth) : 100;
            top.tabPage.width = p.tabWidth ? 990 : 840;
            top.tabPage.validateNow();
            step = "the top bar";
            status = new (domain.getDefinition("SrvTopMenuContainer") as Class)();
            lobby.statusPanel = status;
            lobby.addChild(status);
            status.setTopMenu(top);
            step = "the bottom bar";
            bottom = new (domain.getDefinition("SrvBottomPanel") as Class)();
            lobby.bottom_panel = bottom;
            lobby.addChild(bottom);
            if(p.offline == "1")
            {
               step = "srp_offline";
               lobby.srp_offline();
            }

         }
         catch(err:Error)
         {
            trace("SHOT fail: " + step + ": " + err + " " + err.getStackTrace());
            return;
         }
         var frames:int = 0;
         addEventListener(Event.ENTER_FRAME,function wait(f:Event):void
         {
            try
            {
               // the texts a few frames after the bars, as the exe gives them after the lobby is drawn
               if(frames == 3)
               {
                  step = "the texts";
                  try
                  {
                     domain.getDefinition("survarium.data.LocalizationData").setData(texts);
                  }
                  catch(textsError:Error)
                  {
                     // Ruffle counts a callback's arguments (the game does not): today's movie's
                     // top bar asks for two, so the texts after it stay unset here
                     trace("NOTE texts: " + textsError);
                  }
               }
               if(frames == 5)
               {
                  step = "the player";
                  domain.getDefinition("survarium.controls.PlayerInfo").nickname = "Stalker_37";
                  status.setPlayerName("Stalker_37");
                  status.player_level = 37;
                  status.player_progress = 64;
                  status.progress_hint = "12 400 / 19 000";
                  status.active_faction = 2;
                  status.active_faction_name = "Scavengers";
                  status.setFactionProgress({faction_rank:"Rank 4",faction_label:"Veteran",faction_progress:40});
                  status.setMoneyData(1254300);
                  status.players = 412;
                  status.games = 37;
                  status.set_day_progress(1);
                  status.query = 0;
                  bottom.btnFriends.label = "3";
                  step = "the chat";
                  bottom.addTab({id:0,name:"General",channels:[0],closable:false,channel_to_send:0,save_history:true,tabs_group_id:0});
                  bottom.addTab({id:1,name:"Squad",channels:[1],closable:false,channel_to_send:1,save_history:true,tabs_group_id:0});
                  bottom.addTab({id:2,name:"Trade",channels:[2],closable:false,channel_to_send:2,save_history:true,tabs_group_id:0});
                  if(p.notices == "1")
                  {
                     status.showVideoTutorialLink(true);
                     status.set_info_label("Maintenance in 10 minutes","10:00");
                     status.set_admin_label("Admin","A message from the server's admin.");
                  }
                  // the bars laid out for the stage, as the game's resize does
                  stage.dispatchEvent(new Event(Event.RESIZE));
                  if(p.tab != null && p.tab != "")
                  {
                     top.tabPage.selectedIndex = int(p.tab);
                  }
               }
            }
            catch(err:Error)
            {
               trace("SHOT fail: " + step + ": " + err + " " + err.getStackTrace());
               removeEventListener(Event.ENTER_FRAME,wait);
               return;
            }
            if(++frames == 40)
            {
               removeEventListener(Event.ENTER_FRAME,wait);
               trace("SHOT ready " + stage.stageWidth + "x" + stage.stageHeight);
            }
         });
      }
   }
}
