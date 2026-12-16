package
{
   import flash.text.TextFormat;
   import survarium.controls.UnfocusedCheckBox;

   public dynamic class CheckBoxShared extends UnfocusedCheckBox
   {
      public function CheckBoxShared()
      {
         super();
         addFrameScript(9,stop,19,stop,29,stop,39,stop,49,stop,59,stop,69,stop,79,stop);
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(!textField) return;
         textField.x = 31;
         textField.y = 0;
         textField.height = 24;
         var format:TextFormat = textField.defaultTextFormat;
         format.size = 15;
         format.color = selected ? 0xead8b9 : 0xcac5bb;
         textField.defaultTextFormat = format;
         textField.setTextFormat(format);
      }
   }
}
