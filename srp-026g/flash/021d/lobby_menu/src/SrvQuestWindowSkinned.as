package
{
   import flash.events.Event;
   import flash.text.TextFormat;
   import survarium.controls.QuestWindow;
   import survarium.data.LocalizationData;

   public dynamic class SrvQuestWindowSkinned extends QuestWindow
   {
      public function SrvQuestWindowSkinned()
      {
         super();
         LocalizationData.addTextField(label,"st_srp_factions");
         questsContent.selectedTabGlow.alpha = 0;
         _reputationsList.direction = "vertical";
         _reputationsList.spacing = 7;
         _reputationsList.buttonWidth = 313;
         _reputationsList.setSize(315,571);
         _reputationsList.x = 7;
         _reputationsList.y = 1;
         _questsList.setSize(914,635);
         _questsList.x = 320;
         _questsList.y = 1;
         _questsList.rowStep = 3;
         removeChild(btnShop);
         removeChild(btnInfo);
         btnShop.visible = btnInfo.visible = false;
         btnJoin.x = 93;
         btnJoin.y = 646;
         noFactionSelected.textField.width = 556;
         noFactionSelected.textField.x = 177;
         noFactionSelected.textField.wordWrap = true;
         noFactionSelected.textField.defaultTextFormat = new TextFormat("Calibri",20,0xe5d6be,true,null,null,null,null,"center");
         noFactionSelected.textField.setTextFormat(noFactionSelected.textField.defaultTextFormat);
      }

      override public function updateButtons() : void
      {
         btnJoin.visible = _lastSelected >= 0 && _lastSelected + 1 != _activeFaction;
         btnJoin.enabled = btnJoin.visible && _lastSelectedEnabled;
      }

      override public function set visible(value:Boolean) : void
      {
         super.visible = value;
         if(value && !_activeFaction && _factions && _factions.length >= 2)
         {
            noFactionSelected.factionLabel.text = _factions[0].faction_name;
            noFactionSelected.factionLabel2.text = _factions[1].faction_name;
            _questsList.visible = false;
         }
      }

      override protected function onReputationIndexChange2(e:Event) : void
      {
         // Only the active faction supplies missions. Other cards show
         // their history and eligibility to join.
         if(_activeFaction && e.target.data.faction_id == _activeFaction)
         {
            if(factionDescription.visible) hideFactionInfo();
            else showFactionInfo();
         }
      }

      override protected function updateFactionInfo(factionId:uint) : void
      {
         super.updateFactionInfo(factionId);
         factionDescription.factionLabel.text = survarium.controls.GangShop.getSellerName(factionId);
         factionDescription.factionDescriptionBack.y = 630 - factionDescription.factionDescriptionBack.height;
         factionDescription.factionDescriptionBack.alpha = .28;
         var field:flash.text.TextField = factionDescription.textField;
         field.width = 758;
         field.wordWrap = field.multiline = true;
         var fmt:TextFormat = new TextFormat("Calibri",18,0xdedbd2,true,null,null,null,null,"center",null,null,null,2);
         field.setTextFormat(fmt);
         while(field.textHeight > 326 && int(fmt.size) > 13)
         {
            fmt.size = int(fmt.size) - 1;
            field.setTextFormat(fmt);
         }
      }

      override public function get width() : Number { return 1250; }
      override public function get height() : Number { return 710; }
   }
}
