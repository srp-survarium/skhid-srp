package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.controls.ResearchUnits;
   import survarium.modes.ArtefactHuntLook;

   // The clock of the present goal where the match clock stands, in its letters, alone in the middle:
   // counting down, or grey while it does not run.
   public class MissionClock extends Sprite
   {
      private static const SIZE:Number = 30;
      private static const TOP:Number = 20;
      private static const STANDING_COLOUR:uint = 0xB6BDBA;

      private var _text:TextField;
      private var _end:Number = Number.NEGATIVE_INFINITY;
      // What it is stopped with; NaN while it is not.
      private var _held:Number = NaN;
      private var _colour:uint;
      private var _screen:Number = 0;

      // `source`: the match clock's label.
      public function MissionClock(source:TextField)
      {
         _text = ArtefactHuntLook.text(source,SIZE);
         _text.visible = true;
         _text.y = TOP;
         _colour = _text.textColor;
         visible = false;
         addChild(_text);
      }

      // Counts down from `ms` at `now`.
      public function run(ms:int, now:int) : void
      {
         _end = now + ms;
         _held = NaN;
         _text.textColor = _colour;
         visible = true;
      }

      // Stands at `ms`.
      public function hold(ms:int) : void
      {
         _end = Number.NEGATIVE_INFINITY;
         _held = ms;
         _text.textColor = STANDING_COLOUR;
         visible = true;
      }

      public function stop() : void
      {
         _end = Number.NEGATIVE_INFINITY;
         _held = NaN;
         visible = false;
      }

      public function place(screen:Number) : void
      {
         _screen = screen;
         centre();
      }

      // The frame at `now`; false once nothing of it runs any more: it is stopped, or at 0, where it stays.
      public function draw(now:int) : Boolean
      {
         var shown:String = ResearchUnits.timeText(isNaN(_held) ? Math.max(0,_end - now) : _held);
         if(visible && _text.text != shown)
         {
            _text.text = shown;
            centre();
         }
         return _end > now;
      }

      private function centre() : void
      {
         _text.x = Math.round((_screen - _text.width) / 2);
      }
   }
}
