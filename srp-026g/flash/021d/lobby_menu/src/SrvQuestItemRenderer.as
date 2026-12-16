package
{
   import flash.text.TextFormat;
   import survarium.controls.QuestItemRenderer;

   public dynamic class SrvQuestItemRenderer extends QuestItemRenderer
   {

      override protected function updateText() : void
      {
         super.updateText();
         if(!_data) return;
         rewardBar.y = Math.max(170,taskList.y + taskList.height + 5);
         rewardField.y = rewardBar.y;
         rewardField.setTextFormat(new TextFormat("Calibri",18,0xe8c38b,true));
         rewardBar.x = Math.max(256, rewardField.x + rewardField.textWidth + 18);
         rewardBar.setSize(520,28);
         rewardBar.validateNow();
         for(var i:int = 0; rewardBar.dataProvider && i < rewardBar.dataProvider.length; i++)
         {
            var prize:Object = rewardBar.getButtonAt(i);
            if(!prize) continue;
            prize.icon.scaleX = prize.icon.scaleY = 1.3;
            prize.textField.x = prize.icon.width + 6;
            prize.textField.setTextFormat(new TextFormat("Calibri",18,0xffe6bc,true));
         }
         rewardBar.y -= 2;
         rewardsHint.y = rewardBar.y;
         background.height = rewardBar.y + 41;
         idTextField.y = background.height - 27;
      }

      public function SrvQuestItemRenderer()
      {
         super();
         this.__setProp_rewardBar_SrvQuestItemRenderer_conent_0();
         this.__setProp_taskList_SrvQuestItemRenderer_conent_0();
      }

      internal function __setProp_rewardBar_SrvQuestItemRenderer_conent_0() : *
      {
         try
         {
            rewardBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         rewardBar.autoSize = "none";
         rewardBar.buttonWidth = 0;
         rewardBar.direction = "horizontal";
         rewardBar.enabled = true;
         rewardBar.enableInitCallback = false;
         rewardBar.focusable = true;
         rewardBar.itemRendererName = "SrvRewardButtonShared";
         rewardBar.spacing = 0;
         rewardBar.visible = true;
         try
         {
            rewardBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }

      internal function __setProp_taskList_SrvQuestItemRenderer_conent_0() : *
      {
         try
         {
            taskList["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         taskList.autoSize = "none";
         taskList.buttonWidth = 0;
         taskList.direction = "vertical";
         taskList.enabled = true;
         taskList.enableInitCallback = false;
         taskList.focusable = true;
         taskList.itemRendererName = "SrvTaskRendererShort";
         taskList.spacing = 0;
         taskList.visible = true;
         try
         {
            taskList["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}
