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
   import survarium.modes.WarFaction;

   // A talk as it stands low in the middle of the screen, on the Tab list's own ground, as high as its
   // words: who speaks, what he says, the answers with one marked. It is built from the foot up, anew at
   // each change.
   public class MissionTalkSheet extends Sprite
   {
      private static const WIDE:Number = 960;
      private static const FOOT:Number = 78;

      private static const SMALL_COLOUR:uint = 0xB6BDBA;
      private static const ROW:Number = 46;
      private static const LABEL_SIZE:Number = 28;
      private static const LABEL_LEFT:Number = 40;
      private static const NUMBER_SIZE:Number = 24;
      private static const REASON_SIZE:Number = 21;
      private static const REASON_COLOUR:uint = 0xC08F7D;
      private static const MARK:BitmapData = new MissionMark();
      // The mark begins with the ground's even part.
      private static const MARK_LEFT:Number = -34;
      private static const MARK_ABOVE:Number = 9;

      private static const WORDS_SIZE:Number = 32;
      private static const QUESTION_SIZE:Number = 23;

      private static const HEAD:Number = 46;
      private static const EMBLEM:Number = 44;
      private static const NAME_SIZE:Number = 33;
      private static const FACTION_SIZE:Number = 21;
      private static const PAGES_SIZE:Number = 24;
      private static const PAGES_COLOUR:uint = 0xA4AAA8;

      private static const GROUND_TOP:BitmapData = new MissionTalkTop();
      private static const GROUND_BODY:BitmapData = new MissionTalkBody();
      private static const GROUND_ABOVE:Number = 36;

      private var _letters:MissionLetters;
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;
      private var _left:Number = 0;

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
         var top:Number = addAnswers(talk.answers,talk.mark,_screenHeight - FOOT);
         top = addWords(talk.words,top) - HEAD;
         addHead(talk,top);
         addGround(top - GROUND_ABOVE);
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

      private function addGround(top:Number) : void
      {
         var ground:Sprite = new Sprite();
         var edge:Bitmap = new Bitmap(GROUND_TOP,PixelSnapping.NEVER,true);
         var body:Shape = new Shape();
         body.y = edge.height;
         body.graphics.beginBitmapFill(GROUND_BODY,null,true,true);
         body.graphics.drawRect(0,0,GROUND_BODY.width,Math.max(0,_screenHeight - Math.round(top) - edge.height));
         body.graphics.endFill();
         ground.addChild(edge);
         ground.addChild(body);
         ground.x = Math.round((_screenWidth - GROUND_BODY.width) / 2);
         ground.y = Math.round(top);
         addChildAt(ground,0);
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
   }
}
