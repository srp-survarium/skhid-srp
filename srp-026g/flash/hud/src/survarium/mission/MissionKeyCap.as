package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;

   // A key's name on its dark cap.
   public class MissionKeyCap
   {
      private static const GROUND:uint = 0x0A0E0E;
      private static const ALPHA:Number = 0.82;
      // The cap reaches so far past the name on each side.
      public static const SIDE:Number = 5;

      // Into `parent`, the name's left end at `x`, the cap's upper edge at `y`; returns the name's field.
      public static function add(parent:Sprite, letters:MissionLetters, name:String, size:Number, colour:uint,
         x:Number, y:Number, high:Number) : TextField
      {
         var made:TextField = letters.field(size,colour,TextFormatAlign.LEFT);
         made.text = name;
         made.x = Math.round(x);
         made.y = Math.round(y);
         parent.graphics.beginFill(GROUND,ALPHA);
         parent.graphics.drawRect(Math.round(made.x - SIDE),made.y,Math.round(made.width + 2 * SIDE),high);
         parent.graphics.endFill();
         parent.addChild(made);
         return made;
      }
   }
}
