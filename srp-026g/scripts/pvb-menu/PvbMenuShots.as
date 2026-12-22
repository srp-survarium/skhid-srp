package
{
   import flash.display.Sprite;
   import flash.display.StageAlign;
   import flash.display.StageScaleMode;
   import flash.events.Event;
   import flash.events.TextEvent;

   // The Player vs Bots menu as the lobby movie draws it, for a screenshot (shots.sh): the match settings
   // open with a status of every mode (PvbMenuHarness), in `language`, `mode` chosen, then `size` if one is
   // given, and the menu `open` (0 size, 1 mode, 2 map; none: all closed) open. Traces "SHOT ready" once
   // drawn, "SHOT fail: ..." on an error.
   public class PvbMenuShots extends Sprite
   {
      private var menu:PvbMenu;

      public function PvbMenuShots()
      {
         stage.align = StageAlign.TOP_LEFT;
         stage.scaleMode = StageScaleMode.NO_SCALE;
         menu = new PvbMenu("lobby_menu.swf","SHOT");
         menu.addEventListener(TextEvent.TEXT_INPUT,function(e:TextEvent):void
         {
            trace("SHOT fail: " + e.text);
         });
         menu.addEventListener(Event.COMPLETE,this.ready);
         addChild(menu);
      }

      private function ready(e:Event) : void
      {
         var p:Object = loaderInfo.parameters;
         var ButtonEvent:Class = menu.domain.getDefinition("scaleform.clik.events.ButtonEvent") as Class;
         try
         {
            // The game's own names of the two modes these settings always had, which this stage has not.
            var texts:Object = HarnessText.DATA[p.language];
            texts["match_settings_checkbox_battery_charge"] = texts["st_srp_mode_protective_device"];
            texts["match_settings_checkbox_team_match"] = texts["st_srp_mode_team_deathmatch"];
            menu.text(p.language);
            menu.tell(PvbMenuHarness.HEADER,PvbMenuHarness.TEAMS.concat(PvbMenuHarness.ALONE));
            menu.settings.pvbHookLocal();
            menu.settings.visible = true;
            menu.section["checkBoxTrainingBattle"].dispatchEvent(new ButtonEvent("buttonClick",true,true));
            if(!menu.chooseMode(int(p.mode)))
               throw new Error("no mode " + p.mode);
            if(p.size != null)
               menu.chooseId(menu.menus[0],int(p.size));
         }
         catch(err:Error)
         {
            trace("SHOT fail: " + err);
            return;
         }
         var frames:int = 0;
         addEventListener(Event.ENTER_FRAME,function wait(f:Event):void
         {
            // The menus lay out what was chosen, once more when Ruffle has its fonts (a busy machine gives them late).
            if(++frames == 10)
            {
               for each(var each:* in menu.menus)
                  each.invalidate();
            }
            if(frames == 15 && p.open != null)
               menu.menus[int(p.open)].open();
            // Every layout sets the fields again: after the last one.
            if(frames == 35)
               fieldsAsInTheGame();
            if(frames == 40)
            {
               removeEventListener(Event.ENTER_FRAME,wait);
               trace("SHOT ready " + menu.state());
            }
         });
      }

      // CLIK gives a text field in a scaled control a width without the field's own scale (Constraints.update
      // leaves TextField out of it, for Scaleform); this player takes a width with the scale, so the narrow
      // size menu's field is two thirds as wide here and cuts its text. The size and map menus' fields as
      // CLIK means them.
      private function fieldsAsInTheGame() : void
      {
         for each(var at:int in [0,2])
         {
            var field:* = menu.menus[at].textField;
            field.width = field.width * field.scaleX;
         }
      }
   }
}
