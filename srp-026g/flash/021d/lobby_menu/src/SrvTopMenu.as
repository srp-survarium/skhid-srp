package
{
   import flash.display.*;
   import survarium.controls.TopMenu;

   public dynamic class SrvTopMenu extends TopMenu
   {

      public function SrvTopMenu()
      {
         super();
         this.__setProp_tabPage_SrvTopMenu_Layer1_0();
      }

      internal function __setProp_tabPage_SrvTopMenu_Layer1_0() : *
      {
         try
         {
            tabPage["componentInspectorSetting"] = true;
         }
         catch(e:Error)
         {
         }
         tabPage.autoSize = "none";
         tabPage.buttonWidth = 105;
         tabPage.direction = "horizontal";
         tabPage.enabled = true;
         tabPage.enableInitCallback = false;
         tabPage.focusable = true;
         tabPage.itemRendererName = "WindowTabToggleButton";
         tabPage.spacing = 3;
         tabPage.visible = true;
         try
         {
            tabPage["componentInspectorSetting"] = false;
         }
         catch(e:Error)
         {
         }
      }
   }
}
