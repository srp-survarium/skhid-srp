package
{
   import survarium.buttons.ButtonClick;
   
   public dynamic class mc_door extends ButtonClick
   {
      
      public function mc_door()
      {
         super();
         addFrameScript(0,this.frame1,3,this.frame4,7,this.frame8,11,this.frame12,16,this.frame17);
      }
      
      internal function frame1() : *
      {
      }
      
      internal function frame4() : *
      {
         stop();
      }
      
      internal function frame8() : *
      {
         stop();
      }
      
      internal function frame12() : *
      {
         stop();
      }
      
      internal function frame17() : *
      {
         stop();
      }
   }
}

