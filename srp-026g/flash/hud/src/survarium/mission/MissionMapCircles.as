package survarium.mission
{
   import flash.display.Shape;

   // The circles on a map's ground, which the map moves and clips: yellow, and faint inside.
   public class MissionMapCircles extends Shape
   {
      private static const YELLOW:uint = 0xF1E545;
      private static const LINE:Number = 2;
      private static const INSIDE:Number = 0.16;

      private var _circles:Array = [];

      public function get circles() : Array
      {
         return _circles;
      }

      // The circles (MissionCircle) by the ground's scale, in pixels a metre, and where its corner is.
      public function draw(circles:Array, scaleX:Number, scaleY:Number, left:Number, top:Number) : void
      {
         _circles = circles;
         graphics.clear();
         for each(var circle:MissionCircle in circles)
         {
            graphics.lineStyle(LINE,YELLOW);
            graphics.beginFill(YELLOW,INSIDE);
            graphics.drawEllipse((circle.x - circle.radius) * scaleX - left,(-circle.z - circle.radius) * scaleY - top,
               circle.radius * 2 * scaleX,circle.radius * 2 * scaleY);
            graphics.endFill();
         }
      }
   }
}
