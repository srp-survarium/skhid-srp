package survarium.char
{
   import scaleform.clik.controls.ListItemRenderer;
   import survarium.controls.FixedText;
   
   public class TitulNameRender extends ListItemRenderer
   {
      
      public var name_tx:FixedText;
      
      public function TitulNameRender()
      {
         super();
      }
      
      override public function setData(param1:Object) : void
      {
         this.data = param1;
         this.updateSlot();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         mouseChildren = true;
         mouseEnabled = true;
      }
      
      protected function updateSlot() : void
      {
         if(!data)
         {
            return;
         }
         this.name_tx.text = data.name;
      }
   }
}

