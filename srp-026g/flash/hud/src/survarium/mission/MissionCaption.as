package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;

   // Where captions stand, low in the middle: a speaker's name and his words. One at a time: a newer
   // one replaces the one before it.
   public class MissionCaption extends Sprite
   {
      private static const WORDS_SIZE:Number = 33;
      // The name's field reaches so far into the words' (their margins).
      private static const OVERLAP:Number = 5;

      // The words' foot over the screen's; over the open chat's lines while one types.
      private static const FOOT:Number = 118;
      private static const FOOT_OVER_CHAT:Number = 284;

      private static const WIDEST:Number = 760;
      private static const SHARE_OF_SCREEN:Number = 0.8;

      private static const GROUND_SIDE:Number = 200;
      private static const GROUND_ABOVE:Number = 24;
      private static const GROUND_BELOW:Number = 22;
      private static const GROUND_ALPHA:Number = 0.72;

      private var _ground:MissionShade = new MissionShade();
      private var _speaker:MissionSpeaker;
      private var _words:TextField;
      private var _span:MissionSpan = MissionSpan.OVER;
      // How strongly it shows now: written again only when that changes.
      private var _strength:Number = 0;
      private var _overChat:Boolean = false;
      private var _screenWidth:Number = 0;
      private var _screenHeight:Number = 0;
      // What else stands where the captions do has its top here, and the caption stands over it; NaN: nothing.
      private var _floor:Number = NaN;

      public function MissionCaption(letters:MissionLetters)
      {
         _speaker = new MissionSpeaker(letters);
         _words = letters.field(WORDS_SIZE,MissionLetters.WHITE);
         _ground.alpha = GROUND_ALPHA;
         visible = false;
         addChild(_ground);
         addChild(_speaker);
         addChild(_words);
      }

      // `way`: how his words reach the player (MissionSpeaker.WAYS).
      public function say(name:String, way:String, words:String, ms:int, now:int) : void
      {
         _speaker.show(name,way);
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
         return _screenHeight - (_overChat ? FOOT_OVER_CHAT : FOOT);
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

      public function set overChat(value:Boolean) : void
      {
         _overChat = value;
         lay();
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

      // The frame at `now`; false once the caption is gone.
      public function draw(now:int) : Boolean
      {
         var strength:Number = _span.strength(now);
         if(strength != _strength)
         {
            _strength = strength;
            alpha = strength;
            visible = strength > 0;
         }
         return strength > 0;
      }

      private function lay() : void
      {
         var foot:Number = this.foot;
         MissionLetters.fill(_words,_words.text,Math.min(WIDEST,_screenWidth * SHARE_OF_SCREEN));
         MissionLetters.balance(_words);
         MissionLetters.centre(_words,_screenWidth / 2);
         _words.y = Math.round(foot - _words.height);
         _speaker.x = Math.round(_screenWidth / 2);
         _speaker.y = Math.round(_words.y - _speaker.lineHeight + OVERLAP);
         _ground.cover((_screenWidth - _words.textWidth) / 2 - GROUND_SIDE,_speaker.y - GROUND_ABOVE,
            _words.textWidth + 2 * GROUND_SIDE,foot - _speaker.y + GROUND_ABOVE + GROUND_BELOW);
      }
   }
}
