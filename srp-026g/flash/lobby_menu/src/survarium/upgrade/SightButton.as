package survarium.upgrade
{
   import flash.display.Shape;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.buttons.ButtonClick;

   // Both the sight tabs and the two halves of the side switch use the lobby's gold selection line.
   public class SightButton extends ButtonClick
   {
      public var caption:TextField;
      private var plate:Shape;
      private var _chosen:Boolean;

      public function SightButton(w:Number, h:Number)
      {
         super();
         preventAutosizing = true;
         _originalWidth = _width = w;
         _originalHeight = _height = h;
         plate = new Shape();
         addChild(plate);
         caption = new TextField();
         caption.embedFonts = true;
         caption.selectable = caption.mouseEnabled = false;
         caption.x = 6;
         caption.width = w - 12;
         // Hidden controls still contribute to getBounds before their first text arrives.
         caption.height = h;
         addChild(caption);
      }

      public function set text(value:String) : void
      {
         var size:int = 20;
         var format:TextFormat = new TextFormat("Calibri",size,null,true);
         format.align = "center";
         caption.text = value;
         do
         {
            format.size = size--;
            caption.defaultTextFormat = format;
            caption.setTextFormat(format);
         }
         while(caption.textWidth + 4 > caption.width && size >= 12);
         caption.height = caption.textHeight + 4;
         caption.y = Math.round((_height - caption.height) / 2) - 1;
         paint();
      }

      public function get chosen() : Boolean
      {
         return _chosen;
      }

      public function set chosen(value:Boolean) : void
      {
         _chosen = value;
         paint();
      }

      override public function set enabled(value:Boolean) : void
      {
         super.enabled = value;
         paint();
      }

      override protected function setState(state:String) : void
      {
         super.setState(state);
         paint();
      }

      private function paint() : void
      {
         if(!plate || !caption)
         {
            return;
         }
         var hover:Boolean = _state == "over" || _state == "release" || _state == "down";
         caption.textColor = !enabled ? 0x647078 : (_chosen ? 0xF5D6A0 : (hover ? 0xFFFFFF : 0xB9C6CC));
         plate.graphics.clear();
         plate.graphics.beginFill(_chosen ? 0x293740 : (hover ? 0x253741 : 0x131D24));
         plate.graphics.drawRect(0,0,_width,_height);
         plate.graphics.endFill();
         plate.graphics.beginFill(_chosen ? 0xD6A35D : 0x35444B);
         plate.graphics.drawRect(0,_height - 2,_width,2);
         plate.graphics.endFill();
      }
   }
}
