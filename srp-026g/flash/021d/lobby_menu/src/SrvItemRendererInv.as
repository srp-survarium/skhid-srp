package
{
   import flash.display.MovieClip;
   import survarium.controls.ItemCaption;
   import survarium.data.ItemData;
   import survarium.constants.RendererState;
   import survarium.item.ItemRendererInv;

   public dynamic class SrvItemRendererInv extends ItemRendererInv
   {
      public var modifierRank:MovieClip;

      override protected function updateRename(show:Boolean) : void
      {
         super.updateRename(show);
         if(show)
         {
            // The original inventory puts the title at the top and the
            // modification stars in the lower right.
            _rename.y = 14;
         }
      }

      override protected function updateData() : void
      {
         super.updateData();
         ItemCaption.draw(_data as ItemData,textName,sellerIcon,textLevel,modifierRank,_rename && _rename.visible);
         if(_rename && _rename.visible)
            _rename.x = Math.min(167,Math.ceil(textName.x + textName.textField.textWidth + _rename.width) + 6);
      }

      override public function updateState(state:uint = RendererState.ACTIVE) : void
      {
         super.updateState(state);
         textName.alpha = sellerIcon.alpha = modifierRank.alpha = state == RendererState.LOCKED ? .6 : 1;
      }
   }
}
