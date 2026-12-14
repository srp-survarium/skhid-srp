package survarium.controls
{
   import flash.text.TextField;
   import scaleform.clik.controls.Button;
   import scaleform.clik.controls.ListItemRenderer;
   import scaleform.clik.controls.StatusIndicator;
   import survarium.data.LocalizationData;
   
   public class ProfileItemRenderer extends ListItemRenderer
   {
      
      public var textFieldName:FixedTextDots;
      
      public var progress_indicator:StatusIndicator;
      
      public var txLevel:TextField;
      
      public var hintButton:Button;
      
      public var txLevelLabel:TextField;
      
      public var btnChange:Button;
      
      public function ProfileItemRenderer()
      {
         super();
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         invalidateData();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         this.hintButton.tooltipRendererName = "SrvProfileTipRenderer";
         mouseChildren = true;
         this.textFieldName.mouseEnabled = false;
         this.progress_indicator.mouseEnabled = false;
         this.txLevel.mouseEnabled = false;
         LocalizationData.addTextField(this.txLevelLabel,"LEVEL");
      }
      
      override protected function updateText() : void
      {
         var _loc1_:Number = NaN;
         mouseChildren = true;
         if(_data)
         {
            this.textFieldName.text = _data.nickname;
            _loc1_ = 100 * (_data.experience_current / (_data.experience_next_level == 0 ? _data.experience_current : _data.experience_next_level));
            this.progress_indicator.value = _loc1_;
            this.hintButton.data = {"name":String(_data.experience_current) + "/" + String(_data.experience_next_level)};
            this.txLevel.text = _data.skill_level;
         }
      }
   }
}

