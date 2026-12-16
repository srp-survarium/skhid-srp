package
{
   import flash.text.TextFormat;
   import survarium.buttons.ButtonClick;

   public dynamic class SetingsButton extends ButtonClick
   {
      public function SetingsButton()
      {
         super();
         // Several Settings timeline instances encode their width as a
         // scale on the newer 20 px placeholder. Keep that width on the
         // original 150 px metal button instead.
         if(scaleX > 3)
         {
            var span:Number = Math.round(20 * scaleX);
            setActualScale(1,1);
            width = span;
         }
         addFrameScript(9,stop,19,stop,29,stop,39,stop);
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(!textField) return;
         var format:TextFormat = new TextFormat("Calibri",14,textField.textColor,true,null,null,null,null,"center");
         textField.defaultTextFormat = format;
         textField.embedFonts = true;
         textField.setTextFormat(format);
         textField.y = 3;
         textField.height = 22;
      }
   }
}
