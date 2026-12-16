package
{
   import survarium.buttons.ButtonClick;

   // Both 0.21 button faces have the same four frame ranges. Disabled
   // inventory actions also run at half opacity, so their dark fourth
   // frame needs light lettering.
   public class HomeButton extends ButtonClick
   {
      public function HomeButton()
      {
         super();
         addFrameScript(3,stop,7,stop,11,stop,21,stop);
      }

      override protected function updateText() : void
      {
         super.updateText();
         if(textField && !enabled) textField.textColor = 0xc3bdb3;
      }
   }
}
