package survarium.controls
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import scaleform.clik.controls.TipRenderer;
   
   public class CategoryTipRenderer extends TipRenderer
   {
      
      public var textField:TextField;
      
      public var background:Sprite;
      
      public function CategoryTipRenderer()
      {
         super();
         if(this.textField)
         {
            this.textField.autoSize = "left";
         }
      }
      
      override protected function invalidateData() : void
      {
         this.textField.text = _data.tip;
         this.background.width = this.textField.textWidth + 16;
      }
   }
}

