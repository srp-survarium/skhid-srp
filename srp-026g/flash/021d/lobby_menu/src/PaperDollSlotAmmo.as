package
{
   import survarium.paperdoll.PaperDollSlot;
   
   public dynamic class PaperDollSlotAmmo extends PaperDollSlot
   {
      
      public function PaperDollSlotAmmo()
      {
         super();
         addFrameScript(0,this.frame1,19,this.frame20,20,this.frame21,39,this.frame40,40,this.frame41,59,this.frame60,60,this.frame61,79,this.frame80,80,this.frame81,99,this.frame100,100,this.frame101,119,this.frame120,120,this.frame121,139,this.frame140,159,this.frame160,160,this.frame161,169,this.frame170,179,this.frame180,189,this.frame190,199,this.frame200);
      }
      
      internal function frame1() : *
      {
         if(_highlighted)
         {
            gotoAndStop("highlighted");
         }
      }
      
      internal function frame20() : *
      {
         stop();
      }
      
      internal function frame21() : *
      {
         if(_highlighted)
         {
            gotoAndStop("highlighted_over");
         }
      }
      
      internal function frame40() : *
      {
         stop();
      }
      
      internal function frame41() : *
      {
      }
      
      internal function frame60() : *
      {
         stop();
      }
      
      internal function frame61() : *
      {
      }
      
      internal function frame80() : *
      {
         stop();
      }
      
      internal function frame81() : *
      {
         if(_highlighted_bad)
         {
            gotoAndStop("highlighted_bad");
         }
         if(_highlighted_bad && !enabled)
         {
            gotoAndStop("highlighted_bad_disabled");
         }
      }
      
      internal function frame100() : *
      {
         stop();
      }
      
      internal function frame101() : *
      {
      }
      
      internal function frame120() : *
      {
         stop();
      }
      
      internal function frame121() : *
      {
      }
      
      internal function frame140() : *
      {
         stop();
      }
      
      internal function frame160() : *
      {
         stop();
      }
      
      internal function frame161() : *
      {
      }
      
      internal function frame170() : *
      {
         stop();
      }
      
      internal function frame180() : *
      {
         stop();
      }
      
      internal function frame190() : *
      {
         stop();
      }
      
      internal function frame200() : *
      {
         stop();
      }
   }
}

