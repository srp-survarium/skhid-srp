package
{
   import flash.display.MovieClip;
   import flash.geom.Rectangle;

   public dynamic class PortraitBackground extends MovieClip
   {

      public function PortraitBackground()
      {
         super();
         addFrameScript(0,this.frame1);
      }

      internal function frame1() : *
      {
         stop();
         if(height >= 110) scale9Grid = new Rectangle(9,40,208,156);
      }
   }
}
