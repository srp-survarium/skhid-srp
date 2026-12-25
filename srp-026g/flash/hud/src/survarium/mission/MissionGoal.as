package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;

   // The top of the screen, in the middle: the goal's line for its first seconds, and a hint, small under
   // it or alone in its place. A piece of news stands in the goal's place with its own small line, never over
   // Tab's page.
   public class MissionGoal extends Sprite
   {
      private static const SHOWN_MS:int = 8000;

      private static const TOP:Number = 58;
      private static const GOAL_SIZE:Number = 32;
      private static const HINT_SIZE:Number = 23;
      // A hint alone stands so much lower that its capitals begin where the goal's do.
      private static const ALONE_LOWER:Number = 3;
      // A hint under the goal: the fields' own margins overlap.
      private static const OVERLAP:Number = 2;

      // The widest line, and what the corners of the screen keep of its width.
      private static const WIDEST:Number = 900;
      private static const CORNERS:Number = 620;

      // The ground reaches past the text, and lets so much of the world through.
      private static const GROUND_SIDE:Number = 190;
      private static const GROUND_ABOVE:Number = 22;
      private static const GROUND_ALPHA:Number = 0.5;

      private var _ground:MissionShade = new MissionShade();
      private var _goal:TextField;
      private var _hint:TextField;
      private var _goalSpan:MissionSpan = MissionSpan.OVER;
      private var _hintSpan:MissionSpan = MissionSpan.OVER;
      // How strongly each shows now: written again only when that changes.
      private var _goalStrength:Number = 0;
      private var _hintStrength:Number = 0;
      private var _screen:Number = 0;
      // The goal's line, and what stands in its place for as long as it is told ("" for nothing).
      private var _line:String = "";
      private var _awaited:String = "";
      // News that stands in the line's place ("" for none), until a newer goal or hint.
      private var _notice:String = "";
      // Tab's page says the goal itself: while it is up the goal's line is away, its time running on.
      private var _covered:Boolean = false;

      public function MissionGoal(letters:MissionLetters)
      {
         _goal = letters.field(GOAL_SIZE,MissionLetters.WHITE);
         _hint = letters.field(HINT_SIZE,MissionLetters.SOFT);
         visible = _goal.visible = _hint.visible = false;
         addChild(_ground);
         addChild(_goal);
         addChild(_hint);
      }

      // An empty text: there is no goal now.
      public function setGoal(text:String, now:int) : void
      {
         _line = text;
         endNotice();
         _goalSpan = new MissionSpan(now + SHOWN_MS);
         lay();
      }

      // While it is not "", it stands in the goal's place at full strength.
      public function set awaited(text:String) : void
      {
         _awaited = text;
         lay();
      }

      public function setNotice(text:String, small:String, ms:int, now:int) : void
      {
         if(_covered)
         {
            return;
         }
         _notice = text;
         _hint.text = small;
         _goalSpan = _hintSpan = new MissionSpan(now + ms);
         lay();
      }

      // The goal told before the news is not shown again after it.
      private function endNotice() : void
      {
         if(_notice.length > 0)
         {
            _notice = _hint.text = "";
            _goalSpan = _hintSpan = MissionSpan.OVER;
         }
      }

      public function setHint(text:String, ms:int, now:int) : void
      {
         endNotice();
         _hint.text = text;
         _hintSpan = new MissionSpan(now + ms);
         lay();
      }

      public function set covered(value:Boolean) : void
      {
         _covered = value;
         // Of the news only its small line would be left, and whoever opens Tab has its subject before him.
         if(value && _notice.length > 0)
         {
            endNotice();
            _goalStrength = _hintStrength = 0;
         }
         show(_goalStrength,_hintStrength);
      }

      public function place(screen:Number) : void
      {
         _screen = screen;
         lay();
      }

      public function clear() : void
      {
         _line = _notice = _awaited = _hint.text = "";
         _goalSpan = _hintSpan = MissionSpan.OVER;
      }

      // The frame at `now`; false once nothing of it runs out any more.
      public function draw(now:int) : Boolean
      {
         var goal:Number = _awaited.length > 0 ? 1 : this.said.length == 0 ? 0 : _goalSpan.strength(now);
         var hint:Number = _hintSpan.strength(now);
         if(goal != _goalStrength || hint != _hintStrength)
         {
            show(goal,hint);
         }
         return goal > 0 || hint > 0;
      }

      private function show(goal:Number, hint:Number) : void
      {
         _goalStrength = goal;
         _hintStrength = hint;
         if(_covered)
         {
            goal = 0;
         }
         var laid:Boolean = _goal.visible == goal > 0 && _hint.visible == hint > 0;
         _goal.visible = goal > 0;
         _hint.visible = hint > 0;
         _goal.alpha = goal;
         _hint.alpha = hint;
         _ground.alpha = GROUND_ALPHA * Math.max(goal,hint);
         visible = goal > 0 || hint > 0;
         if(!laid)
         {
            lay();
         }
      }

      // The line in the goal's place while the squad waits for nobody.
      private function get said() : String
      {
         return _notice.length > 0 ? _notice : _line;
      }

      private function lay() : void
      {
         var bottom:Number = TOP;
         var wide:Number = 0;
         if(_goal.visible)
         {
            MissionLetters.fill(_goal,_awaited.length > 0 ? _awaited : this.said,Math.min(WIDEST,_screen - CORNERS));
            MissionLetters.centre(_goal,_screen / 2);
            _goal.y = TOP;
            wide = _goal.textWidth;
            bottom += _goal.height;
         }
         if(_hint.visible)
         {
            MissionLetters.fill(_hint,_hint.text,Math.min(WIDEST,_screen - CORNERS));
            MissionLetters.centre(_hint,_screen / 2);
            _hint.y = _goal.visible ? bottom - OVERLAP : TOP + ALONE_LOWER;
            wide = Math.max(wide,_hint.textWidth);
            bottom = _hint.y + _hint.height;
         }
         _ground.cover((_screen - wide) / 2 - GROUND_SIDE,TOP - GROUND_ABOVE,wide + 2 * GROUND_SIDE,
            bottom - TOP + 2 * GROUND_ABOVE);
      }
   }
}
