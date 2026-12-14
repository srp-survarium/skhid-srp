package
{
   import flash.display.MovieClip;
   
   public dynamic class ArtifactStatusIndicator extends MovieClip
   {
      
      public var mask_:MovieClip;
      
      public function ArtifactStatusIndicator()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      public function set_progress(param1:int) : *
      {
         trace("SP:radial",param1,param1 * 239 / 100,this.mask_.totalFrames);
         if(param1 == 0)
         {
            this.mask_.gotoAndStop(239);
         }
         else
         {
            this.mask_.gotoAndStop(239 - param1 * 239 / 100);
         }
      }
      
      internal function frame1() : *
      {
         stop();
      }
   }
}

