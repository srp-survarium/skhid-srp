package survarium.mission
{
   import flash.display.BitmapData;
   import flash.display.Shape;
   import flash.geom.Matrix;

   // The dark ground of a talk and of Tab's page: the Tab list's own hatching, evenly dark, with soft
   // sides and a thin edge above and below. Its middle is at x 0, its upper edge at y 0.
   public class MissionGround extends Shape
   {
      private static const EDGE:BitmapData = new MissionGroundTop();
      private static const BODY:BitmapData = new MissionGroundBody();

      public static const EDGE_HIGH:int = EDGE.height;
      // The least width: the bitmaps'. A wider ground is wider by whole repeats of the hatching (16).
      public static const NARROWEST:int = BODY.width;

      public function MissionGround(wide:int, high:int)
      {
         strip(EDGE,new Matrix(),wide,0,EDGE_HIGH);
         strip(BODY,new Matrix(1,0,0,1,0,EDGE_HIGH),wide,EDGE_HIGH,high - 2 * EDGE_HIGH);
         strip(EDGE,new Matrix(1,0,0,-1,0,high),wide,high - EDGE_HIGH,EDGE_HIGH);
      }

      // `bitmap` over the whole width: the left half from its left end on, the right half up to its right
      // end, so that the soft sides keep their width.
      private function strip(bitmap:BitmapData, at:Matrix, wide:int, top:int, high:int) : void
      {
         at.tx = -wide / 2;
         fill(bitmap,at,-wide / 2,wide / 2,top,high);
         at.tx = wide / 2 - bitmap.width;
         fill(bitmap,at,0,wide / 2,top,high);
      }

      private function fill(bitmap:BitmapData, at:Matrix, left:int, wide:int, top:int, high:int) : void
      {
         graphics.beginBitmapFill(bitmap,at,bitmap == BODY,true);
         graphics.drawRect(left,top,wide,high);
         graphics.endFill();
      }
   }
}
