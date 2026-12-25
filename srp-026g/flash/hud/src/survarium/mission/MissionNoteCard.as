package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The note that opens by itself for the one who found it: at the left edge under the minimap, on the
   // soft shade, "Note", its name, its words and the key that closes it. The middle of the screen stays
   // free.
   public class MissionNoteCard extends Sprite
   {
      private static const LEFT:Number = 76;
      private static const TOP:Number = 300;
      private static const WIDE:Number = MissionTaskColumn.WIDE;

      private static const KIND_SIZE:Number = 20;
      private static const NAME_SIZE:Number = 28;
      private static const WORDS_SIZE:Number = 21;
      private static const WORDS_COLOUR:uint = 0xD5DAD7;
      private static const CLOSE_COLOUR:uint = 0xB6BDBA;
      private static const KEY_HIGH:Number = 27;

      // The ground reaches past the text, and lets so much of the world through.
      private static const GROUND_SIDE:Number = 150;
      private static const GROUND_ABOVE:Number = 40;
      private static const GROUND_BELOW:Number = 34;
      private static const GROUND_ALPHA:Number = 0.72;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _page:Sprite = new Sprite();
      private var _note:MissionNote = null;

      public function MissionNoteCard(letters:MissionLetters)
      {
         _letters = letters;
         visible = false;
         _ground.alpha = GROUND_ALPHA;
         addChild(_ground);
         addChild(_page);
      }

      // The note that is open here, null while there is none.
      public function get note() : MissionNote
      {
         return _note;
      }

      public function show(note:MissionNote) : void
      {
         _note = note;
         visible = note != null;
         if(visible)
         {
            draw();
         }
      }

      // Also after the texts were handed again, for the key that closes it.
      public function draw() : void
      {
         _page.graphics.clear();
         while(_page.numChildren > 0)
         {
            _page.removeChildAt(0);
         }
         var y:Number = TOP;
         y += text(LocalizationData.getName("st_srp_hud_note"),KIND_SIZE,MissionLetters.GREY,y).height - 5;
         y += text(_note.title,NAME_SIZE,MissionLetters.WHITE,y).height + 3;
         y += text(_note.words,WORDS_SIZE,WORDS_COLOUR,y).height + 12;
         var key:TextField = MissionKeyCap.add(_page,_letters,LocalizationData.getName("st_srp_hud_talk_use"),
            KIND_SIZE,MissionLetters.WHITE,LEFT + MissionKeyCap.SIDE,y + 1,KEY_HIGH);
         var close:TextField = text(LocalizationData.getName("st_srp_hud_note_close"),KIND_SIZE,CLOSE_COLOUR,y);
         close.x = Math.round(key.x + key.width + 13);
         _ground.cover(LEFT - GROUND_SIDE,TOP - GROUND_ABOVE,WIDE + 2 * GROUND_SIDE,
            y - TOP + GROUND_ABOVE + GROUND_BELOW + 30);
      }

      private function text(words:String, size:Number, colour:uint, y:Number) : TextField
      {
         var made:TextField = _letters.field(size,colour,TextFormatAlign.LEFT);
         MissionLetters.fill(made,words,WIDE);
         made.x = LEFT;
         made.y = Math.round(y);
         _page.addChild(made);
         return made;
      }
   }
}
