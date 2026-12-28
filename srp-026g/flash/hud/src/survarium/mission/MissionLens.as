package survarium.mission
{
   import flash.display.Bitmap;
   import flash.display.BitmapData;
   import flash.display.Shape;
   import flash.display.Sprite;
   import flash.geom.Point;

   // The brief's small map: a round piece of the match's map over one place, with the pin on it.
   public class MissionLens extends Sprite
   {
      public static const RADIUS:Number = 100;
      // From its middle to its rim, on the ground.
      private static const METRES:Number = 40;
      private static const GROUND:uint = 0x1C2124;
      private static const RIM:uint = 0x3D4749;
      private static const RIM_WIDE:Number = 5;
      private static const LINE:uint = 0xB6BDBA;
      private static const PIN_SIZE:Number = 1.4;

      // The map's picture, the place on it in its pixels, and its pixels a metre.
      public function MissionLens(map:BitmapData, place:Point, scaleX:Number, scaleY:Number)
      {
         graphics.beginFill(GROUND);
         graphics.drawCircle(0,0,RADIUS);
         graphics.endFill();
         var picture:Bitmap = new Bitmap(map,"auto",true);
         picture.scaleX = RADIUS / (METRES * scaleX);
         picture.scaleY = RADIUS / (METRES * scaleY);
         picture.x = -place.x * picture.scaleX;
         picture.y = -place.y * picture.scaleY;
         addChild(picture);
         var round:Shape = new Shape();
         round.graphics.beginFill(0xFFFFFF);
         round.graphics.drawCircle(0,0,RADIUS);
         round.graphics.endFill();
         addChild(round);
         picture.mask = round;
         var rim:Shape = new Shape();
         rim.graphics.lineStyle(RIM_WIDE,RIM);
         rim.graphics.drawCircle(0,0,RADIUS);
         rim.graphics.lineStyle(1,LINE,0.6);
         rim.graphics.drawCircle(0,0,RADIUS - RIM_WIDE / 2);
         addChild(rim);
         var pin:MissionMapPin = new MissionMapPin();
         pin.scaleX = pin.scaleY = PIN_SIZE;
         addChild(pin);
      }
   }
}
