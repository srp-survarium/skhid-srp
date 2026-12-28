package survarium.mission
{
   import flash.display.Sprite;
   import flash.geom.Rectangle;
   import flash.text.TextField;

   // What the pins are called, on Tab's map: each name under its pin, over it or beside it, where it lies on no
   // other name and no pin; a name for which there is no such place is left out.
   public class MissionMapLabels extends Sprite
   {
      private static const SIZE:Number = 17;
      private static const GAP:Number = 1;

      private var _letters:MissionLetters;

      public function MissionMapLabels(letters:MissionLetters)
      {
         _letters = letters;
         mouseEnabled = mouseChildren = false;
      }

      // `pins`: {label, box, colour?} each, its box in this layer's coordinates; `marks`: the boxes of every pin on the map;
      // `map`: what of the map shows; `scale`: how much smaller the map is shown than it is drawn.
      public function show(pins:Array, marks:Array, map:Rectangle, scale:Number) : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         var taken:Array = marks.concat();
         for each(var pin:Object in pins)
         {
            var colour:uint = pin.colour != undefined ? uint(pin.colour) : MissionLetters.WHITE;
            var text:TextField = _letters.field(SIZE,colour);
            text.text = pin.label;
            text.scaleX = text.scaleY = 1 / scale;
            var room:Rectangle = place(pin.box,text.width,text.height,taken,map);
            if(room != null)
            {
               text.x = room.x;
               text.y = room.y;
               addChild(text);
               taken.push(room);
            }
         }
      }

      private static function place(box:Rectangle, wide:Number, high:Number, taken:Array, map:Rectangle) : Rectangle
      {
         var middle:Number = box.x + (box.width - wide) / 2;
         var rooms:Array = [new Rectangle(middle,box.bottom + GAP,wide,high),
            new Rectangle(middle,box.y - high - GAP,wide,high),
            new Rectangle(box.right + GAP,box.y + (box.height - high) / 2,wide,high),
            new Rectangle(box.x - wide - GAP,box.y + (box.height - high) / 2,wide,high),
            new Rectangle(middle,box.y + (box.height - high) / 2,wide,high)];
         for each(var room:Rectangle in rooms)
         {
            if(map.containsRect(room) && !taken.some(function(other:Rectangle, i:int, all:Array) : Boolean
            {
               return room.intersects(other);
            }))
            {
               return room;
            }
         }
         return null;
      }
   }
}
