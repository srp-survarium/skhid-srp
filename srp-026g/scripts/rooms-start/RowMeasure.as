package
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.DisplayObject;
   import flash.display.DisplayObjectContainer;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.geom.Matrix;
   import flash.geom.Rectangle;
   import flash.text.TextField;
   import flash.text.TextFormat;
   import flash.utils.getQualifiedClassName;

   // Whether what stands side by side in the rooms window stands on one row, by what is seen of it: a text's
   // capital letters as drawn, not the field round them. The boxes of a row share their middle; its texts stand on
   // one foot; a text in a box, or the biggest beside one, has the middle of its letters on the box's. And no text
   // runs off the panel it begins on, or onto another.
   public class RowMeasure
   {
      // How far off its row a thing may be, in the window's units (pixels at 1280x720).
      private static const MOST_OFF:Number = 0.5;
      // Middles nearer than this are meant for one row (a list row's two lines are further from its middle).
      private static const ONE_ROW:Number = 6;
      // A text this many times as big as the one beside it is a figure, which shares its middle instead.
      private static const FIGURE:Number = 1.25;
      // What shows of the game's check box: its picture's last row is a shadow.
      private static const CHECK_BOX_H:Number = 20;
      // What is drawn as a box, by its name; a member's kick and move by their labels.
      private static const BOXES:RegExp = /^((bots|only|onlyMap|versions|version|tile|unfit|invite):|inviteSeat$|[×»«]\d)/;
      // A shape at least this wide and high is a panel: what is on it is no row with what is beside it.
      private static const PANEL_W:Number = 100;
      private static const PANEL_H:Number = 60;
      // From a field's side to its text.
      private static const GUTTER:Number = 2;
      // The letters are measured this many times their size.
      private static const ZOOM:int = 16;

      // The window's own text maker (RoomsLook.text), for a capital in its font.
      private var _look:Object;
      private var _letters:Object = {};
      private var _panels:Array;
      private var _texts:Array;
      private var _boxes:Array;

      public function RowMeasure(Look:Class)
      {
         super();
         var none:Sprite = new Sprite();
         var font:TextFormat = new TextFormat();
         _look = new Look(none, none, font.font, font.bold);
      }

      // What of `window` is off its row, in words.
      public function off(window:DisplayObjectContainer) : Array
      {
         _panels = [];
         _texts = [];
         _boxes = [];
         gather(window, 0, 0, null, null);
         return offBoxes().concat(offFeet(), offMiddles(), offPanels());
      }

      // The texts that end on another panel than they begin on.
      private function offPanels() : Array
      {
         var said:Array = [];
         for each(var text:Object in _texts)
            if(panelAt(text.right, text.middle) != text.panel)
               said.push(text.what + " runs off its panel");
         return said;
      }

      // The boxes beside each other.
      private function offBoxes() : Array
      {
         var said:Array = [];
         for(var i:int = 0; i < _boxes.length; i++)
            for(var j:int = i + 1; j < _boxes.length; j++)
               if(sameRow(_boxes[i], _boxes[j]) && !level(_boxes[i].middle, _boxes[j].middle))
                  said.push(_boxes[i].what + " is " + (_boxes[i].middle - _boxes[j].middle).toFixed(2) + " lower than " + _boxes[j].what);
         return said;
      }

      // The free texts beside each other.
      private function offFeet() : Array
      {
         var said:Array = [];
         for(var i:int = 0; i < _texts.length; i++)
            for(var j:int = i + 1; j < _texts.length; j++)
            {
               var a:Object = _texts[i];
               var b:Object = _texts[j];
               if(a.box != null || b.box != null || !sameRow(a, b) || level(a.foot, b.foot))
                  continue;
               var figure:Boolean = Math.max(a.size, b.size) >= FIGURE * Math.min(a.size, b.size);
               if(!figure || !level(a.middle, b.middle))
                  said.push(a.what + " stands " + (a.foot - b.foot).toFixed(2) + " lower than " + b.what);
            }
         return said;
      }

      // The texts in a box, and the free ones beside one.
      private function offMiddles() : Array
      {
         var said:Array = [];
         for each(var text:Object in _texts)
            for each(var box:Object in text.box != null ? [text.box] : _boxes)
               if((text.box != null || sameRow(text, box)) && !level(text.middle, box.middle) && !besideOneOn(text, box))
                  said.push(text.what + " is " + (text.middle - box.middle).toFixed(2) + " lower than the middle of "
                     + (text.box != null ? "its box " : "") + box.what);
         return said;
      }

      // Whether a free text stands on the foot of one that is on the box's middle.
      private function besideOneOn(text:Object, box:Object) : Boolean
      {
         return text.box == null && _texts.some(function(main:Object, ... rest):Boolean
         {
            return main.box == null && sameRow(main, box) && level(main.middle, box.middle) && level(main.foot, text.foot);
         });
      }

      private static function level(a:Number, b:Number) : Boolean
      {
         return Math.abs(a - b) <= MOST_OFF;
      }

      private static function sameRow(a:Object, b:Object) : Boolean
      {
         return a.panel == b.panel && Math.abs(a.middle - b.middle) < ONE_ROW;
      }

      // The panels, boxes and one-line texts under `at`, whose parent stands at (x, y) in the window's units. `box`:
      // the one they are in; `shown`: what a mask leaves of them. The panels under a thing are gathered before it, as
      // they are drawn before it.
      private function gather(at:DisplayObject, x:Number, y:Number, box:Object, shown:Rectangle) : void
      {
         if(!at.visible)
            return;
         x += at.x;
         y += at.y;
         var field:TextField = at as TextField;
         if(field != null)
         {
            gatherText(field, x, y, box, shown);
            return;
         }
         if("label" in at)
         {
            if(at["label"] is String && at["label"] != "")
               keep(_boxes, "the button " + at["label"], x, y + at.height / 2, shown);
            return;
         }
         if(at is Bitmap && /^check_/.test(getQualifiedClassName(Bitmap(at).bitmapData)))
            keep(_boxes, "a check box", x, y + CHECK_BOX_H / 2, shown);
         if(at is Shape && at.width >= PANEL_W && at.height >= PANEL_H)
            _panels.push(moved(at.getBounds(at), x, y));
         var parts:DisplayObjectContainer = at as DisplayObjectContainer;
         if(parts == null)
            return;
         if(parts.mask != null)
            shown = moved(parts.mask.getBounds(parts.parent), x - at.x, y - at.y);
         if(BOXES.test(at.name))
         {
            var drawn:Rectangle = moved(drawnOf(parts), x, y);
            box = keep(_boxes, at.name, drawn.x, drawn.y + drawn.height / 2, shown);
         }
         for(var i:int = 0; i < parts.numChildren; i++)
            gather(parts.getChildAt(i), x, y, box, shown);
      }

      private function gatherText(field:TextField, x:Number, y:Number, box:Object, shown:Rectangle) : void
      {
         var typed:Boolean = field.type == "input";
         if(typed)
            box = keep(_boxes, "the input", x, y + field.height / 2, shown);
         if(field.multiline || field.text == "" && !typed)
            return;
         var format:TextFormat = field.text != "" ? field.getTextFormat() : field.defaultTextFormat;
         var letters:Object = lettersOf(format);
         var spare:Number = field.width - field.textWidth;
         var left:Number = x + (format.align == "right" ? spare - GUTTER : format.align == "center" ? spare / 2 : GUTTER);
         var text:Object = keep(_texts, typed ? "the typed digits" : "\"" + field.text + "\"", left, y + (letters.top + letters.foot) / 2, shown);
         if(text == null)
            return;
         text.right = left + field.textWidth;
         text.foot = y + letters.foot;
         text.size = letters.size;
         text.box = box;
      }

      // Kept with its middle and the panel its left end is on; null for one a mask hides.
      private function keep(list:Array, what:String, left:Number, middle:Number, shown:Rectangle) : Object
      {
         if(shown != null && !shown.contains(shown.x, middle))
            return null;
         var kept:Object = {"what": what, "middle": middle, "panel": panelAt(left + 1, middle)};
         list.push(kept);
         return kept;
      }

      // The smallest panel there.
      private function panelAt(x:Number, y:Number) : Rectangle
      {
         var on:Rectangle = null;
         for each(var panel:Rectangle in _panels)
            if(panel.contains(x, y) && (on == null || panel.width * panel.height < on.width * on.height))
               on = panel;
         return on;
      }

      private static function moved(bounds:Rectangle, x:Number, y:Number) : Rectangle
      {
         bounds.offset(x, y);
         return bounds;
      }

      // What a box draws itself, without the fields in it, which may reach out of it.
      private static function drawnOf(box:DisplayObjectContainer) : Rectangle
      {
         var fields:Array = [];
         for(var i:int = box.numChildren - 1; i >= 0; i--)
            if(box.getChildAt(i) is TextField)
               fields.unshift({"field": box.removeChildAt(i), "at": i});
         var drawn:Rectangle = box.getBounds(box);
         for each(var taken:Object in fields)
            box.addChildAt(taken.field, taken.at);
         return drawn;
      }

      // Where a capital's top and foot are in a field of this format, from the field's top: drawn and measured.
      private function lettersOf(format:TextFormat) : Object
      {
         var key:String = format.font + format.bold + format.size;
         if(_letters[key] == null)
         {
            var size:Number = Number(format.size);
            var holder:Sprite = new Sprite();
            var capital:TextField = _look.text(holder, "H", 0, 0, 2 * size, size, 0xFFFFFF);
            capital.defaultTextFormat = format;
            capital.setTextFormat(format);
            capital.textColor = 0xFFFFFF;
            var picture:BitmapData = new BitmapData(2 * size * ZOOM, 2 * size * ZOOM, false, 0);
            picture.draw(holder, new Matrix(ZOOM, 0, 0, ZOOM));
            var seen:Rectangle = picture.getColorBoundsRect(0xFFFFFF, 0, false);
            picture.dispose();
            _letters[key] = {"top": seen.top / ZOOM, "foot": seen.bottom / ZOOM, "size": size};
         }
         return _letters[key];
      }
   }
}
