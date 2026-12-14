package survarium.buttons
{
   import flash.display.MovieClip;
   
   public class LoginButton extends ButtonClick
   {
      
      public var textContainer:MovieClip;
      
      public var textContainerShadow:MovieClip;
      
      public function LoginButton()
      {
         super();
      }
      
      override protected function updateText() : void
      {
         this.textContainer.textField.text = _label;
         this.textContainerShadow.textField.text = _label;
      }
   }
}

