package
{
   import survarium.paperdoll.PaperDollBase;
   
   public dynamic class SrvBasePaperDoll extends PaperDollBase
   {
      
      public function SrvBasePaperDoll()
      {
         super();
      }

      // Another player's equipment has no local quick-use bindings to display.
      override protected function labelQuickKeys() : void
      {
      }
   }
}

