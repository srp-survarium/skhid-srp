package
{
   import survarium.paperdoll.ItemPaperDollSlot;
   import survarium.player.IContainerArtwork;

   public dynamic class SrvPDQSlotRenderer extends ItemPaperDollSlot implements IContainerArtwork
   {
      public function SrvPDQSlotRenderer()
      {
         super();
         for(var i:int = 9; i < totalFrames; i += 10) addFrameScript(i,stop);
      }

      override public function set artifact(value:Boolean) : void
      {
         if(value == _artifact) return;
         super.artifact = value;
         setState(_state);
      }

      override protected function getStatePrefix() : String
      {
         if(_artifact && !_data && !_realData && !_highlighted) return "artifact_";
         return super.getStatePrefix();
      }
   }
}
