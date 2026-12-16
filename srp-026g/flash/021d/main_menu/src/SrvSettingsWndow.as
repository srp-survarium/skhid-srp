package
{
   import flash.display.MovieClip;
   import scaleform.clik.events.IndexEvent;
   import survarium.menu.Settings;

   public dynamic class SrvSettingsWndow extends Settings
   {
      public function SrvSettingsWndow()
      {
         super();
         tabs.autoSize = "none";
         tabs.buttonWidth = 170;
         tabs.direction = "horizontal";
         tabs.focusable = true;
         tabs.itemRendererName = "InventoryTabButton";
         tabs.spacing = -22;
         tabs.addEventListener(IndexEvent.INDEX_CHANGE,refreshEdges);
         // The title and lower rule are part of the old plate. Key bindings
         // still use the footer for measuring the space available to the list.
         textFieldLabel.visible = false;
         bottomContainer.alpha = 0;
         bottomContainer.mouseEnabled = bottomContainer.mouseChildren = false;
      }

      override protected function configUI() : void
      {
         super.configUI();
         _keysWindow.frameArt = new ActionPlateArt();
      }

      override protected function layoutVoice() : void
      {
         super.layoutVoice();
         var content:MovieClip = settings_content;
         if(content.currentFrame != 4) return;
         var row:int = 0;
         for each(var field:String in ["_total_volume","_game_volume","_sound_volume","_sound_сhat"])
         {
            if(!content[field]) continue;
            content[field].x = content.s_sound_volume.x;
            content[field].y = 63 + 58 * row++;
         }
      }

      override protected function layoutGameplay() : void
      {
         super.layoutGameplay();
         if(settings_content.currentFrame != 1 || !_fov.slider.visible) return;
         var field:SrvOptionSlider = _fov.slider;
         field.inlineValue();
         _weaponView.button.x = field.x - 4;
         _weaponView.button.width = 266;
         _weaponView.button.y = Math.ceil(field.getBounds(settings_content).bottom) + 10;
      }

      override protected function layoutControls() : void
      {
         super.layoutControls();
         var content:MovieClip = settings_content;
         if(content.currentFrame != 2 || !content._slider_mouse_sens) return;
         // The button's original face starts two pixels inside its 150 px
         // symbol. Align its visible edge with the volume and mouse wells.
         var left:Number = content._slider_mouse_sens.x - 4;
         _keysWindow.layout(content.button_default_controls,left,left + 266,_keysWindow.button.y);
      }

      private function refreshEdges(e:IndexEvent) : void
      {
         // Moving the selection changes the bevel of its left neighbour.
         tabs.invalidateData();
      }
   }
}
