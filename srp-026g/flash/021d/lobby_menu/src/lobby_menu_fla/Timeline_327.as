package lobby_menu_fla
{
   import flash.display.MovieClip;
   
   public dynamic class Timeline_327 extends MovieClip
   {
      
      public var mask_mc:MovieClip;
      
      public function Timeline_327()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      internal function frame1() : *
      {
         this.mask = this.mask_mc;
      }
   }
}

