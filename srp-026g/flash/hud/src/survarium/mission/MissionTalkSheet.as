package survarium.mission
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.PixelSnapping;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.filters.DropShadowFilter;
   import flash.geom.ColorTransform;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.constants.Faction;
   import survarium.data.LocalizationData;
   import survarium.modes.WarFaction;

   // A talk as it stands low in the middle of the screen, on the soft dark ground of the goal and the
   // captions, as high as its words: who speaks, what he says, the brief's rows, the answers with one
   // marked, the keys. It is built from the foot up, anew at each change.
   public class MissionTalkSheet extends Sprite
   {
      private static const WIDE:Number = 960;
      private static const FOOT:Number = 70;

      private static const SMALL:Number = 20;
      private static const SMALL_COLOUR:uint = 0xB6BDBA;
      private static const KEY_GROUND:uint = 0x0A0E0E;
      private static const KEY_ALPHA:Number = 0.82;
      private static const KEY_HIGH:Number = 27;
      private static const KEY_SIDE:Number = 5;
      // Before a word, between a key and what stands after it, and between one pair and the next.
      private static const WORD_GAP:Number = 7;
      private static const KEY_GAP:Number = 14;
      private static const PAIR_GAP:Number = 20;

      private static const ROW:Number = 46;
      private static const LABEL_SIZE:Number = 28;
      private static const LABEL_LEFT:Number = 40;
      private static const NUMBER_SIZE:Number = 24;
      private static const REASON_SIZE:Number = 21;
      private static const REASON_COLOUR:uint = 0xC08F7D;
      private static const MARK:BitmapData = new MissionMark();
      // The mark fades in far left of the words' column.
      private static const MARK_LEFT:Number = -170;
      private static const MARK_ABOVE:Number = 9;

      private static const BRIEF_SIZE:Number = 26;
      private static const BRIEF_WORD_SIZE:Number = 22;
      // The grey word stands so much lower, on the line of the larger letters beside it.
      private static const BRIEF_WORD_LOWER:Number = 5;
      private static const BRIEF_GAP:Number = 34;
      private static const BRIEF_ROW:Number = 38;
      private static const BRIEF_ABOVE:Number = 28;
      private static const BRIEF_BELOW:Number = 47;

      private static const WORDS_SIZE:Number = 32;
      private static const QUESTION_SIZE:Number = 23;

      private static const HEAD:Number = 46;
      private static const EMBLEM:Number = 44;
      private static const NAME_SIZE:Number = 33;
      private static const FACTION_SIZE:Number = 21;
      private static const PAGES_SIZE:Number = 24;
      private static const PAGES_COLOUR:uint = 0xA4AAA8;

      // So far the ground reaches past the words on both sides, over the head's row and under the screen:
      // its soft edges lie there.
      private static const GROUND_SIDE:Number = 250;
      private static const GROUND_ABOVE:Number = 52;
      private static const GROUND_BELOW:Number = 60;
      // What stands over a talk begins so far above its head's row.
      private static const ABOVE:Number = 36;

      private var _letters:MissionLetters;
      private var _ground:MissionShade = new MissionShade();
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;
      private var _left:Number = 0;
      private var _high:Number = 0;

      public function MissionTalkSheet(letters:MissionLetters)
      {
         _letters = letters;
         visible = false;
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _screenWidth = screenWidth;
         _screenHeight = screenHeight;
         _left = (screenWidth - WIDE) / 2;
      }

      // From the screen's foot to where what stands over the talk begins; 0 while it does not show.
      public function get high() : Number
      {
         return visible ? _high : 0;
      }

      public function get wordsLeft() : Number
      {
         return _left;
      }

      // Null: no talk is open.
      public function show(talk:MissionTalk) : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         visible = talk != null && talk.words.text.length > 0;
         if(!visible)
         {
            return;
         }
         var top:Number = _screenHeight - FOOT;
         addKeys(talk,top);
         top = addAnswers(talk.answers,talk.mark,top - 8);
         top = addBrief(talk.briefRows,top);
         top = addWords(talk.words,top) - HEAD;
         addHead(talk,top);
         _high = _screenHeight - top + ABOVE;
         _ground.cover(_left - GROUND_SIDE,top - GROUND_ABOVE,WIDE + 2 * GROUND_SIDE,
            _screenHeight - top + GROUND_ABOVE + GROUND_BELOW);
         addChildAt(_ground,0);
      }

      // From the right: each key on its dark ground before the word for what it does.
      private function addKeys(talk:MissionTalk, top:Number) : void
      {
         var right:Number = _left + WIDE;
         var count:int = talk.answers.length;
         if(talk.words.isLast && count == 0)
         {
            return;
         }
         if(count > 1)
         {
            right = addWord("st_srp_hud_talk_move",right,top);
            right = addKey(LocalizationData.getName("st_srp_hud_talk_wheel"),right,top);
            right = addKey("1-" + count,right,top) - PAIR_GAP;
         }
         right = addWord(talk.words.isLast ? "st_srp_hud_talk_choose" : "st_srp_hud_talk_next",right,top);
         addKey(LocalizationData.getName("st_srp_hud_talk_use"),right,top);
      }

      // Both give back where the next one, left of it, ends.
      private function addWord(key:String, right:Number, top:Number) : Number
      {
         var word:TextField = add(LocalizationData.getName(key),SMALL,SMALL_COLOUR,0,top + 1);
         word.x = Math.round(right - word.width);
         return right - word.width - WORD_GAP;
      }

      private function addKey(name:String, right:Number, top:Number) : Number
      {
         var key:TextField = _letters.field(SMALL,MissionLetters.WHITE);
         key.text = name;
         key.x = Math.round(right - key.width - WORD_GAP);
         key.y = Math.round(top + 1);
         bar(key.x - KEY_SIDE,top + 2,key.width + 2 * KEY_SIDE,KEY_HIGH,KEY_GROUND,KEY_ALPHA);
         addChild(key);
         return right - key.width - WORD_GAP - KEY_GAP;
      }

      private function addAnswers(answers:Array, mark:int, foot:Number) : Number
      {
         if(answers.length == 0)
         {
            return foot;
         }
         var top:Number = foot - answers.length * ROW;
         for(var i:int = 0; i < answers.length; i++)
         {
            addAnswer(answers[i],i + 1,i == mark,top + i * ROW);
         }
         return top - 12;
      }

      private function addAnswer(answer:MissionAnswer, number:int, marked:Boolean, top:Number) : void
      {
         var colour:uint = answer.colour(marked);
         if(marked)
         {
            addMark(top,colour);
         }
         add(String(number),NUMBER_SIZE,answer.goes ? colour : marked ? MissionLetters.WHITE : MissionLetters.GREY,_left,top + 6);
         var label:TextField = add(answer.label,LABEL_SIZE,colour,_left + LABEL_LEFT,top);
         label.y = Math.round(top + (ROW - label.height) / 2);
         if(answer.reason.length > 0)
         {
            add(answer.reason,REASON_SIZE,REASON_COLOUR,label.x + label.width + 12,label.y + 8);
         }
      }

      private function addMark(top:Number, colour:uint) : void
      {
         var mark:Bitmap = new Bitmap(MARK,PixelSnapping.NEVER,true);
         mark.x = _left + MARK_LEFT;
         mark.y = top - MARK_ABOVE;
         mark.transform.colorTransform = new ColorTransform(0,0,0,1,colour >> 16,colour >> 8 & 0xFF,colour & 0xFF,0);
         addChild(mark);
      }

      private function addBrief(rows:Array, foot:Number) : Number
      {
         if(rows.length == 0)
         {
            return foot;
         }
         var top:Number = foot - BRIEF_BELOW - rows.length * BRIEF_ROW;
         var widest:Number = 0;
         for(var i:int = 0; i < rows.length; i++)
         {
            var word:TextField = add(rows[i].word,BRIEF_WORD_SIZE,MissionLetters.GREY,_left,top + i * BRIEF_ROW + BRIEF_WORD_LOWER);
            widest = Math.max(widest,word.width);
         }
         for(i = 0; i < rows.length; i++)
         {
            add(rows[i].text,BRIEF_SIZE,MissionLetters.WHITE,_left + widest + BRIEF_GAP,top + i * BRIEF_ROW);
         }
         return top - BRIEF_ABOVE;
      }

      private function addWords(words:MissionWords, foot:Number) : Number
      {
         var text:TextField = add(words.text,WORDS_SIZE,MissionLetters.WHITE,_left,0);
         text.y = Math.round(foot - text.height);
         if(words.question.length == 0)
         {
            return foot - text.height;
         }
         var question:TextField = add(words.question,QUESTION_SIZE,MissionLetters.GREY,_left,0);
         var top:Number = foot - text.height - question.height + 2;
         question.y = Math.round(top);
         return top;
      }

      private function addHead(talk:MissionTalk, top:Number) : void
      {
         var faction:int = WarFaction.ofEmblem(talk.emblem);
         var nameLeft:Number = _left;
         if(faction != Faction.NONE)
         {
            var emblem:Bitmap = new Bitmap(WarFaction.emblem(faction),PixelSnapping.AUTO,true);
            emblem.scaleX = emblem.scaleY = EMBLEM / emblem.height;
            emblem.x = _left;
            emblem.y = Math.round(top);
            emblem.filters = [new DropShadowFilter(2,90,0,0.7,4,4,1)];
            addChild(emblem);
            nameLeft += emblem.width + 11;
         }
         var name:TextField = add(talk.name,NAME_SIZE,MissionLetters.WHITE,nameLeft,top - 1);
         if(faction != Faction.NONE)
         {
            add(WarFaction.name(faction),FACTION_SIZE,SMALL_COLOUR,name.x + name.width + 9,top + 11);
         }
         if(talk.words.pages > 1)
         {
            addPages(talk.words,top);
         }
      }

      // "1/3" at the right end, as the ammunition is counted.
      private function addPages(words:MissionWords, top:Number) : void
      {
         var all:TextField = add("/" + words.pages,PAGES_SIZE,PAGES_COLOUR,0,top + 8);
         var page:TextField = add(String(words.page),WORDS_SIZE,MissionLetters.WHITE,0,top);
         all.x = Math.round(_left + WIDE - all.width);
         page.x = Math.round(all.x - page.width + 3);
      }

      // A text from `x` on, in several lines where it is wider than the sheet.
      private function add(text:String, size:Number, colour:uint, x:Number, y:Number) : TextField
      {
         var field:TextField = _letters.field(size,colour,TextFormatAlign.LEFT);
         MissionLetters.fill(field,text,WIDE);
         field.x = Math.round(x);
         field.y = Math.round(y);
         addChild(field);
         return field;
      }

      private function bar(x:Number, y:Number, wide:Number, high:Number, colour:uint, alpha:Number) : void
      {
         var shape:Shape = new Shape();
         shape.graphics.beginFill(colour,alpha);
         shape.graphics.drawRect(Math.round(x),Math.round(y),Math.round(wide),high);
         shape.graphics.endFill();
         addChild(shape);
      }
   }
}
