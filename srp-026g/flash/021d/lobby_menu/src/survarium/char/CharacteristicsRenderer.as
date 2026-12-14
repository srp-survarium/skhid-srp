package survarium.char
{
   import scaleform.clik.controls.ListItemRenderer;
   import survarium.controls.LabelDiffIndicator;
   
   public class CharacteristicsRenderer extends ListItemRenderer
   {
      
      public var indicator:LabelDiffIndicator;
      
      public function CharacteristicsRenderer()
      {
         super();
         preventAutosizing = true;
      }
      
      override public function setData(param1:Object) : void
      {
         this.data = param1;
         invalidateData();
      }
      
      override protected function updateText() : void
      {
         this.indicator.mc_value.visible = false;
         if(_data)
         {
            this.indicator.visible = true;
            this.indicator.label = _data.name;
            this.indicator.value = _data.prop_value;
            this.indicator.prefix = _data.prefix;
            this.indicator.postfix = _data.postfix;
            this.indicator.compare = _data.new_value;
            this.indicator.direction = _data.direction != undefined ? Boolean(_data.direction) : Boolean(1);
         }
         else
         {
            this.indicator.visible = false;
            this.indicator.label = "";
            this.indicator.value = 0;
            this.indicator.compare = 0;
         }
      }
   }
}

