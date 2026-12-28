package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The card that asks whether the squad is ready, low in the middle on the soft dark ground of a talk:
   // the step's name, what there is to know, who is ready, and the key for it. Who has pressed reads that the
   // others are waited for, the key to cancel small beside it. Once the count runs, the seconds stand there and
   // a press does nothing. The player moves about meanwhile. Built from the foot up, anew at
   // each change.
   public class MissionReadyCard extends Sprite
   {
      private static const WIDE:Number = 960;
      // Over the quick slots.
      private static const FOOT:Number = 150;
      private static const TITLE_SIZE:Number = 36;
      private static const WORD_SIZE:Number = 22;
      // The grey word stands so much lower, on the line of the larger letters beside it.
      private static const WORD_LOWER:Number = 5;
      private static const ROW_SIZE:Number = 26;
      private static const ROW:Number = 38;
      private static const ROW_GAP:Number = 34;
      private static const COUNT_SIZE:Number = 26;
      private static const NAME_GAP:Number = 16;
      private static const KEY_SIZE:Number = 30;
      private static const CANCEL_SIZE:Number = 22;
      private static const KEY_GROUND:uint = 0x0A0E0E;
      private static const KEY_ALPHA:Number = 0.82;
      private static const KEY_SIDE:Number = 8;
      private static const KEY_GAP:Number = 18;
      // Between the words of the waiting and the key to cancel.
      private static const CANCEL_GAP:Number = 36;
      // Between the title, the rows, who is ready and the key.
      private static const PART_GAP:Number = 18;
      // So far the ground reaches past the words, its soft edges there.
      private static const GROUND_SIDE:Number = 250;
      private static const GROUND_ABOVE:Number = 52;
      private static const GROUND_BELOW:Number = 52;

      private var _letters:MissionLetters;
      private var _nameOf:Function;
      private var _ground:MissionShade = new MissionShade();
      private var _rows:MissionRows = new MissionRows();
      private var _title:String = "";
      // MissionVoter: who is ready.
      private var _ready:Array = [];
      // How many are asked; 0 while there is no card.
      private var _of:int = 0;
      // When the count ends (MissionNow), NaN while none runs.
      private var _until:Number = NaN;
      // The seconds that the card says.
      private var _left:int = 0;
      private var _covered:Boolean = false;
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;
      private var _top:Number = 0;

      // `nameOf`: a player's name by his place.
      public function MissionReadyCard(letters:MissionLetters, nameOf:Function)
      {
         _letters = letters;
         _nameOf = nameOf;
         visible = false;
      }

      public function row(number:int, count:int, row:MissionBriefRow) : void
      {
         _rows.take(number,count,row);
      }

      // `ready` (MissionVoter) of `of` players are.
      public function waiting(ready:Array, of:int, title:String) : void
      {
         tell(ready,of,title,NaN);
      }

      // The same, and the count ends at `until` (MissionNow).
      public function counting(ready:Array, of:int, title:String, until:Number) : void
      {
         tell(ready,of,title,until);
      }

      public function take() : void
      {
         _rows.clear();
         tell([],0,"",NaN);
      }

      // Something else has the screen.
      public function set covered(value:Boolean) : void
      {
         if(value != _covered)
         {
            _covered = value;
            lay();
         }
      }

      // Whether a press says anything: the card shows and no count runs.
      public function get takesPress() : Boolean
      {
         return visible && isNaN(_until);
      }

      // What a press says: that the player is ready, or is not after all.
      public function get pressed() : Boolean
      {
         return !_ready.some(function(one:MissionVoter, index:int, all:Array) : Boolean
         {
            return one.isSelf;
         });
      }

      // From the screen's foot to where what stands over the card begins; 0 while it does not show.
      public function get high() : Number
      {
         return visible ? _screenHeight - _top : 0;
      }

      public function get top() : Number
      {
         return _top;
      }

      public function get wordsLeft() : Number
      {
         return (_screenWidth - WIDE) / 2;
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _screenWidth = screenWidth;
         _screenHeight = screenHeight;
         lay();
      }

      // The count at `now`; false while none runs out.
      public function tick(now:int) : Boolean
      {
         if(_of == 0 || isNaN(_until))
         {
            return false;
         }
         if(secondsLeft(now) != _left)
         {
            lay();
         }
         return _left > 0;
      }

      public function lay() : void
      {
         while(numChildren > 0)
         {
            removeChildAt(0);
         }
         visible = _of > 0 && !_covered;
         if(!visible)
         {
            return;
         }
         var left:Number = this.wordsLeft;
         var foot:Number = _screenHeight - FOOT;
         foot = addFoot(left,foot);
         // One alone counts nobody.
         if(_of > 1)
         {
            foot = addCount(left,foot - PART_GAP);
         }
         foot = addRows(left,foot - PART_GAP);
         var title:TextField = add(_title,TITLE_SIZE,MissionLetters.WHITE,left,0);
         _top = Math.round(foot - PART_GAP / 2 - title.height);
         title.y = _top;
         _ground.cover(left - GROUND_SIDE,_top - GROUND_ABOVE,WIDE + 2 * GROUND_SIDE,
            _screenHeight - FOOT - _top + GROUND_ABOVE + GROUND_BELOW);
         addChildAt(_ground,0);
      }

      private function tell(ready:Array, of:int, title:String, until:Number) : void
      {
         _ready = ready;
         _of = of;
         _title = title;
         _until = until;
         lay();
      }

      private function secondsLeft(now:int) : int
      {
         return Math.max(0,Math.ceil((_until - now) / 1000));
      }

      // The key with what it does, or the seconds of the count; where its top is.
      private function addFoot(left:Number, foot:Number) : Number
      {
         if(!isNaN(_until))
         {
            _left = secondsLeft(MissionNow.ms());
            var starts:TextField = add(MissionLetters.filled(LocalizationData.getName("st_srp_hud_ready_starts"),
               String(_left)),TITLE_SIZE,MissionLetters.WHITE,left,0);
            starts.y = Math.round(foot - starts.height);
            return starts.y;
         }
         if(this.pressed)
         {
            return addKey("st_srp_hud_ready_press",KEY_SIZE,MissionLetters.WHITE,left,foot).y;
         }
         var waiting:TextField = add(LocalizationData.getName("st_srp_hud_ready_waiting"),KEY_SIZE,MissionLetters.WHITE,left,0);
         waiting.y = Math.round(foot - waiting.height);
         // the key to cancel stands on the line of the larger letters beside it
         addKey("st_srp_hud_ready_take_back",CANCEL_SIZE,MissionLetters.GREY,left + waiting.width + CANCEL_GAP,foot - 3);
         return waiting.y;
      }

      // The use key on its cap from `left` on, and behind it what it does; the key's text.
      private function addKey(does:String, size:Number, colour:uint, left:Number, foot:Number) : TextField
      {
         var key:TextField = add(LocalizationData.getName("st_srp_hud_talk_use"),size,colour,left + KEY_SIDE,0);
         key.y = Math.round(foot - key.height);
         var cap:Shape = new Shape();
         cap.graphics.beginFill(KEY_GROUND,KEY_ALPHA);
         cap.graphics.drawRect(Math.round(left),key.y + 1,Math.round(key.width) + 2 * KEY_SIDE,Math.round(key.height) - 1);
         cap.graphics.endFill();
         addChildAt(cap,getChildIndex(key));
         add(LocalizationData.getName(does),size,colour,left + key.width + 2 * KEY_SIDE + KEY_GAP,key.y);
         return key;
      }

      // How many are ready, and behind that who: a mate in the squad's green, the player himself in white.
      private function addCount(left:Number, foot:Number) : Number
      {
         var count:TextField = add(MissionLetters.filledBoth(LocalizationData.getName("st_srp_hud_ready_count"),
            String(_ready.length),String(_of)),COUNT_SIZE,MissionLetters.SOFT,left,0);
         count.y = Math.round(foot - count.height);
         var x:Number = left + count.width + NAME_GAP;
         for each(var one:MissionVoter in _ready)
         {
            var name:TextField = add(_nameOf(one.place),COUNT_SIZE,one.isSelf ? MissionLetters.WHITE : MissionLetters.MATE,x,count.y);
            x += name.width + NAME_GAP;
         }
         return count.y;
      }

      private function addRows(left:Number, foot:Number) : Number
      {
         var rows:Array = _rows.whole;
         var top:Number = Math.round(foot - rows.length * ROW);
         var widest:Number = 0;
         for(var i:int = 0; i < rows.length; i++)
         {
            var word:TextField = add(rows[i].word,WORD_SIZE,MissionLetters.GREY,left,top + i * ROW + WORD_LOWER);
            widest = Math.max(widest,word.width);
         }
         for(i = 0; i < rows.length; i++)
         {
            add(rows[i].text,ROW_SIZE,MissionLetters.WHITE,left + widest + ROW_GAP,top + i * ROW);
         }
         return top;
      }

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
