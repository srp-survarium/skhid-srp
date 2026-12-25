package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;

   // The top of the screen, in the middle: the goal's line for its first seconds, and one small line under
   // it or alone in its place. That is a hint while it is told, or what is wrong with a thing with lives for
   // as long as it is; a man at work at the thing goes before a hint.
   public class MissionGoal extends Sprite
   {
      private static const SHOWN_MS:int = 8000;

      private static const TOP:Number = 58;
      private static const GOAL_SIZE:Number = 32;
      private static const HINT_SIZE:Number = 23;
      // The small line while a man works at a thing: something can still be done.
      private static const URGENT:uint = 0xFF7A82;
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
      private var _small:TextField;
      private var _goalSpan:MissionSpan = MissionSpan.OVER;
      private var _hintSpan:MissionSpan = MissionSpan.OVER;
      // How strongly each shows now: written again only when that changes.
      private var _goalStrength:Number = 0;
      private var _smallStrength:Number = 0;
      // The hint that was told, the thing's line ("" for none), and the one of them that the small line says.
      private var _hint:String = "";
      private var _thing:String = "";
      private var _urgent:Boolean = false;
      private var _said:String = "";
      private var _saidUrgent:Boolean = false;
      private var _screen:Number = 0;
      // The goal's line, and what stands in its place for as long as it is told ("" for nothing).
      private var _line:String = "";
      private var _awaited:String = "";
      // Tab's page says the goal itself: while it is up the goal's line is away, its time running on.
      private var _covered:Boolean = false;

      public function MissionGoal(letters:MissionLetters)
      {
         _goal = letters.field(GOAL_SIZE,MissionLetters.WHITE);
         _small = letters.field(HINT_SIZE,MissionLetters.SOFT);
         visible = _goal.visible = _small.visible = false;
         addChild(_ground);
         addChild(_goal);
         addChild(_small);
      }

      // An empty text: there is no goal now.
      public function setGoal(text:String, now:int) : void
      {
         _line = text;
         _goalSpan = new MissionSpan(now + SHOWN_MS);
         lay();
      }

      // While it is not "", it stands in the goal's place at full strength.
      public function set awaited(text:String) : void
      {
         _awaited = text;
         lay();
      }

      public function setHint(text:String, ms:int, now:int) : void
      {
         _hint = text;
         _hintSpan = new MissionSpan(now + ms);
      }

      public function setThing(text:String, urgent:Boolean) : void
      {
         _thing = text;
         _urgent = urgent;
      }

      public function set covered(value:Boolean) : void
      {
         _covered = value;
         show(_goalStrength,_smallStrength);
      }

      public function place(screen:Number) : void
      {
         _screen = screen;
         lay();
      }

      public function clear() : void
      {
         _line = _awaited = _hint = _thing = "";
         _urgent = false;
         _goalSpan = _hintSpan = MissionSpan.OVER;
      }

      // The frame at `now`; false once nothing of it runs out any more.
      public function draw(now:int) : Boolean
      {
         var goal:Number = _awaited.length > 0 ? 1 : _line.length == 0 ? 0 : _goalSpan.strength(now);
         var hint:Number = _hintSpan.strength(now);
         var ofThing:Boolean = _thing.length > 0 && (_urgent || hint == 0);
         var said:String = ofThing ? _thing : hint > 0 ? _hint : "";
         var urgent:Boolean = ofThing && _urgent;
         var small:Number = ofThing ? 1 : hint;
         if(goal != _goalStrength || small != _smallStrength || said != _said || urgent != _saidUrgent)
         {
            _said = said;
            _saidUrgent = urgent;
            show(goal,small);
            lay();
         }
         return goal > 0 || hint > 0;
      }

      private function show(goal:Number, small:Number) : void
      {
         _goalStrength = goal;
         _smallStrength = small;
         if(_covered)
         {
            goal = 0;
         }
         var laid:Boolean = _goal.visible == goal > 0 && _small.visible == small > 0;
         _goal.visible = goal > 0;
         _small.visible = small > 0;
         _goal.alpha = goal;
         _small.alpha = small;
         _ground.alpha = GROUND_ALPHA * Math.max(goal,small);
         visible = goal > 0 || small > 0;
         if(!laid)
         {
            lay();
         }
      }

      private function lay() : void
      {
         var bottom:Number = TOP;
         var wide:Number = 0;
         if(_goal.visible)
         {
            MissionLetters.fill(_goal,_awaited.length > 0 ? _awaited : _line,Math.min(WIDEST,_screen - CORNERS));
            MissionLetters.centre(_goal,_screen / 2);
            _goal.y = TOP;
            wide = _goal.textWidth;
            bottom += _goal.height;
         }
         if(_small.visible)
         {
            MissionLetters.fill(_small,_said,Math.min(WIDEST,_screen - CORNERS));
            _small.textColor = _saidUrgent ? URGENT : MissionLetters.SOFT;
            MissionLetters.centre(_small,_screen / 2);
            _small.y = _goal.visible ? bottom - OVERLAP : TOP + ALONE_LOWER;
            wide = Math.max(wide,_small.textWidth);
            bottom = _small.y + _small.height;
         }
         _ground.cover((_screen - wide) / 2 - GROUND_SIDE,TOP - GROUND_ABOVE,wide + 2 * GROUND_SIDE,
            bottom - TOP + 2 * GROUND_ABOVE);
      }
   }
}
