package
{
   import flash.events.Event;
   import survarium.data.LocalizationData;
   import survarium.char.CharWindow;

   public dynamic class SrvCharWindow extends CharWindow
   {

      override public function init(e:Event) : void
      {
         super.init(e);
         LocalizationData.addTextField(label,"character");
         // Keep both rows on the same edges and clear of the close button.
         if(buildBar) buildBar.y = 54;
         else skillsTabPage.y = 54;
         point_available.y += 3;
         point_available_value.y += 3;
         btn_set.visible = btn_cancel.visible = false;
         btn_reroll.y = 858;
         btn_reroll.tooltipRendererName = null;
         LocalizationData.addCallback(clearCaption,"reroll");
         progressIndicator.x = 525;
         progressIndicator.y = buildBar ? 205 : 169;
         if (!buildBar) progressIndicator.scaleY = 135 / 129;
         selectedTabGlow.alpha = 0;
         if(getChildByName("tabsPane")) getChildByName("tabsPane").visible = false;
         for(var i:int = 0; i < numChildren; i++)
            if(getChildAt(i) is SelectedTabGlow) getChildAt(i).alpha = 0;
      }

      override protected function onSkillUpdate(e:Event) : void
      {
         super.onSkillUpdate(e);
         // Only the owner's window allows edits. Commit refunds as well as additions.
         if(btn_reroll.visible) saveChanges();
      }

      override protected function displayTiers(thresholds:Array, branchPoints:uint) : void
      {
         TopPanelPlayerProgressCh(progressIndicator).showTiers(thresholds,branchPoints);
      }

      private function clearCaption(value:String) : void
      {
         btn_reroll.label = value;
      }

      public function SrvCharWindow()
      {
         super();
         addFrameScript(0,this.frame1);
         this.__setProp_skillsTabPage_SrvCharWindow_();
      }

      internal function __setProp_skillsTabPage_SrvCharWindow_() : *
      {
         try
         {
            skillsTabPage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         skillsTabPage.autoSize = "none";
         skillsTabPage.buttonWidth = 112;
         skillsTabPage.direction = "horizontal";
         skillsTabPage.enabled = true;
         skillsTabPage.enableInitCallback = false;
         skillsTabPage.focusable = true;
         skillsTabPage.itemRendererName = "SkillBranchTabCh";
         skillsTabPage.spacing = 0;
         skillsTabPage.visible = true;
         try
         {
            skillsTabPage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }

      internal function frame1() : *
      {
      }
   }
}
