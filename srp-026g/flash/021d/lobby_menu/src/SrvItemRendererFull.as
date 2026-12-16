package
{
   import flash.display.MovieClip;
   import survarium.controls.ItemCaption;
   import survarium.data.ItemData;
   import survarium.constants.RendererState;
   import survarium.controls.ItemRendererFull;

   public dynamic class SrvItemRendererFull extends ItemRendererFull
   {
      public var modifierRank:MovieClip;

      override protected function updateData() : void
      {
         super.updateData();
         ItemCaption.draw(_data as ItemData,textName,sellerIcon,textLevel,modifierRank);
      }

      override public function updateState(state:uint = RendererState.ACTIVE) : void
      {
         super.updateState(state);
         textName.alpha = sellerIcon.alpha = modifierRank.alpha = state == RendererState.LOCKED ? .6 : 1;
      }
   }
}
