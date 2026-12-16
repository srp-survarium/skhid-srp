package
{
   import survarium.messages.MessageCraftItem;
   import survarium.messages.WorkshopPaper;

   public dynamic class SrvMessageCraftItemSkinned extends MessageCraftItem
   {
      override protected function configUI() : void
      {
         super.configUI();
         WorkshopPaper.center(this,background);
      }

      public function SrvMessageCraftItemSkinned()
      {
         super();
         background = new WorkshopPaper(460,415);
         addChildAt(background,0);
         WorkshopPaper.heading(labelText,398);
         btnAccept.width = btnCancel.width = 136;
      }

      override public function fillCraftedItem(craftedItem:Object, result:int, newModifier:Object) : void
      {
         super.fillCraftedItem(craftedItem,result,SrvModifierLabeledRendererSlectable.displayRow(newModifier));
      }
   }
}
