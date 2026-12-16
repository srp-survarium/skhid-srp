package
{
   import flash.display.Sprite;
   import flash.text.TextFormat;
   import scaleform.clik.controls.Button;
   import survarium.controls.SliderTrack;
   import survarium.menu.OptionSlider;

   public dynamic class SrvOptionSlider extends OptionSlider
   {
      private var hit:Sprite = new Sprite();

      public function SrvOptionSlider()
      {
         super();
         slider.enabled = true;
         slider.enableInitCallback = false;
         slider.focusable = true;
         slider.liveDragging = true;
         slider.maximum = 4;
         slider.minimum = 1;
         slider.offsetLeft = slider.offsetRight = 0;
         textField.width = 266;
         textFieldValue.width = 51;
         // The 0.21 line is only two pixels high. Its full well takes a press.
         hit.graphics.beginFill(0,.01);
         hit.graphics.drawRect(0,0,182,22);
         hit.graphics.endFill();
         hit.x = slider.x;
         hit.y = -6;
         hit.mouseEnabled = false;
         addChildAt(hit,0);
         slider.track.hitArea = hit;
         // The 0.21 rail is white, and its amber value strip starts with
         // zero alpha. Preserve the metal thumb and show the filled length.
         slider.track.alpha = .24;
         var fill:Button = SliderTrack(slider).trackValue;
         fill.mouseEnabled = false;
         fill.alpha = 1;
         fill.x = slider.track.x;
         fill.y = slider.track.y;
         fill.height = 2;
         slider.snapInterval = 1;
         slider.snapping = true;
         // Set the initial thumb without dispatching a change or re-entering
         // the Graphics timeline before its brightness dialog has been placed.
         slider.position = slider.minimum;
         slider.visible = true;
      }

      // The short World FOV row has room for the original 0.21 layout.
      // Keep the thumb circular and the input in the rail's own coordinates.
      public function inlineValue() : void
      {
         y += textField.y + 6;
         textField.x = 6;
         textField.y = -5;
         textField.height = 22;
         textField.width = 108;
         var format:TextFormat = textField.defaultTextFormat;
         while(textField.textWidth + 4 > textField.width && int(format.size) > 10)
         {
            format.size = int(format.size) - 1;
            textField.setTextFormat(format);
         }
         textFieldValue.x = 115;
         textFieldValue.y = -5;
         textFieldValue.width = 34;
         textFieldValue.height = 22;
         if(slider.parent != this) return;
         var rail:Sprite = new Sprite();
         addChild(rail);
         rail.scaleX = 100 / 182;
         rail.x = 155;
         slider.x = hit.x = 0;
         slider.thumb.setActualScale(1 / rail.scaleX,1);
         rail.addChild(hit);
         rail.addChild(slider);
      }
   }
}
