package survarium.modes
{
   import flash.display.Bitmap;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.constants.Faction;

   // Faction Wars: a team's faction over its column of the Tab list, in place of the team's name
   // (PlayerList.headColumns): its emblem, then its name, on one line from the column's left edge.
   public class FactionHeader extends Sprite
   {
      // The emblem's box in the hud's units, a row of the list (30) square: the tallest emblem
      // (69 px) fills its height, the others keep the sizes the game gives them beside it.
      private static const BOX:Number = 30;
      private static const TALLEST:Number = 69;
      private static const GAP:Number = 8;
      // The name's size, and the least it is made to fit its column (fit).
      private static const SIZE:int = 22;
      private static const SMALLEST:int = 12;

      private var _emblem:Bitmap = new Bitmap();
      private var _name:TextField = new TextField();
      // The faction shown, whose emblem _emblem holds.
      private var _faction:int = Faction.NONE;

      // The whole format of `source` in white: its font is embedded in one cut only (ModeNotice).
      public function FactionHeader(source:TextField)
      {
         mouseEnabled = mouseChildren = false;
         addChild(_emblem);
         var format:TextFormat = source.length > 0 ? source.getTextFormat() : source.defaultTextFormat;
         format.align = "left";
         format.color = 0xFFFFFF;
         format.size = SIZE;
         _name.defaultTextFormat = format;
         _name.embedFonts = source.embedFonts;
         _name.mouseEnabled = _name.selectable = false;
         _name.autoSize = TextFieldAutoSize.LEFT;
         _name.x = BOX + GAP;
         addChild(_name);
         visible = false;
      }

      // `faction`'s emblem and name (its size SIZE until fit); Faction.NONE hides it.
      public function show(faction:int) : void
      {
         visible = faction != Faction.NONE;
         if(!visible)
            return;
         _name.text = WarFaction.name(faction);
         if(faction == _faction)
            return;
         if(_emblem.bitmapData != null)
            _emblem.bitmapData.dispose();
         _emblem.bitmapData = WarFaction.emblem(faction);
         _emblem.smoothing = true;
         _emblem.scaleX = _emblem.scaleY = BOX / TALLEST;
         _emblem.x = (BOX - _emblem.width) / 2;
         _emblem.y = (BOX - _emblem.height) / 2;
         _faction = faction;
      }

      // The line at most `width` wide: the name's size down to SMALLEST, as the longest names need.
      public function fit(width:Number) : void
      {
         var format:TextFormat = _name.getTextFormat();
         for(var size:int = SIZE; size >= SMALLEST; size--)
         {
            format.size = size;
            _name.setTextFormat(format);
            if(_name.x + _name.width <= width)
               break;
         }
         _name.y = (BOX - _name.height) / 2;
      }
   }
}
