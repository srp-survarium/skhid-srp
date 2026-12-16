package
{
   import flash.text.TextField;
   import survarium.buttons.ButtonQuestFaction;
   import survarium.Util;

   public dynamic class SrvQuestFactionTab extends ButtonQuestFaction
   {
      public var factionName:TextField;
      public var factionStatus:TextField;

      public function SrvQuestFactionTab()
      {
         super();
         // The 0.21 medallion has a fixed position, independent of the title.
         constraintsDisabled = true;
      }

      override protected function updateText() : void
      {
         if(!_data) return;
         selectedIcon.visible = _data.selected;
         factionName.text = _data.faction_name;
         factionName.width = Math.max(198,factionName.textWidth + 6);
         factionName.scaleX = 198 / factionName.width;
         factionStatus.text = _data.faction_rank;
         factionStatus.textColor = selected ? 0xf2c887 : 0xb9b5ad;
         _data.name = Util.styledChar(_data.faction_name,"white") + "\n" + _data.faction_label + "\n" + _data.faction_hint;
         icon.gotoAndStop(_data.faction_id);
         icon.x = 39;
         icon.y = 26;
         progressIndicator.maximum = 100;
         progressIndicator.value = _data.faction_progress;
         progressIndicator.validateNow();
         alpha = enabled ? (selected || state == "over" ? 1 : .83) : .52;
      }
   }
}
