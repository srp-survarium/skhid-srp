package
{
   import survarium.controls.ButtonBarDynam;
   import survarium.messages.MessageRerollItem;
   import survarium.messages.WorkshopPaper;

   public dynamic class SrvMessageRerollItemSkinned extends MessageRerollItem
   {
      override protected function configUI() : void
      {
         super.configUI();
         WorkshopPaper.center(this,background);
      }

      public function SrvMessageRerollItemSkinned()
      {
         super();
         background = new WorkshopPaper(460,390);
         addChildAt(background,0);
         WorkshopPaper.heading(labelText,398);
         btnAccept.width = btnCancel.width = 136;
         labelChooseModifier.textColor = labelChooseModifier2.textColor = 0xe7d6c5;
         decriptionLabel.textColor = 0xbccbcb;
         decriptionLabel.x = 24;
         decriptionLabel.width = 412;
         configure(modifiersList);
         configure(modifiersList2);
      }

      private function configure(list:ButtonBarDynam) : void
      {
         list.autoSize = "none";
         list.buttonWidth = 0;
         list.direction = "vertical";
         list.itemRendererName = "SrvModifierLabeledRendererSlectable";
         list.spacing = 0;
         list.focusable = true;
      }
   }
}
