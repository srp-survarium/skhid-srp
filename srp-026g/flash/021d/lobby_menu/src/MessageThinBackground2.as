package
{
   import flash.display.MovieClip;
   
   public dynamic class MessageThinBackground2 extends MovieClip
   {
      
      public function MessageThinBackground2()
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

