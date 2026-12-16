package survarium.controls
{
   import flash.display.Graphics;
   import flash.display.Shape;
   import flash.geom.Rectangle;

   // The five ranks beyond the original cap. Draw in a 36-unit box
   // centred on the stock level ring. A Shape leaves its hit area alone.
   public final class LevelInsignia extends Shape
   {
      private static const METALS:Array = [0xD79967,0xBDD2DC,0xEAC168,0x86DFCB,0xFFE6A2];
      private static const SIGNS:Array = [
         // North, twin peaks, wings, lightning and a five-point star.
         [0,-12,8,6,0,2,-8,6],
         [-12,5,-4,-9,0,-2,4,-9,12,5,7,5,4,-1,0,6,-4,-1,-7,5],
         [-12,-6,-4,-4,0,-9,4,-4,12,-6,9,0,4,1,0,7,-4,1,-9,0],
         [1,-11,8,-11,2,-4,8,-4,-4,8,-1,0,-7,0],
         [0,-12,3,-5,11,-5,5,0,7,7,0,3,-7,7,-5,0,-11,-5,-3,-5]
      ];

      public function LevelInsignia(ring:Rectangle)
      {
         x = ring.x + ring.width / 2;
         y = ring.y + ring.height / 2;
         scaleX = scaleY = Math.min(ring.width,ring.height) / 36;
      }

      public function show(level:uint) : Boolean
      {
         var g:Graphics = graphics;
         g.clear();
         visible = level >= 101 && level <= 105;
         if(!visible) return false;
         var rank:int = level - 101;
         var metal:uint = METALS[rank];
         g.lineStyle(1.5,metal);
         g.beginFill(0x171F25);
         g.drawCircle(0,0,17);
         g.endFill();
         g.lineStyle();
         var mark:Array = SIGNS[rank];
         g.beginFill(metal);
         g.moveTo(mark[0],mark[1]);
         for(var i:int = 2; i < mark.length; i += 2) g.lineTo(mark[i],mark[i + 1]);
         g.lineTo(mark[0],mark[1]);
         g.endFill();
         // A second cue for the tier at small sizes and without colour.
         g.beginFill(0xFFF2CE);
         for(i = 0; i <= rank; ++i) g.drawRect(4 * i - 2 * rank - 1.25,9,2.5,2.5);
         g.endFill();
         return true;
      }
   }
}
