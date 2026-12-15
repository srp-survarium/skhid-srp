package
{
   import flash.display.MovieClip;
   
   public dynamic class MessageSmallBackground extends MovieClip
   {
      
      public function MessageSmallBackground()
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

