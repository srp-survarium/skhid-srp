package survarium.controls
{
   import flash.events.MouseEvent;
   import flash.external.ExternalInterface;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.ListItemRenderer;
   
   public class PageButton extends ListItemRenderer
   {
      
      internal var tf:TextFormat;
      
      public function PageButton()
      {
         super();
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         invalidate(InvalidationType.DATA);
      }
      
      override public function set selected(param1:Boolean) : void
      {
         super.selected = param1;
         this.updateText();
      }
      
      override protected function handleMouseRollOver(param1:MouseEvent) : void
      {
         super.handleMouseRollOver(param1);
         ExternalInterface.call("sound_play",1);
      }
      
      override protected function handleMouseRelease(param1:MouseEvent) : void
      {
         super.handleMouseRelease(param1);
         ExternalInterface.call("sound_play",0);
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         constraintsDisabled = true;
         preventAutosizing = true;
         this.tf = textField.getTextFormat();
         textField.autoSize = TextFieldAutoSize.LEFT;
         textField.defaultTextFormat = this.tf;
      }
      
      override protected function updateText() : void
      {
         if(!_data || !this.tf)
         {
            return;
         }
         this.tf.underline = selected;
         this.tf.bold = selected;
         textField.setTextFormat(this.tf);
         textField.x = selected ? -1 : 0;
         textField.text = _data.label;
      }
   }
}

