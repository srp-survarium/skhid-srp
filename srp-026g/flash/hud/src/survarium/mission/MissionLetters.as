package survarium.mission
{
   import flash.filters.DropShadowFilter;
   import flash.filters.GlowFilter;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;

   // The mission panel's texts: the match screen's bold condensed letters with a dark edge.
   public class MissionLetters
   {
      public static const WHITE:uint = 0xFFFFFF;
      // Where a line of the dictionaries takes what fills it, and where it takes a second thing.
      private static const MARK:String = "%1$s";
      private static const SECOND_MARK:String = "%2$s";
      // A squad mate's green, as their names have it.
      public static const MATE:uint = 0x8FDC4A;
      // Small lines under a white one.
      public static const SOFT:uint = 0xDDE2E0;
      // A speaker's name.
      public static const GREY:uint = 0xA9B0AD;

      // A line of a text of several is at least so wide when they are made alike (balance).
      private static const NARROWEST:Number = 240;
      private static const BALANCE_STEP:Number = 16;

      private var _source:TextField;

      // `source`: a label of the movie in these letters. Its whole format is taken: its font is
      // embedded in one cut only, and a format that names the font without its bold finds none.
      public function MissionLetters(source:TextField)
      {
         _source = source;
      }

      public function field(size:Number, colour:uint, align:String = TextFormatAlign.CENTER) : TextField
      {
         var format:TextFormat = _source.length > 0 ? _source.getTextFormat() : _source.defaultTextFormat;
         var made:TextField = new TextField();
         format.size = size;
         format.color = colour;
         format.align = align;
         format.leading = Math.round(-size / 20);
         made.defaultTextFormat = format;
         made.embedFonts = _source.embedFonts;
         made.selectable = made.mouseEnabled = false;
         made.multiline = true;
         made.autoSize = TextFieldAutoSize.LEFT;
         made.filters = edge();
         return made;
      }

      // The dark edge of a letter, and of a sign that stands among letters.
      public static function edge() : Array
      {
         return [new GlowFilter(0,0.75,3,3,1.6,2),new DropShadowFilter(2,90,0,0.55,4,4,1)];
      }

      // `text` in one line, or in several where it is wider than `most`.
      public static function fill(field:TextField, text:String, most:Number) : void
      {
         field.wordWrap = false;
         field.text = text;
         if(field.width > most)
         {
            field.wordWrap = true;
            field.width = most;
         }
      }

      // The lines of a text of several made about as long as each other: as narrow as they go without
      // one line more.
      public static function balance(field:TextField) : void
      {
         var lines:int = field.numLines;
         if(lines < 2)
         {
            return;
         }
         while(field.width > NARROWEST && field.numLines == lines)
         {
            field.width -= BALANCE_STEP;
         }
         if(field.numLines > lines)
         {
            field.width += BALANCE_STEP;
         }
      }

      // `name` as it stands in a line of letters of `size`: with three dots for what is past `most`.
      public function cut(name:String, size:Number, most:Number) : String
      {
         var made:TextField = field(size,WHITE);
         named(made,"%1$s",name,most);
         return made.text;
      }

      // `line` with `name` in its %1$s; while it is wider than `most`, the name loses its last letter and
      // ends in three dots.
      public static function named(field:TextField, line:String, name:String, most:Number) : void
      {
         field.wordWrap = false;
         field.text = filled(line,name);
         for(var kept:int = name.length - 1; field.width > most && kept > 0; kept--)
         {
            field.text = filled(line,name.substr(0,kept) + "\u2026");
         }
      }

      // `line` with `value` in its %1$s.
      public static function filled(line:String, value:String) : String
      {
         return line.indexOf(MARK) < 0 ? line : around(line).join(value);
      }

      // `line` with `first` in its %1$s and `second` in its %2$s, in whichever order they stand.
      public static function filledBoth(line:String, first:String, second:String) : String
      {
         var at:int = line.indexOf(SECOND_MARK);
         if(at < 0)
         {
            return filled(line,first);
         }
         return filled(line.substr(0,at),first) + second + filled(line.substr(at + SECOND_MARK.length),first);
      }

      // What stands before and after the %1$s of `line`: all of it and "" where it has none. By the mark's
      // place, not String.replace or split: in the game's engine a replace leaves the mark where it is, and a
      // split of a line that is the mark alone gives nothing to join (both seen in a game; Ruffle does neither).
      public static function around(line:String) : Array
      {
         var at:int = line.indexOf(MARK);
         return at < 0 ? [line,""] : [line.substr(0,at),line.substr(at + MARK.length)];
      }

      public static function centre(field:TextField, x:Number) : void
      {
         field.x = Math.round(x - field.width / 2);
      }
   }
}
