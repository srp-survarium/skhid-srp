package survarium.upgrade
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import survarium.buttons.ButtonClick;

   // Shared typography and buttons for the placement strip and the item editor.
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
         caption = field(this,"caption",6,0,w - 12);
      }

      public static function field(host:Sprite, id:String, x:int, y:int, w:int) : TextField
      {
         var label:TextField = new TextField();
         label.name = id;
         label.embedFonts = true;
         label.selectable = label.mouseEnabled = false;
         label.x = x;
         label.y = y;
         label.width = w;
         label.height = 36;
         host.addChild(label);
         return label;
      }

      public static function fit(label:TextField, value:String, colour:uint, size:int, align:String = "center") : void
      {
         var format:TextFormat = new TextFormat("Calibri",size,colour,true);
         format.align = align;
         label.text = value;
         do
         {
            format.size = size--;
            label.defaultTextFormat = format;
            label.setTextFormat(format);
         }
         while(label.textWidth + 4 > label.width && size >= 12);
      }

      public function set text(value:String) : void
      {
         fit(caption,value,0xB9C6CC,20);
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
