package
{
   import flash.events.Event;
   import survarium.buttons.ButtonClickPlay;

   public dynamic class PlayButton extends ButtonClickPlay
   {
      public function PlayButton()
      {
         super();
         addFrameScript(9,stop,19,stop,29,stop,39,stop);
         addEventListener(Event.FRAME_CONSTRUCTED,onFrame);
      }

      // Each state places a fresh textField2. CLIK normally updates only
      // when textField (the first layer, absent in 0.21d) exists.
      private function onFrame(e:Event) : void
      {
         if(textField2 && textField2.text != _label) updateText();
      }

      override protected function updateText() : void
      {
         if(!textField2) return;
         textField2.defaultTextFormat = textField2.getTextFormat();
         textField2.scaleX = 1;
         textField2.text = _label ? _label : "";
         textField2.width = Math.max(150,textField2.textWidth + 6);
         textField2.scaleX = 150 / textField2.width;
      }
   }
}
