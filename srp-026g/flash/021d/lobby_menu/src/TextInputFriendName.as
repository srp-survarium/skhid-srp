package
{
   import flash.display.MovieClip;
   import survarium.controls.SrvTextInput;

   public dynamic class TextInputFriendName extends SrvTextInput
   {
      public var well:MovieClip;

      override protected function initialize() : void
      {
         super.initialize();
         // Timeline fields in the clan and friends panels are scaled to
         // fit. Their measured size already includes that transform.
         initSize();
      }

      // The well spans the control. CLIK lays out the text and reserves
      // its right margin for the search icon independently.
      override protected function draw() : void
      {
         super.draw();
         textField.scaleX = textField.scaleY = 1;
         textField.x = 8;
         textField.y = Math.round((_height - textField.textHeight) / 2) - 2;
         textField.height = _height - textField.y;
         textField.width = _width - 16;
      }

      override public function setActualSize(w:Number, h:Number) : void
      {
         _width = w;
         _height = h;
         well.width = w;
         well.height = h;
         well.alpha = _focused ? .65 : .35;
         textField.background = false;
         graphics.clear();
         graphics.beginFill(0x070605,.73);
         graphics.drawRect(0,0,w,h);
         graphics.endFill();
      }
   }
}
