package survarium.controls
{
   import flash.display.MovieClip;
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ListItemRenderer;
   
   public class ReputationRenderer extends ListItemRenderer
   {
      
      public var factionName:TextField;
      
      public var factionStatus:TextField;
      
      public var faction_progress:MovieClip;
      
      public var faction_icon:MovieClip;
      
      public var hintButton:Button;
      
      public var hintButton2:Button;
      
      public var textFieldPercent:TextField;
      
      public var textFieldBonus:TextField;
      
      public function ReputationRenderer()
      {
         super();
         this.faction_icon.gotoAndStop(1);
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         if(_data)
         {
            enabled = _data.faction_enabled;
         }
         invalidateData();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         mouseChildren = true;
         this.faction_progress.mouseEnabled = this.factionName.mouseEnabled = this.factionStatus.mouseEnabled = false;
         this.hintButton.alpha = 0;
         this.hintButton.tooltipRendererName = "SrvProfileTipRenderer";
         this.hintButton2.alpha = 0;
         this.hintButton2.tooltipRendererName = "SrvProfileTipRendererStyled";
      }
      
      override protected function updateText() : void
      {
         mouseChildren = true;
         this.hintButton.mouseEnabled = enabled;
         this.hintButton.visible = true;
         this.hintButton2.mouseEnabled = enabled;
         this.hintButton2.visible = true;
         if(_data)
         {
            this.hintButton.data = {"name":_data.faction_label};
            this.hintButton2.data = {"name":_data.faction_hint};
            this.factionStatus.textColor = _data.faction_color_state;
            this.factionName.text = _data.faction_name;
            this.factionStatus.text = _data.faction_status;
            this.faction_progress.visible = true;
            if(_data.faction_progress == 0)
            {
               _data.faction_progress = 1;
            }
            this.faction_progress.visible = _data.faction_progress != 0;
            this.faction_progress.set_progress(_data.faction_progress);
            this.faction_icon.gotoAndStop(_data.faction_icon);
            if(_data.faction_bonus != undefined && _data.faction_bonus != "")
            {
               this.textFieldPercent.mouseEnabled = this.textFieldBonus.mouseEnabled = false;
               this.textFieldPercent.visible = true;
               this.textFieldBonus.visible = true;
               this.textFieldBonus.text = String(_data.faction_bonus);
            }
            else
            {
               this.textFieldPercent.visible = false;
               this.textFieldBonus.visible = false;
            }
         }
         else
         {
            this.hintButton2.data = null;
            this.hintButton.data = null;
            this.factionName.text = "";
            this.factionStatus.text = "";
            this.faction_progress.visible = false;
            this.textFieldPercent.visible = false;
            this.textFieldBonus.visible = false;
         }
      }
   }
}

