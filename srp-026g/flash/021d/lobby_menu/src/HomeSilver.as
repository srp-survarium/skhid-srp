package
{
   import flash.display.MovieClip;

   public dynamic class HomeSilver extends MovieClip
   {

      public function HomeSilver()
      {
         super();
         addFrameScript(0,this.frame1);
      }

      internal function frame1() : *
      {
         stop();
      }
   }
}
