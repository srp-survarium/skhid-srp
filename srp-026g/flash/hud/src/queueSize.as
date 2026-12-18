package
{
   import flash.display.MovieClip;
   import flash.display.Shape;
   
   public dynamic class queueSize extends MovieClip
   {
      
      // Frames 2, 3 and 4 share one three-round drawing. Leave the
      // backdrop and all other frames in the original timeline.
      private var pair:Shape;

      public function queueSize()
      {
         super();
         addFrameScript(0,normal,1,duplet,2,normal,3,normal,4,normal);
      }
      
      private function duplet() : void
      {
         stop();
         if(!pair)
         {
            pair = new Shape();
            pair.graphics.lineStyle(0.7,0xFFFFFF);
            pair.graphics.drawCircle(6,8,2.65);
            pair.graphics.lineStyle();
            pair.graphics.beginFill(0xFFFFFF);
            pair.graphics.drawCircle(10,8,3);
            pair.graphics.endFill();
         }
         getChildAt(1).visible = false;
         addChild(pair);
      }

      private function normal() : void
      {
         stop();
         if(pair && pair.parent == this)
         {
            removeChild(pair);
            getChildAt(1).visible = true;
         }
      }
   }
}

