package
{
   import flash.display.*;
   import survarium.controls.BottomPanel;

   public dynamic class SrvBottomPanel extends BottomPanel
   {

      public function SrvBottomPanel()
      {
         super();
         this.__setProp_tabsBar_bottom_panel_();
         this.__setProp_barInvites_bottom_panel_();
      }

      internal function __setProp_tabsBar_bottom_panel_() : *
      {
         try
         {
            tabsBar["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         tabsBar.autoSize = "none";
         tabsBar.buttonWidth = 146;
         tabsBar.direction = "horizontal";
         tabsBar.enabled = true;
         tabsBar.enableInitCallback = false;
         tabsBar.focusable = true;
         tabsBar.itemRendererName = "ButtonChatTabBottom";
         tabsBar.spacing = 0;
         tabsBar.visible = true;
         try
         {
            tabsBar["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }

      internal function __setProp_barInvites_bottom_panel_() : *
      {
         try
         {
            barInvites["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         barInvites.autoSize = "none";
         barInvites.buttonWidth = 84;
         barInvites.direction = "horizontal";
         barInvites.enabled = true;
         barInvites.enableInitCallback = false;
         barInvites.focusable = true;
         barInvites.itemRendererName = "SvButtonInvite";
         barInvites.spacing = 0;
         barInvites.visible = true;
         try
         {
            barInvites["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}
