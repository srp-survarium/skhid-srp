package survarium.mission
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.PixelSnapping;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.geom.Matrix;

   // The soft dark ground of a text on the match screen: fine scan lines that fade on every side, the
   // mark of the chosen kit (HUDProfileSelector) in dark.
   public class MissionShade extends Sprite
   {
      private static const TOP:BitmapData = new MissionShadeTop();
      private static const MIDDLE:BitmapData = new MissionShadeMiddle();
      private static const BOTTOM:BitmapData = new MissionShadeBottom();

      // The scan lines repeat every so many units: the ground starts and ends with a whole one.
      private static const LINES:int = 4;
      // The highest upper and lower edge.
      private static const EDGE:int = 60;

      private var _top:Bitmap = new Bitmap(TOP,PixelSnapping.NEVER,true);
      private var _middle:Shape = new Shape();
      private var _bottom:Bitmap = new Bitmap(BOTTOM,PixelSnapping.NEVER,true);

      public function MissionShade()
      {
         addChild(_top);
         addChild(_middle);
         addChild(_bottom);
      }

      public function cover(left:Number, top:Number, wide:Number, high:Number) : void
      {
         var from:Number = Math.round(top / LINES) * LINES;
         var whole:Number = Math.round(high / LINES) * LINES;
         var edge:Number = Math.min(EDGE,int(whole / 2 / LINES) * LINES);
         x = left;
         y = from;
         _top.width = _bottom.width = wide;
         _top.height = _bottom.height = edge;
         _bottom.y = whole - edge;
         _middle.y = edge;
         _middle.graphics.clear();
         _middle.graphics.beginBitmapFill(MIDDLE,new Matrix(wide / MIDDLE.width,0,0,1),true,true);
         _middle.graphics.drawRect(0,0,wide,whole - 2 * edge);
         _middle.graphics.endFill();
      }
   }
}
