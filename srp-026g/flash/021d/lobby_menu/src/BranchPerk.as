package
{
   import survarium.char.BranchSlotPerk;
   
   public dynamic class BranchPerk extends BranchSlotPerk
   {
      
      public function BranchPerk()
      {
         super();
         addFrameScript(0,this.frame1,8,this.frame9,18,this.frame19,30,this.frame31,50,this.frame51,51,this.frame52,70,this.frame71,71,this.frame72,90,this.frame91);
      }
      
      internal function frame1() : *
      {
         if(unlocked)
         {
            gotoAndPlay("down");
         }
      }
      
      internal function frame9() : *
      {
         stop();
      }
      
      internal function frame19() : *
      {
         stop();
      }
      
      internal function frame31() : *
      {
         stop();
      }
      
      internal function frame51() : *
      {
         stop();
      }
      
      internal function frame52() : *
      {
      }
      
      internal function frame71() : *
      {
         stop();
      }
      
      internal function frame72() : *
      {
      }
      
      internal function frame91() : *
      {
         stop();
      }
   }
}

