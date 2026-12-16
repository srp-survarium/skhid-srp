package survarium.upgrade
{
   import survarium.buttons.ButtonClick;

   // Keep the original stepper's small metal arrow inside a full-size
   // pointer target. A page change leaves the target under the cursor.
   public class PageArrow extends ButtonClick
   {
      public static const WIDTH:int = 26;
      public static const HEIGHT:int = 30;
      private const icon:OptionStepper_Arrow = new OptionStepper_Arrow();

      public function PageArrow()
      {
         super();
         preventAutosizing = true;
         focusable = false;
         mouseChildren = false;
         graphics.beginFill(0,.01);
         graphics.drawRect(0,0,WIDTH,HEIGHT);
         graphics.endFill();
         _originalWidth = _width = WIDTH;
         _originalHeight = _height = HEIGHT;
         icon.y = 10;
         icon.mouseEnabled = icon.mouseChildren = false;
         // The stepper's resting chevron is almost transparent. Here both
         // directions are always available whenever the pair is shown.
         icon.gotoAndStop(11);
         icon.alpha = .75;
         addChild(icon);
      }

      public function set pointRight(value:Boolean) : void
      {
         icon.scaleX = value ? -1 : 1;
         icon.x = value ? 17 : 9;
      }

      override protected function setState(state:String) : void
      {
         super.setState(state);
         if(icon) icon.alpha = state == "over" || state == "release" ? 1 : .75;
      }
   }
}
