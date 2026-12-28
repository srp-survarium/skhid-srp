package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;

   // Where captions stand, low in the middle: a speaker's name and his words. One at a time: a newer
   // one replaces the one before it. In a short scene they stand in its lower bar, which is their ground.
   public class MissionCaption extends Sprite
   {
      private static const WORDS_SIZE:Number = 33;
      // A low voice's words are smaller.
      private static const LOW_WORDS_SIZE:Number = 0.82 * WORDS_SIZE;
      // The name's field reaches so far into the words' (their margins).
      private static const OVERLAP:Number = 5;
      // In a scene's bar the name is a little smaller and stands closer to the words.
      private static const BAR_SPEAKER:Number = 22;
      private static const BAR_OVERLAP:Number = 7;

      // The words' foot over the screen's; over the open chat's lines while one types.
      private static const FOOT:Number = 118;
      private static const FOOT_OVER_CHAT:Number = 284;

      private static const WIDEST:Number = 760;
      private static const SHARE_OF_SCREEN:Number = 0.8;

      private static const GROUND_SIDE:Number = 200;
      private static const GROUND_ABOVE:Number = 24;
      private static const GROUND_BELOW:Number = 22;
      private static const GROUND_ALPHA:Number = 0.72;
      // How long it takes to come down once the chat needs no room any more.
      private static const SLIDE_MS:Number = 250;

      private var _ground:MissionShade = new MissionShade();
      private var _speaker:MissionSpeaker;
      // The words that show: `_loud`, or `_low` for one who speaks in a low voice.
      private var _words:TextField;
      private var _loud:TextField;
      private var _low:TextField;
      private var _span:MissionSpan = MissionSpan.OVER;
      // How strongly it shows now: written again only when that changes.
      private var _strength:Number = 0;
      private var _overChat:Boolean = false;
      // How far up to the chat's room it stands: 1 there, 0 at its own place, between while it comes down.
      private var _raised:Number = 0;
      // Since when it comes down; NaN: not yet.
      private var _lowering:Number = NaN;
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;
      // What else stands where the captions do has its top here, and the caption stands over it; NaN: nothing.
      private var _floor:Number = NaN;
      // The height of the scene's bar the caption stands in; NaN: it stands over the match.
      private var _bar:Number = NaN;
      // In a scene's bar: between where the caption has its room.
      private var _left:Number = NaN;
      private var _right:Number = NaN;

      // `inBar`: the caption of a short scene's lower bar, whose height `bar` then says.
      public function MissionCaption(letters:MissionLetters, inBar:Boolean = false)
      {
         _speaker = new MissionSpeaker(letters,inBar ? BAR_SPEAKER : MissionSpeaker.SIZE);
         _loud = letters.field(WORDS_SIZE,MissionLetters.WHITE);
         _low = letters.field(LOW_WORDS_SIZE,MissionLetters.WHITE);
         _low.visible = false;
         _words = _loud;
         _ground.alpha = GROUND_ALPHA;
         visible = false;
         addChild(_ground);
         addChild(_speaker);
         addChild(_loud);
         addChild(_low);
      }

      // `way`: how his words reach the player (MissionSpeaker.WAYS).
      public function say(name:String, way:String, words:String, ms:int, now:int) : void
      {
         // one that begins with nothing to clear begins at its own place
         if(!visible && !_overChat)
         {
            _raised = 0;
         }
         _speaker.show(name,way);
         _words.visible = false;
         _words = way == MissionSpeaker.LOW ? _low : _loud;
         _words.visible = true;
         _words.text = words;
         _span = new MissionSpan(now + ms);
         lay();
      }

      // Where what stands over the captions has its foot: over the caption that shows, else where one would.
      public function get top() : Number
      {
         return visible ? _speaker.y : foot;
      }

      // Where the captions' own foot is, whatever else stands there.
      public function get ownFoot() : Number
      {
         return Math.round(_screenHeight - FOOT - (FOOT_OVER_CHAT - FOOT) * _raised);
      }

      private function get foot() : Number
      {
         return isNaN(_floor) ? ownFoot : Math.min(ownFoot,_floor - GROUND_BELOW);
      }

      public function set floor(top:Number) : void
      {
         if(top != _floor && !(isNaN(top) && isNaN(_floor)))
         {
            _floor = top;
            lay();
         }
      }

      public function set bar(high:Number) : void
      {
         _bar = high;
         _ground.visible = false;
         lay();
      }

      public function between(left:Number, right:Number) : void
      {
         _left = left;
         _right = right;
         lay();
      }

      // Whether the chat needs the room under the captions: up at once, down by a short slide.
      public function set overChat(value:Boolean) : void
      {
         if(value == _overChat)
         {
            return;
         }
         _overChat = value;
         _lowering = NaN;
         if(value)
         {
            _raised = 1;
            lay();
         }
      }

      public function place(screenWidth:Number, screenHeight:Number) : void
      {
         _screenWidth = screenWidth;
         _screenHeight = screenHeight;
         lay();
      }

      public function clear() : void
      {
         _span = MissionSpan.OVER;
      }

      // The frame at `now`; false once the caption is gone and has nowhere left to come down to.
      public function draw(now:int) : Boolean
      {
         var strength:Number = _span.strength(now);
         if(strength != _strength)
         {
            _strength = strength;
            alpha = strength;
            visible = strength > 0;
         }
         var comesDown:Boolean = !_overChat && _raised > 0;
         if(comesDown)
         {
            if(isNaN(_lowering))
            {
               _lowering = now;
            }
            _raised = Math.max(0,1 - (now - _lowering) / SLIDE_MS);
            lay();
         }
         return strength > 0 || comesDown;
      }

      private function lay() : void
      {
         var widest:Number = Math.min(WIDEST,_screenWidth * SHARE_OF_SCREEN);
         var hasRoom:Boolean = !isNaN(_left);
         MissionLetters.fill(_words,_words.text,hasRoom ? Math.min(widest,_right - _left) : widest);
         MissionLetters.balance(_words);
         var middle:Number = _screenWidth / 2;
         if(hasRoom)
         {
            var half:Number = Math.max(_words.width,_speaker.width) / 2;
            middle = Math.max(_left + half,Math.min(middle,_right - half));
         }
         MissionLetters.centre(_words,middle);
         _speaker.x = Math.round(middle);
         if(!isNaN(_bar))
         {
            layInBar();
            return;
         }
         var foot:Number = this.foot;
         _words.y = Math.round(foot - _words.height);
         _speaker.y = Math.round(_words.y - _speaker.lineHeight + OVERLAP);
         _ground.cover((_screenWidth - _words.textWidth) / 2 - GROUND_SIDE,_speaker.y - GROUND_ABOVE,
            _words.textWidth + 2 * GROUND_SIDE,foot - _speaker.y + GROUND_ABOVE + GROUND_BELOW);
      }

      // Name and words in the middle of the bar, a little over it.
      private function layInBar() : void
      {
         var toWords:Number = _speaker.lineHeight - BAR_OVERLAP;
         var top:Number = _screenHeight - _bar + Math.max(3,(_bar - toWords - _words.height) / 2 - 2);
         _speaker.y = Math.round(top);
         _words.y = Math.round(top + toWords);
      }
   }
}
