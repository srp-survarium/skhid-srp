package survarium.mission
{
   import flash.display.Sprite;
   import flash.text.TextField;
   import survarium.controls.ResearchUnits;
   import survarium.modes.ArtefactHuntLook;

   // The clock of the present goal where the match clock stands, in its letters, alone in the middle.
   public class MissionClock extends Sprite
   {
      private static const SIZE:Number = 30;
      private static const TOP:Number = 20;

      private var _text:TextField;
      private var _end:Number = Number.NEGATIVE_INFINITY;
      private var _screen:Number = 0;

      // `source`: the match clock's label.
      public function MissionClock(source:TextField)
      {
         _text = ArtefactHuntLook.text(source,SIZE);
         _text.visible = true;
         _text.y = TOP;
         visible = false;
         addChild(_text);
      }

      // Counts down from `ms` at `now`.
      public function run(ms:int, now:int) : void
      {
         _end = now + ms;
         visible = true;
      }

      public function stop() : void
      {
         _end = Number.NEGATIVE_INFINITY;
         visible = false;
      }

      public function place(screen:Number) : void
      {
         _screen = screen;
         centre();
      }

      // The frame at `now`; false once it stands at 0, where it stays.
      public function draw(now:int) : Boolean
      {
         var shown:String = ResearchUnits.timeText(Math.max(0,_end - now));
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
