package lobby_menu_fla
{
   import flash.display.MovieClip;
   
   public dynamic class mc_perk_render_358 extends MovieClip
   {
      
      public var perk_1_slot:BranchPerkMasked;
      
      public var dummy1:MovieClip;
      
      public var _back:MovieClip;
      
      public var dummy2:MovieClip;
      
      public var perk_2_slot:BranchPerkMasked2;
      
      public function mc_perk_render_358()
      {
         super();
         addFrameScript(0,this.frame1);
      }
      
      internal function frame1() : *
      {
         stop();
         this._back.mouseEnabled = false;
      }
   }
}

