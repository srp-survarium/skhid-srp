package survarium.controls
{
   import flash.display.DisplayObject;
   import flash.display.Sprite;
   import flash.geom.Point;

   // A mode's row under Team Deathmatch's bars (Research's units, Artifact Hunt's artefact): centred
   // under them on the live viewport (followIndicator), the countdowns placed under its visible
   // content (ResearchCountdownLayout, contentBottom).
   public class TopRow extends Sprite
   {
      // The x centreIndicator last gave the indicator and what it read back then (NaN none yet):
      // the same x on an indicator nothing else moved since is not written again (#3629). The
      // layout moves it too (a mode without the row centres it), so it is read back.
      private static var _centredTo:Number = NaN;

      private static var _centredAt:Number = NaN;

      public function TopRow()
      {
         super();
         mouseEnabled = false;
         mouseChildren = false;
      }

      public function followIndicator(indicator:DisplayObject, centre:Number, top:Number) : void
      {
         if(stage == null || parent == null || indicator.parent == null)
         {
            return;
         }
         centreIndicator(indicator,centre);
         var anchor:Point = parent.globalToLocal(indicator.localToGlobal(new Point(centre,top)));
         // whole pixels, read back as written
         if(x != Math.round(anchor.x))
         {
            x = Math.round(anchor.x);
         }
         if(y != Math.round(anchor.y))
         {
            y = Math.round(anchor.y);
         }
      }

      public static function centreIndicator(indicator:DisplayObject, centre:Number) : void
      {
         var middle:Point = indicator.parent.globalToLocal(new Point(indicator.stage.stageWidth / 2,0));
         var to:Number = middle.x - centre * indicator.scaleX;
         if(to == _centredTo && indicator.x == _centredAt)
         {
            return;
         }
         indicator.x = to;
         _centredTo = to;
         _centredAt = indicator.x;
      }

      // The bottom of what shows, in the row's own space (DisplayObject.getBounds counts hidden
      // children too).
      public function get contentBottom() : Number
      {
         return 0;
      }
   }
}
