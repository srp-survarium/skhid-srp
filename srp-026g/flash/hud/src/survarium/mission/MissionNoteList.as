package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The list of notes in the right column of Tab's page (MissionNotes), its upper edge at y 0: a row
   // each, its key before it, the open one on the strip of one's own row; a white dot says "not read". In
   // the first row the keys that turn it; under it, with pages, which page it shows.
   public class MissionNoteList extends Sprite
   {
      private static const WIDE:Number = MissionTaskColumn.WIDE;
      private static const ROW:Number = 30;
      // Rows that have a number: those of the keys 1 to 6.
      private static const NUMBERED:int = 6;
      // Where the page's row stands, in rows, so that it is always in the same place.
      private static const PAGE_ROW:int = 8;

      private static const NUMBER_SIZE:Number = 18;
      private static const TITLE_SIZE:Number = 20;
      private static const KEY_SIZE:Number = 17;
      private static const KEY_HIGH:Number = 24;
      private static const TITLE_LEFT:Number = 18;
      // What a name may take of a row, its dot aside.
      private static const TITLE_WIDE:Number = 356;
      private static const TITLE_COLOUR:uint = 0xC6CCC9;
      private static const DONE_COLOUR:uint = 0x939B98;
      private static const KEY_COLOUR:uint = 0xD5DAD7;
      // The strip reaches past the column.
      private static const STRIP_SIDE:Number = 7;
      private static const STRIP_ALPHA:Number = 0.13;
      private static const LINE_ALPHA:Number = 0.28;
      private static const DOT:Number = 3.5;
      private static const DOT_APART:Number = 7;

      private var _letters:MissionLetters;

      public function MissionNoteList(letters:MissionLetters)
      {
         _letters = letters;
      }

      public function draw(notes:MissionNotes) : void
      {
         graphics.clear();
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         if(notes.count == 0)
         {
            return;
         }
         var onPage:Array = notes.onPage;
         row(0,LocalizationData.getName("st_srp_hud_note_task"),notes.open == null,false,false);
         for(var i:int = 0; i < onPage.length; i++)
         {
            var note:MissionNote = onPage[i];
            var open:Boolean = note == notes.open;
            row(i + 1,note.title,open,note.done,!open && !notes.isRead(note));
         }
         keys(Math.min(NUMBERED,onPage.length + 1));
         if(notes.pages > 1)
         {
            pageRow(notes);
         }
      }

      private function row(at:int, title:String, open:Boolean, done:Boolean, unread:Boolean) : void
      {
         var y:Number = at * ROW;
         if(open)
         {
            fill(-STRIP_SIDE,y,WIDE + 2 * STRIP_SIDE,ROW - 2,STRIP_ALPHA);
         }
         if(at < NUMBERED)
         {
            text(String(at + 1),NUMBER_SIZE,open ? MissionLetters.WHITE : MissionLetters.GREY,0,y + 1);
         }
         var name:TextField = text("",TITLE_SIZE,open ? MissionLetters.WHITE : done ? DONE_COLOUR : TITLE_COLOUR,
            TITLE_LEFT,y - 1);
         MissionLetters.named(name,"%1$s",title,TITLE_WIDE);
         if(unread)
         {
            dot(name.x + name.width + DOT_APART,y + ROW / 2);
         }
      }

      // At the right of the first row: the wheel, and the numbers that the page's rows have.
      private function keys(numbered:int) : void
      {
         var right:Number = WIDE - MissionKeyCap.SIDE - 3;
         for each(var name:String in ["1-" + numbered,LocalizationData.getName("st_srp_hud_talk_wheel")])
         {
            var probe:TextField = _letters.field(KEY_SIZE,KEY_COLOUR,TextFormatAlign.LEFT);
            probe.text = name;
            var x:Number = right - probe.width;
            MissionKeyCap.add(this,_letters,name,KEY_SIZE,KEY_COLOUR,x,2,KEY_HIGH);
            right = x - 16;
         }
      }

      private function pageRow(notes:MissionNotes) : void
      {
         var y:Number = PAGE_ROW * ROW + 3;
         fill(0,y + 1,WIDE,1,LINE_ALPHA);
         text(LocalizationData.getName("st_srp_hud_note_page"),TITLE_SIZE,MissionLetters.GREY,0,y + 2);
         var at:TextField = text((notes.page + 1) + " / " + notes.pages,TITLE_SIZE,MissionLetters.WHITE,0,y + 2);
         at.x = Math.round(WIDE - at.width);
         if(notes.unreadElsewhere)
         {
            dot(at.x - 8,y + 17);
         }
      }

      private function text(words:String, size:Number, colour:uint, x:Number, y:Number) : TextField
      {
         var made:TextField = _letters.field(size,colour,TextFormatAlign.LEFT);
         made.text = words;
         made.x = x;
         made.y = Math.round(y);
         addChild(made);
         return made;
      }

      private function fill(x:Number, y:Number, wide:Number, high:Number, alpha:Number) : void
      {
         graphics.beginFill(MissionLetters.WHITE,alpha);
         graphics.drawRect(x,Math.round(y),wide,high);
         graphics.endFill();
      }

      private function dot(x:Number, y:Number) : void
      {
         var drawn:Shape = new Shape();
         drawn.graphics.beginFill(MissionLetters.WHITE);
         drawn.graphics.drawCircle(0,0,DOT);
         drawn.graphics.endFill();
         drawn.x = Math.round(x);
         drawn.y = Math.round(y);
         drawn.filters = MissionLetters.edge();
         addChild(drawn);
      }
   }
}
