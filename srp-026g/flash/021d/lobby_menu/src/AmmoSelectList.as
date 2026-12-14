package
{
   import scaleform.clik.controls.TileList;
   
   public dynamic class AmmoSelectList extends TileList
   {
      
      public function AmmoSelectList()
      {
         super();
         addFrameScript(9,this.frame10,19,this.frame20,29,this.frame30);
      }
      
      internal function frame10() : *
      {
         stop();
      }
      
      internal function frame20() : *
      {
         stop();
      }
      
      internal function frame30() : *
      {
         stop();
      }
   }
}

