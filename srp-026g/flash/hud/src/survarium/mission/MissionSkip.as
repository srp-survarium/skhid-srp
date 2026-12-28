package survarium.mission
{
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFormatAlign;
   import survarium.data.LocalizationData;

   // The line to skip a short scene, at the right end of the lower bar: the use key held for a second. With
   // mates it counts who wants to; who has said so reads only the count.
   public class MissionSkip extends Sprite
   {
      private static const HOLD_MS:int = 1000;
      private static const SHOW_MS:int = 5000;
      private static const FADE_MS:int = 400;
      private static const SIZE:Number = 20;
      private static const WORDS_COLOUR:uint = 0xB6BDBA;
      private static const RIGHT:Number = 44;
      // The line's top over the middle of its bar.
      public static const TOP:Number = 15;
      public static const KEY_GROUND:uint = 0x2A302F;
      private static const KEY_HIGH:Number = 27;
      private static const KEY_SIDE:Number = 5;
      // The bar of the hold, under the line.
      private static const HELD_UNDER:Number = 36;
      private static const HELD_WIDE:Number = 180;
      private static const HELD_HIGH:Number = 3;
      // Where a line of the dictionaries with two numbers takes the key.
      private static const KEY_MARK:String = "%3$s";

      private var _letters:MissionLetters;
      private var _done:Function;
      private var _line:Sprite = new Sprite();
      private var _caps:Shape = new Shape();
      private var _bar:Shape = new Shape();
      // What the server told last; none while `_of` is 0.
      private var _wanted:int = 0;
      private var _of:int = 0;
      private var _mine:Boolean = false;
      // Since when the key is held, NaN while it is not.
      private var _since:Number = NaN;
      // Until when the hint stays shown after cutscene start or a key press, NaN when hidden.
      private var _wakeUntil:Number = NaN;
      private var _screenWidth:Number = 0;
      private var _middle:Number = 0;

      // `done` is called when the key has been held long enough.
      public function MissionSkip(letters:MissionLetters, done:Function)
      {
         _letters = letters;
         _done = done;
         addChild(_line);
         addChild(_bar);
      }

      public function get offered() : Boolean
      {
         return _of > 0;
      }

      // `wanted` of `of` players want to skip; `mine`: this one among them.
      // Where the line begins; the screen's right edge while there is none.
      public function get left() : Number
      {
         return _line.numChildren > 0 ? _line.getBounds(this).x : _screenWidth;
      }

      public function tell(wanted:int, of:int, mine:Boolean, now:int) : void
      {
         var fresh:Boolean = !this.offered && of > 0;
         _wanted = wanted;
         _of = of;
         _mine = mine;
         if(mine)
         {
            release();
         }
         if(fresh)
         {
            _wakeUntil = now + SHOW_MS;
         }
         lay();
         updateVisibility(now);
      }

      public function wake(now:int) : void
      {
         if(this.offered)
         {
            _wakeUntil = now + SHOW_MS;
            _line.alpha = 1;
            _line.visible = true;
         }
      }

      public function withdraw() : void
      {
         _of = 0;
         _wanted = 0;
         _mine = false;
         _wakeUntil = NaN;
         _line.alpha = 1;
         _line.visible = true;
         release();
         lay();
      }

      public function press(now:int) : void
      {
         wake(now);
         if(this.offered && !_mine)
         {
            _since = now;
         }
      }

      public function release() : void
      {
         _since = NaN;
         drawHeld(0);
      }

      // The frame at `now`; false while neither the hold bar nor the hint fade/timer runs.
      public function draw(now:int) : Boolean
      {
         var running:Boolean = false;
         if(!isNaN(_since))
         {
            var part:Number = (now - _since) / HOLD_MS;
            if(part < 1)
            {
               drawHeld(part);
               _wakeUntil = now + SHOW_MS;
               running = true;
            }
            else
            {
               release();
               _done();
            }
         }
         running = updateVisibility(now) || running;
         return running;
      }

      // Keeps the hint visible whenever someone started skipping or this player holds the key.
      private function updateVisibility(now:int) : Boolean
      {
         if(!this.offered)
         {
            _line.visible = false;
            return false;
         }
         if(_wanted > 0 || !isNaN(_since))
         {
            _line.visible = true;
            _line.alpha = 1;
            return false;
         }
         if(!isNaN(_wakeUntil))
         {
            var left:Number = _wakeUntil - now;
            if(left <= 0)
            {
               _wakeUntil = NaN;
               _line.alpha = 0;
               _line.visible = false;
               return false;
            }
            if(left < FADE_MS)
            {
               _line.visible = true;
               _line.alpha = left / FADE_MS;
               return true;
            }
            _line.visible = true;
            _line.alpha = 1;
            return true;
         }
         _line.visible = false;
         return false;
      }

      public function place(screenWidth:Number, middle:Number) : void
      {
         _screenWidth = screenWidth;
         _middle = middle;
         lay();
      }

      // Right to left from the line's end, so that it ends at one place in every language.
      public function lay() : void
      {
         while(_line.numChildren > 0)
         {
            _line.removeChildAt(0);
         }
         _caps.graphics.clear();
         if(!this.offered)
         {
            return;
         }
         _line.addChild(_caps);
         var words:Array = sides();
         var top:Number = Math.round(_middle - TOP);
         var at:Number = _screenWidth - RIGHT;
         if(words.length == 1)
         {
            word(words[0],at,top,WORDS_COLOUR);
            return;
         }
         if(words[1].length > 0)
         {
            at = word(words[1],at,top,WORDS_COLOUR) - 4;
         }
         var after:Number = at - 8;
         at = word(LocalizationData.getName("st_srp_hud_talk_use"),after,top,MissionLetters.WHITE);
         _caps.graphics.beginFill(KEY_GROUND);
         _caps.graphics.drawRect(Math.round(at) - KEY_SIDE,top + 1,Math.round(after - at) + 2 * KEY_SIDE,KEY_HIGH);
         _caps.graphics.endFill();
         if(words[0].length > 0)
         {
            word(words[0],at - 12,top,WORDS_COLOUR);
         }
      }

      // The line's words before and after the key; the words alone where it has no key.
      private function sides() : Array
      {
         if(_wanted == 0)
         {
            return MissionLetters.around(LocalizationData.getName("st_srp_hud_scene_skip"));
         }
         var line:String = MissionLetters.filledBoth(LocalizationData.getName(
            _mine ? "st_srp_hud_scene_skipped" : "st_srp_hud_scene_skip_vote"),String(_wanted),String(_of));
         return _mine ? [line] : line.split(KEY_MARK);
      }

      // A part of the line that ends at `end`; gives where it starts, not rounded, so that no part drifts.
      private function word(text:String, end:Number, top:Number, colour:uint) : Number
      {
         var made:TextField = _letters.field(SIZE,colour,TextFormatAlign.LEFT);
         made.text = text.replace(/^ +| +$/g,"");
         var start:Number = end - made.width;
         made.x = Math.round(start);
         made.y = top;
         _line.addChild(made);
         return start;
      }

      private function drawHeld(part:Number) : void
      {
         _bar.graphics.clear();
         if(part <= 0)
         {
            return;
         }
         var left:Number = _screenWidth - RIGHT - HELD_WIDE;
         var top:Number = Math.round(_middle - TOP) + HELD_UNDER;
         _bar.graphics.beginFill(0xFFFFFF,0.22);
         _bar.graphics.drawRect(left,top,HELD_WIDE,HELD_HIGH);
         _bar.graphics.endFill();
         _bar.graphics.beginFill(0xFFFFFF);
         _bar.graphics.drawRect(left,top,Math.round(HELD_WIDE * part),HELD_HIGH);
         _bar.graphics.endFill();
      }
   }
}
