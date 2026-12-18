package survarium.controls
{
   import flash.display.Bitmap;
   import flash.geom.Rectangle;

   // The six league emblems from 0.28, in their original order.
   // A Bitmap leaves the player panel's click target alone.
   public final class LevelInsignia extends Bitmap
   {
      private static const FIRST:int = 100;
      private static const BADGE_HEIGHT:int = 28;
      private static const BADGES:Array = [
         new League028Newcomers(),new League028Survivors(),new League028Researchers(),
         new League028Veterans(),new League028Masters(),new League028Legendary()
      ];

      public function LevelInsignia(ring:Rectangle)
      {
         super(null,"never",true);
         // The ring locates the badge. Its 22 px diameter loses detail in the artwork.
         var scale:Number = BADGE_HEIGHT / BADGES[0].height;
         scaleX = scaleY = scale;
         x = ring.x + (ring.width - BADGES[0].width * scale) / 2;
         y = ring.y + (ring.height - BADGES[0].height * scale) / 2;
      }

      public function show(level:uint) : Boolean
      {
         var index:int = int(level) - FIRST;
         bitmapData = index >= 0 && index < BADGES.length ? BADGES[index] : null;
         visible = bitmapData != null;
         return visible;
      }
   }
}
